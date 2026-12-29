use std::collections::HashMap;

use bevy::prelude::*;

use crate::data::ContentRegistry;
use crate::data::ids::{ClassId, ItemId, SkillId};
use crate::data::items::ItemKind;

pub const MAX_UPGRADE_LEVEL: u8 = 5;

pub fn xp_next(level: u32) -> u32 {
    (100.0 * f64::from(level.max(1)).powf(1.55)).round() as u32
}

pub fn calc_max_hp(level: u32, str_val: u32) -> u32 {
    80 + str_val * 10 + level.saturating_sub(1) * 12
}

pub fn calc_max_stamina(level: u32, agi_val: u32) -> f32 {
    (80 + agi_val * 8 + level.saturating_sub(1) * 4) as f32
}

pub fn calc_max_mana(level: u32, int_val: u32) -> f32 {
    (40 + int_val * 10 + level.saturating_sub(1) * 6) as f32
}

pub fn buy_discount_ratio(rep: i32) -> f32 {
    let clamped = rep.clamp(-100, 100);
    if clamped > 0 {
        (clamped as f32 / 100.0) * 0.20
    } else {
        0.0
    }
}

pub fn effective_buy_price(base_buy: u32, rep: i32) -> u32 {
    ((base_buy as f32) * (1.0 - buy_discount_ratio(rep)))
        .round()
        .max(1.0) as u32
}

pub fn resale_ratio(rep: i32, cha: u32) -> f32 {
    let cha_term = (cha.min(20) as f32 / 20.0) * 0.10;
    let rep_term = ((rep.clamp(-100, 100) + 100) as f32 / 200.0) * 0.10;
    (0.40 + cha_term + rep_term).clamp(0.40, 0.60)
}

pub fn effective_sell_price(base_buy: u32, rep: i32, cha: u32) -> u32 {
    ((base_buy as f32) * resale_ratio(rep, cha))
        .round()
        .max(1.0) as u32
}

