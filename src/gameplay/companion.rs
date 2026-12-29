use bevy::prelude::*;

use crate::data::ContentRegistry;
use crate::data::ids::{CompanionId, ItemId};
use crate::data::items::ItemKind;
use crate::gameplay::rpg::{EquipmentSlots, PlayerRpg, xp_next};

#[derive(Debug, Clone)]
pub struct CompanionInstance {
    pub companion_id: String,
    pub name: String,
    pub pos: Vec2,
    pub hp: u32,
    pub max_hp: u32,
    pub attack_damage: u32,
    pub move_speed: f32,
    pub heals_player: bool,
    pub level: u32,
    pub xp: u32,
    pub loyalty: u8,
    pub stance: String,
    pub knocked_out: bool,
    pub personal_quest_unlocked: bool,
    pub equipment: EquipmentSlots,
    pub action_cooldown: f32,
    pub guarding_timer: f32,
}

impl CompanionInstance {
    pub fn from_def(id: &str, pos: Vec2, registry: &ContentRegistry) -> Result<Self, String> {
        let def = registry
            .companion(&CompanionId::from(id))
            .ok_or_else(|| format!("unknown companion '{id}'"))?;
        Ok(Self {
            companion_id: def.id.as_str().to_owned(),
            name: def.name.clone(),
            pos,
            hp: def.max_hp,
            max_hp: def.max_hp,
            attack_damage: def.attack_damage,
            move_speed: def.move_speed,
            heals_player: def.heals_player,
            level: 1,
            xp: 0,
            loyalty: def.starting_loyalty,
            stance: "follow_assist".to_owned(),
            knocked_out: false,
            personal_quest_unlocked: def.starting_loyalty >= 50,
            equipment: EquipmentSlots::default(),
            action_cooldown: 0.0,
            guarding_timer: 0.0,
        })
    }

    pub fn grant_xp(&mut self, amount: u32) {
        self.xp = self.xp.saturating_add(amount);
        while self.xp >= xp_next(self.level) {
            self.xp -= xp_next(self.level);
            self.level += 1;
            self.max_hp += 14;
            self.hp = self.max_hp;
            self.attack_damage += 3;
        }
    }

    pub fn add_loyalty(&mut self, delta: u8) {
        self.loyalty = self.loyalty.saturating_add(delta).min(100);
        if self.loyalty >= 50 {
            self.personal_quest_unlocked = true;
        }
    }
}

#[derive(Resource, Default, Debug, Clone)]
pub struct CompanionRoster {
    pub active: Option<CompanionInstance>,
    pub benched: Vec<CompanionInstance>,
}

impl CompanionRoster {
    pub fn recruit(
        &mut self,
        companion_id: &str,
        spawn_pos: Vec2,
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        if self
            .active
            .as_ref()
            .is_some_and(|c| c.companion_id == companion_id)
        {
            return Ok(());
        }
        if let Some(idx) = self
            .benched
            .iter()
            .position(|c| c.companion_id == companion_id)
        {
            let chosen = self.benched.remove(idx);
            if let Some(prev) = self.active.replace(chosen) {
                self.benched.push(prev);
            }
            return Ok(());
        }
        let fresh = CompanionInstance::from_def(companion_id, spawn_pos, registry)?;
        if let Some(prev) = self.active.replace(fresh) {
            self.benched.push(prev);
        }
        Ok(())
    }

    pub fn swap_active(&mut self, companion_id: &str, player_pos: Vec2) -> Result<(), String> {
        if self
            .active
            .as_ref()
            .is_some_and(|c| c.companion_id == companion_id)
        {
            return Ok(());
        }
        let idx = self
            .benched
            .iter()
            .position(|c| c.companion_id == companion_id)
            .ok_or_else(|| format!("companion '{companion_id}' is not recruited"))?;
        let mut chosen = self.benched.remove(idx);
        chosen.pos = player_pos + Vec2::new(-18.0, 0.0);
        if let Some(prev) = self.active.replace(chosen) {
            self.benched.push(prev);
        }
        Ok(())
    }

    pub fn set_stance(&mut self, stance: &str) -> Result<(), String> {
        let normalized = match stance.trim().to_ascii_lowercase().as_str() {
            "follow_assist" | "follow" | "followandassist" => "follow_assist",
            "aggressive" => "aggressive",
            "defensive" => "defensive",
            "hold_position" | "hold" | "holdposition" => "hold_position",
            other => return Err(format!("unknown companion stance '{other}'")),
        };
        let comp = self
            .active
            .as_mut()
            .ok_or_else(|| "no active companion".to_owned())?;
        comp.stance = normalized.to_owned();
        Ok(())
    }

    pub fn equip_item(
        &mut self,
        slot: &str,
        item_id: &str,
        registry: &ContentRegistry,
        rpg: &mut PlayerRpg,
    ) -> Result<(), String> {
        if rpg.item_qty(item_id) == 0 {
            return Err(format!("item '{item_id}' not in player inventory"));
        }
        let def = registry
            .item(&ItemId::from(item_id))
            .ok_or_else(|| format!("unknown item '{item_id}'"))?;
        let comp = self
            .active
            .as_mut()
            .ok_or_else(|| "no active companion".to_owned())?;
        match slot.trim().to_ascii_lowercase().as_str() {
            "weapon" => {
                if !matches!(def.kind, ItemKind::Weapon { .. }) {
                    return Err("item is not a weapon".to_owned());
                }
                comp.equipment.weapon = Some(item_id.to_owned());
            }
            "armor" => {
                if !matches!(def.kind, ItemKind::Armor { .. }) {
                    return Err("item is not armor".to_owned());
                }
                comp.equipment.armor = Some(item_id.to_owned());
            }
            "offhand" | "shield" => {
                if !matches!(def.kind, ItemKind::Shield { .. }) {
                    return Err("item is not a shield/offhand".to_owned());
                }
                comp.equipment.offhand = Some(item_id.to_owned());
            }
            "accessory" => {
                if !matches!(def.kind, ItemKind::Accessory { .. }) {
                    return Err("item is not an accessory".to_owned());
                }
                comp.equipment.accessory = Some(item_id.to_owned());
            }
            other => return Err(format!("unknown companion gear slot '{other}'")),
        }
        Ok(())
    }

    pub fn revive_with_potion(&mut self, rpg: &mut PlayerRpg) -> Result<(), String> {
        let comp = self
            .active
            .as_mut()
            .ok_or_else(|| "no active companion".to_owned())?;
        if !comp.knocked_out {
            return Err("companion is not knocked out".to_owned());
        }
        rpg.remove_item("minor_health_potion", 1)?;
        comp.knocked_out = false;
        comp.hp = (comp.max_hp / 2).max(1);
        Ok(())
    }
}
