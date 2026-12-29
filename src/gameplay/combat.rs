use std::collections::HashSet;

use bevy::prelude::*;
use rand::Rng;

use crate::audio::AudioState;
use crate::core::AppState;
use crate::core::input::UnifiedPlayerInput;
use crate::core::viewport::LogicalPosition;
use crate::data::ContentRegistry;
use crate::data::ids::{EnemyId, ItemId};
use crate::data::items::{ItemKind, WeaponBonus};
use crate::data::skills::{SkillElement, SkillKind};
use crate::gameplay::companion::CompanionRoster;
use crate::gameplay::narrative::{QuestTracker, ReputationState};
use crate::gameplay::rpg::PlayerRpg;
use crate::world::WorldStats;
use crate::world::clock::WorldClock;
use crate::world::dungeons::{ActiveDungeon, DungeonProgress};
use crate::world::ldtk::{OverworldMap, resolve_circle_wall_slide};
use crate::world::schedules::NpcRuntime;
use crate::world::streaming::{Active, PlayerMarker, Resident};
use crate::world::weather::{WeatherKind, WeatherState};

pub const PLAYER_WALK_SPEED: f32 = 90.0;
pub const PLAYER_SPRINT_MULT: f32 = 1.45;
pub const PLAYER_COLLIDER_RADIUS: f32 = 6.0;
pub const DODGE_STAMINA_COST: f32 = 22.0;
pub const DODGE_DURATION_SECS: f32 = 0.28;
pub const DODGE_IFRAME_SECS: f32 = 0.25;
pub const DODGE_SPEED: f32 = 195.0;
pub const SPRINT_STAMINA_DRAIN_PER_SEC: f32 = 16.0;
pub const STAMINA_REGEN_PER_SEC: f32 = 24.0;
pub const STAMINA_REGEN_DELAY_SECS: f32 = 0.50;
pub const BLOCK_STAMINA_COST: f32 = 12.0;
pub const PARRY_WINDOW_SECS: f32 = 0.18;
pub const HITSTOP_SECS: f32 = 0.045;
pub const COMBO_WINDOW_SECS: f32 = 0.55;

#[derive(Component, Debug, Clone)]
pub struct PlayerCombatState {
    pub facing: Vec2,
    pub dodge_timer: f32,
    pub iframe_timer: f32,
    pub dodge_dir: Vec2,
    pub stamina_regen_delay: f32,
    pub combo_step: u8,
    pub combo_reset_timer: f32,
    pub swing_timer: f32,
    pub swing_hit_ids: HashSet<String>,
    pub parry_timer: f32,
    pub is_blocking: bool,
}

impl Default for PlayerCombatState {
    fn default() -> Self {
        Self {
            facing: Vec2::X,
            dodge_timer: 0.0,
            iframe_timer: 0.0,
            dodge_dir: Vec2::X,
            stamina_regen_delay: 0.0,
            combo_step: 0,
            combo_reset_timer: 0.0,
            swing_timer: 0.0,
            swing_hit_ids: HashSet::new(),
            parry_timer: 0.0,
            is_blocking: false,
        }
    }
}

#[derive(Component, Debug, Clone)]
pub struct EnemyEntity {
    pub id: String,
    pub archetype: String,
    pub faction: String,
    pub is_undead: bool,
    pub is_boss: bool,
    pub hp: u32,
    pub max_hp: u32,
    pub attack_damage: u32,
    pub move_speed: f32,
    pub attack_range: f32,
    pub aggro_radius: f32,
    pub heavy_telegraph_secs: f32,
    pub attack_cooldown_secs: f32,
    pub knockback_resistance: f32,
    pub xp_reward: u32,
    pub gold_min: u32,
    pub gold_max: u32,
    pub alive: bool,
    pub facing: Vec2,
    pub telegraph_timer: f32,
    pub attack_cooldown: f32,
    pub stagger_timer: f32,
    pub knockback_vel: Vec2,
    pub boss_phase: u8,
    pub bleed_dmg: u32,
    pub bleed_ticks: u8,
    pub bleed_timer: f32,
    pub engaged_by_player: bool,
    pub alerted: bool,
}

#[derive(Debug, Clone)]
pub struct Projectile {
    pub pos: Vec2,
    pub vel: Vec2,
    pub remaining_dist: f32,
    pub damage: u32,
    pub element: SkillElement,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct CombatFeedback {
    pub hitstop_timer: f32,
    pub hitstop_just_set: bool,
    pub damage_numbers: Vec<u32>,
    pub events: Vec<String>,
    pub projectiles: Vec<Projectile>,
}

impl CombatFeedback {
    pub fn trigger_hitstop(&mut self) {
        self.hitstop_timer = HITSTOP_SECS;
        self.hitstop_just_set = true;
    }