pub fn upgraded_weapon_damage(base_damage: u32, upgrade_level: u8) -> u32 {
    let pct_bonus = ((base_damage as f32) * 0.15 * f32::from(upgrade_level)).round() as u32;
    let min_bonus = 2 * u32::from(upgrade_level);
    base_damage + pct_bonus.max(min_bonus)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryStack {
    pub item_id: String,
    pub quantity: u32,
    pub upgrade_level: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EquipmentSlots {
    pub weapon: Option<String>,
    pub armor: Option<String>,
    pub offhand: Option<String>,
    pub accessory: Option<String>,
    pub weapon_upgrade_level: u8,
}

impl EquipmentSlots {
    pub fn weapon_damage(&self, registry: &ContentRegistry) -> u32 {
        let Some(wid) = self.weapon.as_deref() else {
            return 8;
        };
        let Some(def) = registry.item(&ItemId::from(wid)) else {
            return 8;
        };
        match def.kind {
            ItemKind::Weapon { damage, .. } => {
                upgraded_weapon_damage(damage, self.weapon_upgrade_level)
            }
            _ => 8,
        }
    }

    pub fn bonus_defense(&self, registry: &ContentRegistry) -> u32 {
        let mut total = 0u32;
        if let Some(id) = self.armor.as_deref()
            && let Some(def) = registry.item(&ItemId::from(id))
            && let ItemKind::Armor { defense, .. } = def.kind
        {
            total += defense;
        }
        if let Some(id) = self.offhand.as_deref()
            && let Some(def) = registry.item(&ItemId::from(id))
            && let ItemKind::Shield { defense, .. } = def.kind
        {
            total += defense;
        }
        total
    }

    pub fn bonus_hp(&self, registry: &ContentRegistry) -> u32 {
        if let Some(id) = self.armor.as_deref()
            && let Some(def) = registry.item(&ItemId::from(id))
            && let ItemKind::Armor { max_hp_bonus, .. } = def.kind
        {
            return max_hp_bonus;
        }
        0
    }

    pub fn bonus_stamina_mana(&self, registry: &ContentRegistry) -> (f32, f32) {
        if let Some(id) = self.accessory.as_deref()
            && let Some(def) = registry.item(&ItemId::from(id))
            && let ItemKind::Accessory {
                max_stamina_bonus,
                max_mana_bonus,
            } = def.kind
        {
            return (max_stamina_bonus as f32, max_mana_bonus as f32);
        }
        (0.0, 0.0)
    }

    pub fn total_attr_bonuses(&self, registry: &ContentRegistry) -> (u32, u32, u32, u32) {
        let mut s = 0u32;
        let mut a = 0u32;
        let mut i = 0u32;
        let mut c = 0u32;
        for id in [
            self.weapon.as_deref(),
            self.armor.as_deref(),
            self.offhand.as_deref(),
            self.accessory.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(def) = registry.item(&ItemId::from(id)) {
                s += u32::from(def.stat_bonuses.strength);
                a += u32::from(def.stat_bonuses.agility);
                i += u32::from(def.stat_bonuses.intelligence);
                c += u32::from(def.stat_bonuses.charisma);
            }
        }
        (s, a, i, c)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotbarSkillState {
    pub skill_id: Option<String>,
    pub cooldown_remaining: f32,
}

#[derive(Resource, Debug, Clone)]
pub struct PlayerRpg {
    pub class_id: String,
    pub hp: u32,
    pub max_hp: u32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub level: u32,
    pub xp: u32,
    pub gold: u32,
    pub str_val: u32,
    pub agi_val: u32,
    pub int_val: u32,
    pub cha_val: u32,
    pub unspent_attr_points: u32,
    pub unspent_skill_points: u32,
    pub unlocked_skills: Vec<String>,
    pub hotbar_skills: [HotbarSkillState; 4],
    pub hotbar_consumables: [Option<String>; 2],
    pub torch_lit: bool,
    pub inventory: Vec<InventoryStack>,
    pub equipment: EquipmentSlots,
}

impl Default for PlayerRpg {
    fn default() -> Self {
        Self {
            class_id: "vanguard".to_owned(),
            hp: 140,
            max_hp: 140,
            stamina: 104.0,
            max_stamina: 104.0,
            mana: 60.0,
            max_mana: 60.0,
            level: 1,
            xp: 0,
            gold: 150,
            str_val: 6,
            agi_val: 3,
            int_val: 2,
            cha_val: 3,
            unspent_attr_points: 0,
            unspent_skill_points: 0,
            unlocked_skills: Vec::new(),
            hotbar_skills: std::array::from_fn(|_| HotbarSkillState {
                skill_id: None,
                cooldown_remaining: 0.0,
            }),
            hotbar_consumables: [None, None],
            torch_lit: false,
            inventory: Vec::new(),
            equipment: EquipmentSlots::default(),
        }
    }
}

impl PlayerRpg {
    pub fn from_class(class_id: &str, registry: &ContentRegistry) -> Result<Self, String> {
        let key = ClassId::from(class_id.to_ascii_lowercase());
        let def = registry
            .class(&key)
            .ok_or_else(|| format!("unknown class '{class_id}'"))?;

        let mut hotbar_skills: [HotbarSkillState; 4] = std::array::from_fn(|_| HotbarSkillState {
            skill_id: None,
            cooldown_remaining: 0.0,
        });
        let mut unlocked_skills = Vec::new();
        for (idx, sref) in def.skills.iter().take(4).enumerate() {
            hotbar_skills[idx].skill_id = Some(sref.skill_id.as_str().to_owned());
            unlocked_skills.push(sref.skill_id.as_str().to_owned());
        }

        let mut hotbar_consumables: [Option<String>; 2] = [None, None];
        for (idx, cid) in def.starting_consumables.iter().take(2).enumerate() {
            hotbar_consumables[idx] = Some(cid.as_str().to_owned());
        }

        let equipment = EquipmentSlots {
            weapon: Some(def.starting_weapon.as_str().to_owned()),
            armor: def.starting_armor.as_ref().map(|i| i.as_str().to_owned()),
            offhand: def.starting_offhand.as_ref().map(|i| i.as_str().to_owned()),
            accessory: def.starting_accessory.as_ref().map(|i| i.as_str().to_owned()),
            weapon_upgrade_level: 0,
        };

        let mut rpg = Self {
            class_id: def.id.as_str().to_owned(),
            hp: 1,
            max_hp: 1,
            stamina: 1.0,
            max_stamina: 1.0,
            mana: 1.0,
            max_mana: 1.0,
            level: 1,
            xp: 0,
            gold: 150,
            str_val: def.strength,
            agi_val: def.agility,
            int_val: def.intelligence,
            cha_val: def.charisma,
            unspent_attr_points: 0,
            unspent_skill_points: 0,
            unlocked_skills,
            hotbar_skills,
            hotbar_consumables,
            torch_lit: false,
            inventory: Vec::new(),
            equipment,
        };
        rpg.add_item("minor_health_potion", 3);
        rpg.add_item("minor_mana_potion", 3);
        rpg.add_item("explorer_torch", 1);
        rpg.add_item("crude_iron_scrap", 3);
        rpg.recalc_derived_stats(registry, true);
        Ok(rpg)
    }

    pub fn recalc_derived_stats(&mut self, registry: &ContentRegistry, refill: bool) {
        let (_bs, _ba, _bi, _bc) = self.equipment.total_attr_bonuses(registry);
        self.max_hp = calc_max_hp(self.level, self.str_val) + self.equipment.bonus_hp(registry);
        let (acc_stam, acc_mana) = self.equipment.bonus_stamina_mana(registry);
        self.max_stamina = calc_max_stamina(self.level, self.agi_val) + acc_stam;
        self.max_mana = calc_max_mana(self.level, self.int_val) + acc_mana;
        if refill {
            self.hp = self.max_hp;
            self.stamina = self.max_stamina;
            self.mana = self.max_mana;
        } else {
            self.hp = self.hp.min(self.max_hp);
            self.stamina = self.stamina.min(self.max_stamina);
            self.mana = self.mana.min(self.max_mana);
        }
    }

    pub fn defense(&self, registry: &ContentRegistry) -> u32 {
        (self.str_val / 2) + self.equipment.bonus_defense(registry)
    }

    pub fn award_xp(&mut self, amount: u32, registry: &ContentRegistry) -> u32 {
        self.xp = self.xp.saturating_add(amount);
        let mut gained_levels = 0u32;
        while self.xp >= xp_next(self.level) {
            self.xp -= xp_next(self.level);
            self.level = self.level.saturating_add(1);
            self.unspent_attr_points = self.unspent_attr_points.saturating_add(2);
            self.unspent_skill_points = self.unspent_skill_points.saturating_add(1);
            gained_levels += 1;
        }
        if gained_levels > 0 {
            self.recalc_derived_stats(registry, true);
        }
        gained_levels
    }

    pub fn allocate_attribute(&mut self, attr: &str, registry: &ContentRegistry) -> Result<(), String> {
        if self.unspent_attr_points == 0 {
            return Err("no unspent attribute points".to_owned());
        }
        match attr.trim().to_ascii_lowercase().as_str() {
            "str" | "strength" => self.str_val += 1,
            "agi" | "agility" => self.agi_val += 1,
            "int" | "intelligence" => self.int_val += 1,
            "cha" | "charisma" => self.cha_val += 1,
            other => return Err(format!("unknown attribute '{other}'")),
        }
        self.unspent_attr_points -= 1;
        self.recalc_derived_stats(registry, false);
        Ok(())
    }

    pub fn unlock_skill(&mut self, skill_id: &str, registry: &ContentRegistry) -> Result<(), String> {
        if self.unspent_skill_points == 0 {
            return Err("no unspent skill points".to_owned());
        }
        let sid = SkillId::from(skill_id);
        if registry.skill(&sid).is_none() {
            return Err(format!("unknown skill '{skill_id}'"));
        }
        if self.unlocked_skills.iter().any(|s| s == skill_id) {
            return Err(format!("skill '{skill_id}' already unlocked"));
        }
        self.unspent_skill_points -= 1;
        self.unlocked_skills.push(skill_id.to_owned());
        if let Some(empty) = self.hotbar_skills.iter_mut().find(|s| s.skill_id.is_none()) {
            empty.skill_id = Some(skill_id.to_owned());
        }
        Ok(())
    }

    pub fn add_item(&mut self, item_id: &str, qty: u32) {
        if qty == 0 {
            return;
        }
        if let Some(existing) = self
            .inventory
            .iter_mut()
            .find(|s| s.item_id == item_id && s.upgrade_level == 0)
        {
            existing.quantity = existing.quantity.saturating_add(qty);
        } else {
            self.inventory.push(InventoryStack {
                item_id: item_id.to_owned(),
                quantity: qty,
                upgrade_level: 0,
            });
        }
    }

    pub fn remove_item(&mut self, item_id: &str, qty: u32) -> Result<(), String> {
        let total = self.item_qty(item_id);
        if total < qty {
            return Err(format!("insufficient '{item_id}' (have {total}, need {qty})"));
        }
        let mut remaining = qty;
        for stack in &mut self.inventory {
            if stack.item_id == item_id && remaining > 0 {
                let take = stack.quantity.min(remaining);
                stack.quantity -= take;
                remaining -= take;
            }
        }
        self.inventory.retain(|s| s.quantity > 0);
        Ok(())
    }

    pub fn item_qty(&self, item_id: &str) -> u32 {
        self.inventory
            .iter()
            .filter(|s| s.item_id == item_id)
            .map(|s| s.quantity)
            .sum()
    }

    pub fn equip_item(&mut self, item_id: &str, registry: &ContentRegistry) -> Result<(), String> {
        if self.item_qty(item_id) == 0 {
            return Err(format!("item '{item_id}' not in inventory"));
        }
        let def = registry
            .item(&ItemId::from(item_id))
            .ok_or_else(|| format!("unknown item '{item_id}'"))?;
        match def.kind {
            ItemKind::Weapon { .. } => {
                self.equipment.weapon = Some(item_id.to_owned());
                self.equipment.weapon_upgrade_level = self
                    .inventory
                    .iter()
                    .find(|s| s.item_id == item_id)
                    .map(|s| s.upgrade_level)
                    .unwrap_or(0);
            }
            ItemKind::Armor { .. } => {
                self.equipment.armor = Some(item_id.to_owned());
            }
            ItemKind::Shield { .. } => {
                self.equipment.offhand = Some(item_id.to_owned());
            }
            ItemKind::Accessory { .. } => {
                self.equipment.accessory = Some(item_id.to_owned());
            }
            _ => return Err(format!("item '{item_id}' is not equippable")),
        }
        self.recalc_derived_stats(registry, false);
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct MerchantStockRuntime {
    pub npc_id: String,
    pub region: String,
    pub last_restock_day: u32,
    pub stock: Vec<(String, u32)>,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct MerchantRegistry {
    pub shops: HashMap<String, MerchantStockRuntime>,
}

impl MerchantRegistry {
    pub fn init_from_content(registry: &ContentRegistry, current_day: u32) -> Self {
        let mut shops = HashMap::new();
        for npc in registry.npcs() {
            if npc.is_merchant || npc.night_only {
                shops.insert(
                    npc.id.as_str().to_owned(),
                    MerchantStockRuntime {
                        npc_id: npc.id.as_str().to_owned(),
                        region: npc.region.as_str().to_owned(),
                        last_restock_day: current_day,
                        stock: npc
                            .stock
                            .iter()
                            .map(|s| (s.item_id.as_str().to_owned(), s.quantity))
                            .collect(),
                    },
                );
            }
        }
        Self { shops }
    }

    pub fn maybe_restock(&mut self, npc_id: &str, current_day: u32, registry: &ContentRegistry) {
        let Some(shop) = self.shops.get_mut(npc_id) else {
            return;
        };
        if current_day.saturating_sub(shop.last_restock_day) >= 3
            && let Some(def) = registry.npc(&crate::data::ids::NpcId::from(npc_id))
        {
            shop.stock = def
                .stock
                .iter()
                .map(|s| (s.item_id.as_str().to_owned(), s.quantity))
                .collect();
            shop.last_restock_day = current_day;
        }
    }
}