    pub fn push_event(&mut self, ev: impl Into<String>) {
        self.events.push(ev.into());
    }
}

pub fn apply_damage_to_enemy(
    enemy: &mut EnemyEntity,
    mut amount: u32,
    _attacker_pos: Vec2,
    weapon_bonus: WeaponBonus,
    is_player_attack: bool,
    is_templar: bool,
    weather: WeatherKind,
    element: SkillElement,
    registry: &ContentRegistry,
    rpg: &mut PlayerRpg,
    companions: &mut CompanionRoster,
    quests: &mut QuestTracker,
    dungeon_id_opt: Option<&str>,
    dungeon_progress: &mut DungeonProgress,
    boss_defeated_out: &mut bool,
    feedback: &mut CombatFeedback,
    audio: &mut AudioState,
    rng: &mut impl Rng,
) -> u32 {
    if !enemy.alive || amount == 0 {
        return 0;
    }

    if element == SkillElement::Lightning && weather == WeatherKind::Rain {
        amount = ((amount as f32) * 1.35).round() as u32;
        feedback.push_event("rain_lightning_boost");
    }

    if enemy.is_undead && (is_templar || matches!(weapon_bonus, WeaponBonus::UndeadBonus { .. })) {
        amount = ((amount as f32) * 1.35).round() as u32;
    }

    if is_player_attack {
        match weapon_bonus {
            WeaponBonus::FireDamage(extra)
            | WeaponBonus::FrostDamage(extra)
            | WeaponBonus::LightningDamage(extra) => amount += extra,
            WeaponBonus::Bleed {
                damage_per_tick,
                ticks,
            } => {
                enemy.bleed_dmg = damage_per_tick;
                enemy.bleed_ticks = ticks;
                enemy.bleed_timer = 1.0;
                feedback.push_event("bleed_applied");
            }
            WeaponBonus::Lifesteal { percent } => {
                let heal = ((amount as f32) * (f32::from(percent) / 100.0)).round() as u32;
                rpg.hp = (rpg.hp + heal.max(1)).min(rpg.max_hp);
                feedback.push_event("lifesteal_heal");
            }
            WeaponBonus::None | WeaponBonus::UndeadBonus { .. } => {}
        }
    }

    let applied = amount.min(enemy.hp);
    enemy.hp = enemy.hp.saturating_sub(applied);
    if is_player_attack {
        enemy.engaged_by_player = true;
    }
    feedback.damage_numbers.push(applied);
    feedback.push_event(format!("hit:{}:{applied}", enemy.id));
    audio.emit_sfx("sfx_hit");

    if enemy.is_boss && enemy.hp > 0 && enemy.hp <= enemy.max_hp / 2 && enemy.boss_phase == 1 {
        enemy.boss_phase = 2;
        feedback.push_event(format!("boss_phase_2:{}", enemy.id));
    }

    if enemy.hp == 0 {
        enemy.alive = false;
        quests.record_kill(&enemy.archetype);
        if is_player_attack || enemy.engaged_by_player {
            rpg.award_xp(enemy.xp_reward, registry);
            let gold = if enemy.gold_max > enemy.gold_min {
                rng.random_range(enemy.gold_min..=enemy.gold_max)
            } else {
                enemy.gold_min
            };
            rpg.gold = rpg.gold.saturating_add(gold);
            if let Some(def) = registry.enemy(&EnemyId::from(enemy.archetype.as_str())) {
                for drop in &def.loot_table {
                    let roll = rng.random_range(1u8..=100);
                    if roll <= drop.chance_pct {
                        rpg.add_item(drop.item_id.as_str(), 1);
                    }
                }
            }
            if let Some(comp) = companions.active.as_mut() {
                comp.grant_xp(enemy.xp_reward / 2 + 10);
                comp.add_loyalty(8);
            }
            if enemy.is_boss
                && let Some(dg_id) = dungeon_id_opt
            {
                *boss_defeated_out = true;
                dungeon_progress.defeated_bosses.insert(dg_id.to_owned());
            }
        }
        feedback.push_event(format!("kill:{}", enemy.id));
    }

    applied
}

pub fn player_weapon_bonus(rpg: &PlayerRpg, registry: &ContentRegistry) -> (WeaponBonus, u32, f32) {
    let Some(wid) = rpg.equipment.weapon.as_deref() else {
        return (WeaponBonus::None, 8, 28.0);
    };
    let Some(def) = registry.item(&ItemId::from(wid)) else {
        return (WeaponBonus::None, 8, 28.0);
    };
    match def.kind {
        ItemKind::Weapon {
            stamina_cost,
            range,
            bonus,
            ..
        } => (bonus, stamina_cost, range),
        _ => (WeaponBonus::None, 8, 28.0),
    }
}

pub fn execute_skill_slot(
    slot: usize,
    player_pos: Vec2,
    player_combat: &mut PlayerCombatState,
    rpg: &mut PlayerRpg,
    registry: &ContentRegistry,
    weather: &WeatherState,
    companions: &mut CompanionRoster,
    quests: &mut QuestTracker,
    dungeon_progress: &mut DungeonProgress,
    active_dungeon: Option<&mut ActiveDungeon>,
    feedback: &mut CombatFeedback,
    audio: &mut AudioState,
    enemies: &mut [(&mut LogicalPosition, &mut EnemyEntity)],
) -> bool {
    let Some(hslot) = rpg.hotbar_skills.get(slot).cloned() else {
        return false;
    };
    let Some(skill_id) = hslot.skill_id else {
        return false;
    };
    if hslot.cooldown_remaining > 0.0 {
        return false;
    }
    let Some(def) = registry.skill(&crate::data::ids::SkillId::from(skill_id.as_str())) else {
        return false;
    };
    if rpg.mana < def.mana_cost || rpg.stamina < def.stamina_cost {
        return false;
    }

    rpg.mana -= def.mana_cost;
    rpg.stamina -= def.stamina_cost;
    rpg.hotbar_skills[slot].cooldown_remaining = def.cooldown_secs;

    let mut rng = rand::rng();
    match def.kind {
        SkillKind::Heal => {
            let heal = def.base_power + rpg.int_val * 2;
            rpg.hp = (rpg.hp + heal).min(rpg.max_hp);
            feedback.push_event(format!("heal:{heal}"));
            audio.emit_sfx("sfx_heal");
        }
        SkillKind::Projectile => {
            let mut aim = player_combat.facing.normalize_or_zero();
            if aim == Vec2::ZERO {
                aim = Vec2::X;
            }
            // Gently snap aim toward the nearest alive enemy within skill range so keyboard/touch casts feel crisp.
            if let Some(target_pos) = enemies
                .iter()
                .filter(|(_, e)| e.alive)
                .map(|(p, _)| p.0)
                .filter(|p| p.distance(player_pos) <= def.range + 24.0)
                .min_by(|a, b| a.distance(player_pos).total_cmp(&b.distance(player_pos)))
            {
                let d = (target_pos - player_pos).normalize_or_zero();
                if d != Vec2::ZERO {
                    aim = d;
                    player_combat.facing = d;
                }
            }
            let power = def.base_power
                + if def.element == SkillElement::Physical {
                    rpg.agi_val * 2
                } else {
                    rpg.int_val * 2
                };
            feedback.projectiles.push(Projectile {
                pos: player_pos,
                vel: aim * 340.0,
                remaining_dist: def.range + 24.0,
                damage: power,
                element: def.element,
            });
            audio.emit_sfx("sfx_spell");
        }
        SkillKind::MeleeAoe => {
            let power = def.base_power + rpg.str_val + rpg.int_val;
            let is_templar = rpg.class_id == "templar";
            let dg_id = active_dungeon.as_deref().map(|d| d.dungeon_id.as_str().to_owned());
            let mut boss_defeated_now = false;
            for (epos, enemy) in enemies.iter_mut() {
                if enemy.alive && epos.0.distance(player_pos) <= def.range {
                    apply_damage_to_enemy(
                        enemy,
                        power,
                        player_pos,
                        WeaponBonus::None,
                        true,
                        is_templar,
                        weather.current,
                        def.element,
                        registry,
                        rpg,
                        companions,
                        quests,
                        dg_id.as_deref(),
                        dungeon_progress,
                        &mut boss_defeated_now,
                        feedback,
                        audio,
                        &mut rng,
                    );
                }
            }
            if boss_defeated_now && let Some(dg) = active_dungeon {
                dg.boss_defeated = true;
            }
            audio.emit_sfx("sfx_swing");
        }
    }
    true
}

pub fn combat_movement_system(
    time: Res<Time<Fixed>>,
    input: Res<UnifiedPlayerInput>,
    overworld: Option<Res<OverworldMap>>,
    dungeon: Option<Res<ActiveDungeon>>,
    mut clock: ResMut<WorldClock>,
    mut weather: ResMut<WeatherState>,
    mut feedback: ResMut<CombatFeedback>,
    mut rpg: ResMut<PlayerRpg>,
    mut audio: ResMut<AudioState>,
    mut next_state: ResMut<NextState<AppState>>,
    mut player_q: Query<(&mut LogicalPosition, &mut PlayerCombatState), With<PlayerMarker>>,
) {
    if input.pause_just_pressed {
        next_state.set_if_different(AppState::Paused);
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let delta_hours = clock.advance_seconds(dt);
    weather.advance_hours(delta_hours);

    for slot in &mut rpg.hotbar_skills {
        slot.cooldown_remaining = (slot.cooldown_remaining - dt).max(0.0);
    }

    if feedback.hitstop_just_set {
        feedback.hitstop_just_set = false;
    } else if feedback.hitstop_timer > 0.0 {
        feedback.hitstop_timer = (feedback.hitstop_timer - dt).max(0.0);
    }

    let Ok((mut pos, mut combat)) = player_q.single_mut() else {
        return;
    };

    combat.iframe_timer = (combat.iframe_timer - dt).max(0.0);
    combat.parry_timer = (combat.parry_timer - dt).max(0.0);
    combat.combo_reset_timer = (combat.combo_reset_timer - dt).max(0.0);
    if combat.combo_reset_timer == 0.0 {
        combat.combo_step = 0;
    }
    combat.swing_timer = (combat.swing_timer - dt).max(0.0);

    if input.block_just_pressed {
        combat.parry_timer = PARRY_WINDOW_SECS;
    }
    combat.is_blocking = input.block_held && combat.dodge_timer == 0.0;

    let move_dir = if input.move_axis.length_squared() > 0.001 {
        input.move_axis.normalize_or_zero()
    } else {
        Vec2::ZERO
    };
    if move_dir != Vec2::ZERO {
        combat.facing = move_dir;
    }

    if input.dodge_just_pressed && combat.dodge_timer == 0.0 && rpg.stamina >= DODGE_STAMINA_COST {
        rpg.stamina -= DODGE_STAMINA_COST;
        combat.dodge_timer = DODGE_DURATION_SECS;
        combat.iframe_timer = DODGE_IFRAME_SECS;
        combat.dodge_dir = if move_dir != Vec2::ZERO {
            move_dir
        } else {
            combat.facing
        };
        combat.stamina_regen_delay = STAMINA_REGEN_DELAY_SECS;
        audio.emit_sfx("sfx_dodge");
    }

    let mut delta = Vec2::ZERO;
    if combat.dodge_timer > 0.0 {
        combat.dodge_timer = (combat.dodge_timer - dt).max(0.0);
        delta = combat.dodge_dir * DODGE_SPEED * dt;
    } else if move_dir != Vec2::ZERO {
        let sprinting = input.sprint_held && rpg.stamina > 0.0;
        let speed = if sprinting {
            rpg.stamina = (rpg.stamina - SPRINT_STAMINA_DRAIN_PER_SEC * dt).max(0.0);
            combat.stamina_regen_delay = STAMINA_REGEN_DELAY_SECS;
            PLAYER_WALK_SPEED * PLAYER_SPRINT_MULT
        } else {
            PLAYER_WALK_SPEED
        };
        delta = move_dir * speed * dt;
    }

    if combat.stamina_regen_delay > 0.0 {
        combat.stamina_regen_delay = (combat.stamina_regen_delay - dt).max(0.0);
    } else {
        rpg.stamina = (rpg.stamina + STAMINA_REGEN_PER_SEC * dt).min(rpg.max_stamina);
    }

    let is_solid = |pt: Vec2| {
        if let Some(dg) = dungeon.as_deref() {
            dg.is_solid_at(pt)
        } else if let Some(ow) = overworld.as_deref() {
            ow.is_solid_at(pt)
        } else {
            false
        }
    };

    if delta != Vec2::ZERO {
        pos.0 = resolve_circle_wall_slide(pos.0, delta, PLAYER_COLLIDER_RADIUS, is_solid);
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct CombatCtx<'w> {
    registry: Res<'w, ContentRegistry>,
    overworld: Option<Res<'w, OverworldMap>>,
    dungeon: Option<ResMut<'w, ActiveDungeon>>,
    dungeon_progress: ResMut<'w, DungeonProgress>,
    weather: Res<'w, WeatherState>,
    rpg: ResMut<'w, PlayerRpg>,
    rep: ResMut<'w, ReputationState>,
    quests: ResMut<'w, QuestTracker>,
    companions: ResMut<'w, CompanionRoster>,
    feedback: ResMut<'w, CombatFeedback>,
    audio: ResMut<'w, AudioState>,
    world_stats: ResMut<'w, WorldStats>,
    next_state: ResMut<'w, NextState<AppState>>,
}

pub fn combat_resolution_system(
    time: Res<Time<Fixed>>,
    input: Res<UnifiedPlayerInput>,
    mut ctx: CombatCtx<'_>,
    mut player_q: Query<(&LogicalPosition, &mut PlayerCombatState), With<PlayerMarker>>,
    mut enemy_q: Query<
        (&mut LogicalPosition, &mut EnemyEntity),
        (Without<PlayerMarker>, With<Active>),
    >,
    mut npc_q: Query<&mut NpcRuntime>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((player_pos_c, mut combat)) = player_q.single_mut() else {
        return;
    };
    let player_pos = player_pos_c.0;
    let mut rng = rand::rng();

    // Trigger melee swing on attack input.
    let (weapon_bonus, stamina_cost, weapon_range) = player_weapon_bonus(&ctx.rpg, &ctx.registry);
    if input.attack_just_pressed && combat.dodge_timer == 0.0 && ctx.rpg.stamina >= stamina_cost as f32 {
        ctx.rpg.stamina = (ctx.rpg.stamina - stamina_cost as f32).max(0.0);
        combat.stamina_regen_delay = STAMINA_REGEN_DELAY_SECS;
        combat.combo_step = (combat.combo_step % 3) + 1;
        combat.combo_reset_timer = COMBO_WINDOW_SECS;
        combat.swing_timer = 0.14;
        combat.swing_hit_ids.clear();
        ctx.audio.emit_sfx("sfx_swing");

        // Attacking Captain Aldric lowers Oakhaven reputation toward guard hostility.
        for mut npc in &mut npc_q {
            if npc.npc_id == "captain_aldric" && npc.pos.distance(player_pos) <= weapon_range + 16.0 {
                let score = ctx.rep.adjust("Oakhaven", -15);
                if score <= -50 {
                    npc.hostile_to_player = true;
                }
                ctx.feedback.push_event("guard_assault");
            }
        }
    }

    let is_templar = ctx.rpg.class_id == "templar";
    let base_dmg = ctx.rpg.equipment.weapon_damage(&ctx.registry) + ctx.rpg.str_val * 2;
    let combo_mult = match combat.combo_step {
        2 => 1.15,
        3 => 1.35,
        _ => 1.0,
    };

    let dg_id = ctx.dungeon.as_deref().map(|d| d.dungeon_id.clone());
    let mut boss_defeated_now = false;
    let overworld_ref = ctx.overworld.as_deref();
    let dungeon_ref = ctx.dungeon.as_deref();
    let is_solid = |pt: Vec2| {
        if let Some(dg) = dungeon_ref {
            dg.is_solid_at(pt)
        } else if let Some(ow) = overworld_ref {
            ow.is_solid_at(pt)
        } else {
            false
        }
    };

    let oakhaven_hostile = ctx.rep.get("Oakhaven") <= -50;
    let mut active_enemies: Vec<(Mut<'_, LogicalPosition>, Mut<'_, EnemyEntity>)> =
        enemy_q.iter_mut().collect();

    // Update projectiles in flight.
    let mut remaining_projectiles = Vec::new();
    let projectiles = std::mem::take(&mut ctx.feedback.projectiles);
    for mut proj in projectiles {
        let step = proj.vel * dt;
        proj.pos += step;
        proj.remaining_dist -= step.length();
        let mut hit = false;
        for (epos, enemy) in &mut active_enemies {
            if enemy.alive && epos.0.distance(proj.pos) <= 18.0 {
                apply_damage_to_enemy(
                    enemy,
                    proj.damage,
                    proj.pos,
                    WeaponBonus::None,
                    true,
                    is_templar,
                    ctx.weather.current,
                    proj.element,
                    &ctx.registry,
                    &mut ctx.rpg,
                    &mut ctx.companions,
                    &mut ctx.quests,
                    dg_id.as_deref(),
                    &mut ctx.dungeon_progress,
                    &mut boss_defeated_now,
                    &mut ctx.feedback,
                    &mut ctx.audio,
                    &mut rng,
                );
                hit = true;
                break;
            }
        }
        if !hit && proj.remaining_dist > 0.0 && !is_solid(proj.pos) {
            remaining_projectiles.push(proj);
        }
    }
    ctx.feedback.projectiles = remaining_projectiles;

    // Resolve player melee swing hits with per-swing deduplication.
    if combat.swing_timer > 0.0 {
        for (epos, enemy) in &mut active_enemies {
            if !enemy.alive || combat.swing_hit_ids.contains(&enemy.id) {
                continue;
            }
            if epos.0.distance(player_pos) <= weapon_range + 12.0 {
                combat.swing_hit_ids.insert(enemy.id.clone());
                let mut dmg = ((base_dmg as f32) * combo_mult).round() as u32;
                let to_enemy = (epos.0 - player_pos).normalize_or_zero();
                if to_enemy.dot(enemy.facing.normalize_or_zero()) > 0.5 {
                    dmg = ((dmg as f32) * 1.6).round() as u32;
                    ctx.feedback.push_event("backstab");
                }
                apply_damage_to_enemy(
                    enemy,
                    dmg,
                    player_pos,
                    weapon_bonus,
                    true,
                    is_templar,
                    ctx.weather.current,
                    SkillElement::Physical,
                    &ctx.registry,
                    &mut ctx.rpg,
                    &mut ctx.companions,
                    &mut ctx.quests,
                    dg_id.as_deref(),
                    &mut ctx.dungeon_progress,
                    &mut boss_defeated_now,
                    &mut ctx.feedback,
                    &mut ctx.audio,
                    &mut rng,
                );
                let kb_dir = if to_enemy == Vec2::ZERO {
                    combat.facing
                } else {
                    to_enemy
                };
                enemy.knockback_vel = kb_dir * 130.0 * (1.0 - enemy.knockback_resistance);
                ctx.feedback.trigger_hitstop();
            }
        }
    }

    // Apply knockback & bleed ticks even during hitstop tail so combat feels snappy.
    for (epos, enemy) in &mut active_enemies {
        if !enemy.alive {
            continue;
        }
        if enemy.knockback_vel.length_squared() > 1.0 {
            let delta = enemy.knockback_vel * dt;
            epos.0 = resolve_circle_wall_slide(epos.0, delta, 5.0, is_solid);
            enemy.knockback_vel *= (1.0 - 10.0 * dt).max(0.0);
        }
        if enemy.bleed_ticks > 0 {
            enemy.bleed_timer -= dt;
            if enemy.bleed_timer <= 0.0 {
                enemy.bleed_ticks -= 1;
                enemy.bleed_timer = 1.0;
                let bd = enemy.bleed_dmg.min(enemy.hp);
                enemy.hp = enemy.hp.saturating_sub(bd);
                ctx.feedback.damage_numbers.push(bd);
                ctx.feedback.push_event("bleed_tick");
                if enemy.hp == 0 {
                    enemy.alive = false;
                    ctx.quests.record_kill(&enemy.archetype);
                }
            }
        }
    }

    // Companion tactical AI.
    if let Some(comp) = ctx.companions.active.as_mut()
        && !comp.knocked_out
    {
        comp.action_cooldown = (comp.action_cooldown - dt).max(0.0);
        match comp.stance.as_str() {
            "hold_position" => {}
            "defensive" => {
                comp.guarding_timer = (comp.guarding_timer - dt).max(0.0);
                if ctx.rpg.hp < ctx.rpg.max_hp {
                    comp.guarding_timer = 4.0;
                }
                let guard_target = if comp.guarding_timer > 0.0 {
                    active_enemies
                        .iter()
                        .filter(|(_, e)| e.alive && !(e.faction == "guard" && !oakhaven_hostile))
                        .min_by(|a, b| a.0.0.distance(player_pos).total_cmp(&b.0.0.distance(player_pos)))
                        .filter(|(ep, _)| ep.0.distance(player_pos) <= 96.0)
                        .map(|(ep, _)| ep.0)
                } else {
                    None
                };
                let (target_pt, stop_dist) = match guard_target {
                    Some(ep) => (ep, 12.0),
                    None => (player_pos, 26.0),
                };
                let to_target = target_pt - comp.pos;
                if to_target.length() > stop_dist {
                    comp.pos = resolve_circle_wall_slide(
                        comp.pos,
                        to_target.normalize_or_zero() * comp.move_speed * dt,
                        5.0,
                        is_solid,
                    );
                }
                if ctx.rpg.hp < ctx.rpg.max_hp {
                    if comp.action_cooldown == 0.0 {
                        let heal = if comp.heals_player { 14 } else { 8 };
                        ctx.rpg.hp = (ctx.rpg.hp + heal).min(ctx.rpg.max_hp);
                        comp.action_cooldown = 0.90;
                        ctx.feedback.push_event("companion_heal");
                    }
                } else {
                    comp.action_cooldown = 0.90;
                }
            }
            "aggressive" => {
                if let Some((epos, enemy)) = active_enemies
                    .iter_mut()
                    .filter(|(_, e)| e.alive)
                    .min_by(|a, b| a.0.0.distance(comp.pos).total_cmp(&b.0.0.distance(comp.pos)))
                {
                    let d = epos.0.distance(comp.pos);
                    if d <= 320.0 && d > 20.0 {
                        comp.pos = resolve_circle_wall_slide(
                            comp.pos,
                            (epos.0 - comp.pos).normalize_or_zero() * comp.move_speed * dt,
                            5.0,
                            is_solid,
                        );
                    }
                    if d <= 24.0 && comp.action_cooldown == 0.0 {
                        let was_alive = enemy.alive;
                        let mut dummy_roster = CompanionRoster::default();
                        apply_damage_to_enemy(
                            enemy,
                            comp.attack_damage,
                            comp.pos,
                            WeaponBonus::None,
                            false,
                            false,
                            ctx.weather.current,
                            SkillElement::Physical,
                            &ctx.registry,
                            &mut ctx.rpg,
                            &mut dummy_roster,
                            &mut ctx.quests,
                            dg_id.as_deref(),
                            &mut ctx.dungeon_progress,
                            &mut boss_defeated_now,
                            &mut ctx.feedback,
                            &mut ctx.audio,
                            &mut rng,
                        );
                        if was_alive && !enemy.alive {
                            comp.grant_xp(enemy.xp_reward / 2 + 10);
                            comp.add_loyalty(8);
                        }
                        comp.action_cooldown = 0.65;
                    }
                }
            }
            _ => {
                // follow_assist: stick near player and hit enemies the player has engaged.
                let assisted = active_enemies
                    .iter_mut()
                    .filter(|(_, e)| e.alive && e.engaged_by_player)
                    .min_by(|a, b| a.0.0.distance(comp.pos).total_cmp(&b.0.0.distance(comp.pos)));
                if let Some((epos, enemy)) = assisted {
                    let d = epos.0.distance(comp.pos);
                    if d > 20.0 {
                        comp.pos = resolve_circle_wall_slide(
                            comp.pos,
                            (epos.0 - comp.pos).normalize_or_zero() * comp.move_speed * dt,
                            5.0,
                            is_solid,
                        );
                    } else if comp.action_cooldown == 0.0 {
                        let was_alive = enemy.alive;
                        let mut dummy_roster = CompanionRoster::default();
                        apply_damage_to_enemy(
                            enemy,
                            comp.attack_damage,
                            comp.pos,
                            WeaponBonus::None,
                            false,
                            false,
                            ctx.weather.current,
                            SkillElement::Physical,
                            &ctx.registry,
                            &mut ctx.rpg,
                            &mut dummy_roster,
                            &mut ctx.quests,
                            dg_id.as_deref(),
                            &mut ctx.dungeon_progress,
                            &mut boss_defeated_now,
                            &mut ctx.feedback,
                            &mut ctx.audio,
                            &mut rng,
                        );
                        if was_alive && !enemy.alive {
                            comp.grant_xp(enemy.xp_reward / 2 + 10);
                            comp.add_loyalty(8);
                        }
                        comp.action_cooldown = 0.55;
                    }
                } else {
                    let to_p = player_pos - comp.pos;
                    if to_p.length() > 28.0 {
                        comp.pos = resolve_circle_wall_slide(
                            comp.pos,
                            to_p.normalize_or_zero() * comp.move_speed * dt,
                            5.0,
                            is_solid,
                        );
                    }
                }
            }
        }
    }

    // Autonomous bandit vs town_guard skirmishes (zero player reputation impact).
    let mut skirmish_pairs = Vec::new();
    for i in 0..active_enemies.len() {
        if !active_enemies[i].1.alive {
            continue;
        }
        if active_enemies[i].1.faction == "bandit" {
            for j in 0..active_enemies.len() {
                if active_enemies[j].1.alive
                    && active_enemies[j].1.faction == "guard"
                    && active_enemies[i].0.0.distance(active_enemies[j].0.0) <= 180.0
                {
                    skirmish_pairs.push((i, j));
                    break;
                }
            }
        }
    }
    for (bi, gi) in skirmish_pairs {
        let b_pos = active_enemies[bi].0.0;
        let g_pos = active_enemies[gi].0.0;
        let dist = b_pos.distance(g_pos);
        if dist > 22.0 {
            let dir = (g_pos - b_pos).normalize_or_zero();
            active_enemies[bi].0.0 = resolve_circle_wall_slide(b_pos, dir * 52.0 * dt, 5.0, is_solid);
            active_enemies[gi].0.0 = resolve_circle_wall_slide(g_pos, -dir * 52.0 * dt, 5.0, is_solid);
        } else if active_enemies[bi].1.attack_cooldown == 0.0 {
            let gdmg = active_enemies[gi].1.attack_damage;
            let bdmg = active_enemies[bi].1.attack_damage;
            active_enemies[bi].1.hp = active_enemies[bi].1.hp.saturating_sub(gdmg);
            active_enemies[gi].1.hp = active_enemies[gi].1.hp.saturating_sub(bdmg);
            if active_enemies[bi].1.hp == 0 {
                active_enemies[bi].1.alive = false;
            }
            if active_enemies[gi].1.hp == 0 {
                active_enemies[gi].1.alive = false;
            }
            active_enemies[bi].1.attack_cooldown = 1.0;
            ctx.world_stats.faction_skirmish_count = ctx.world_stats.faction_skirmish_count.saturating_add(1);
        }
    }

    // Enemy AI attacks against player or active companion.
    let def_mitigation = ctx.rpg.defense(&ctx.registry) / 3;
    for (epos, enemy) in &mut active_enemies {
        if !enemy.alive {
            continue;
        }
        enemy.attack_cooldown = (enemy.attack_cooldown - dt).max(0.0);
        if enemy.stagger_timer > 0.0 {
            enemy.stagger_timer = (enemy.stagger_timer - dt).max(0.0);
            continue;
        }
        if enemy.faction == "guard" && !oakhaven_hostile {
            continue;
        }

        let target_comp = ctx.companions
            .active
            .as_ref()
            .filter(|c| {
                !c.knocked_out
                    && (c.pos.distance(epos.0) < player_pos.distance(epos.0)
                        || (c.stance == "defensive"
                            && c.guarding_timer > 0.0
                            && c.pos.distance(epos.0) <= 48.0))
            })
            .map(|c| c.pos);
        let (target_pos, target_is_comp) = match target_comp {
            Some(cp) => (cp, true),
            None => (player_pos, false),
        };
        let dist = epos.0.distance(target_pos);
        let dir = (target_pos - epos.0).normalize_or_zero();
        if dir != Vec2::ZERO {
            enemy.facing = dir;
        }
        if !enemy.alerted && dist <= enemy.aggro_radius {
            enemy.alerted = true;
            enemy.attack_cooldown = enemy.attack_cooldown.max(0.55);
        }

        if enemy.telegraph_timer > 0.0 {
            enemy.telegraph_timer = (enemy.telegraph_timer - dt).max(0.0);
            if enemy.telegraph_timer == 0.0 {
                enemy.attack_cooldown = enemy.attack_cooldown_secs;
                if dist <= enemy.attack_range + 16.0 {
                    if target_is_comp {
                        if let Some(comp) = ctx.companions.active.as_mut() {
                            comp.hp = comp.hp.saturating_sub(enemy.attack_damage);
                            if comp.hp == 0 {
                                comp.knocked_out = true;
                                ctx.feedback.push_event("companion_knocked_out");
                            }
                        }
                    } else if combat.iframe_timer > 0.0 {
                        ctx.feedback.push_event("dodge_evade");
                    } else if combat.parry_timer > 0.0 {
                        enemy.stagger_timer = 0.8;
                        ctx.feedback.push_event("parry_stagger");
                        ctx.audio.emit_sfx("sfx_parry");
                    } else if combat.is_blocking && ctx.rpg.stamina >= BLOCK_STAMINA_COST {
                        ctx.rpg.stamina = (ctx.rpg.stamina - BLOCK_STAMINA_COST).max(0.0);
                        combat.stamina_regen_delay = STAMINA_REGEN_DELAY_SECS;
                        let reduced = ((enemy.attack_damage as f32) * 0.35).round().max(1.0) as u32;
                        ctx.rpg.hp = ctx.rpg.hp.saturating_sub(reduced);
                        ctx.feedback.push_event("block_hit");
                    } else {
                        let dmg = enemy.attack_damage.saturating_sub(def_mitigation).max(4);
                        ctx.rpg.hp = ctx.rpg.hp.saturating_sub(dmg);
                        ctx.feedback.push_event(format!("player_hit:{dmg}"));
                    }
                }
            }
            continue;
        }

        if dist <= enemy.attack_range && enemy.attack_cooldown == 0.0 {
            enemy.telegraph_timer = enemy.heavy_telegraph_secs;
        } else if dist <= enemy.aggro_radius && dist > enemy.attack_range * 0.8 {
            epos.0 = resolve_circle_wall_slide(epos.0, dir * enemy.move_speed * dt, 5.0, is_solid);
        }
    }

    // Active dungeon floor/arrow traps and boss completion flag.
    if let Some(dg) = ctx.dungeon.as_deref_mut() {
        if boss_defeated_now {
            dg.boss_defeated = true;
        }
        for trap in &mut dg.traps {
            trap.cooldown = (trap.cooldown - dt).max(0.0);
            if trap.cooldown == 0.0
                && combat.iframe_timer == 0.0
                && trap.pos.distance(player_pos) <= 18.0
            {
                ctx.rpg.hp = ctx.rpg.hp.saturating_sub(trap.damage);
                trap.cooldown = 1.0;
                ctx.feedback.push_event(format!("trap_hit:{}", trap.trap_id));
            }
        }
    }

    if ctx.rpg.hp == 0 {
        ctx.next_state.set_if_different(AppState::GameOver);
    }
}

pub fn spawn_enemy_entity(
    commands: &mut Commands,
    registry: &ContentRegistry,
    id: String,
    archetype: &str,
    pos: Vec2,
    cell: IVec2,
    level_scale: u32,
) {
    let Some(def) = registry.enemy(&EnemyId::from(archetype)) else {
        return;
    };
    let hp_scale = 1.0 + 0.25 * (level_scale.saturating_sub(1) as f32);
    let max_hp = ((def.max_hp as f32) * hp_scale).round() as u32;
    let dmg = ((def.attack_damage as f32) * (1.0 + 0.15 * (level_scale.saturating_sub(1) as f32)))
        .round() as u32;
    commands.spawn((
        LogicalPosition(pos),
        Transform::from_translation(Vec3::new(pos.x, pos.y, 5.0)),
        Resident { cell },
        EnemyEntity {
            id,
            archetype: def.id.as_str().to_owned(),
            faction: def.faction.clone(),
            is_undead: def.is_undead,
            is_boss: def.is_boss,
            hp: max_hp,
            max_hp,
            attack_damage: dmg,
            move_speed: def.move_speed,
            attack_range: def.attack_range,
            aggro_radius: def.aggro_radius,
            heavy_telegraph_secs: def.heavy_telegraph_secs,
            attack_cooldown_secs: def.attack_cooldown_secs,
            knockback_resistance: def.knockback_resistance,
            xp_reward: def.xp_reward,
            gold_min: def.gold_drop.min,
            gold_max: def.gold_drop.max,
            alive: true,
            facing: Vec2::NEG_X,
            telegraph_timer: 0.0,
            attack_cooldown: 0.0,
            stagger_timer: 0.0,
            knockback_vel: Vec2::ZERO,
            boss_phase: 1,
            bleed_dmg: 0,
            bleed_ticks: 0,
            bleed_timer: 0.0,
            engaged_by_player: false,
            alerted: false,
        },
    ));
}
