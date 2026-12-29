//! Opaque-box E2E test facade wrapping the real Bevy headless App.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::AppLifecycle;

use crate::audio::AudioState;
use crate::core::input::{
    PlayerAction, UnifiedPlayerInput, default_player_input_map, rebind_button_action,
    rebind_move_dpad,
};
use crate::core::touch::{TouchButton, TouchControlState, TouchLayout};
use crate::core::viewport::LogicalPosition;
use crate::core::{AppState, FIXED_SIM_HZ};
use crate::data::ContentRegistry;
use crate::data::ids::{ItemId, NpcId, RecipeId};
use crate::data::items::{ConsumableEffect, ItemKind};
use crate::gameplay::combat::{
    CombatFeedback, EnemyEntity, PlayerCombatState, execute_skill_slot, spawn_enemy_entity,
};
use crate::gameplay::companion::CompanionRoster;
use crate::gameplay::narrative::{
    DialogueSession, QuestTracker, ReputationState, build_dialogue_node, open_npc_dialogue,
};
use crate::gameplay::rpg::{
    MAX_UPGRADE_LEVEL, MerchantRegistry, PlayerRpg, effective_buy_price, effective_sell_price,
    xp_next,
};
use crate::save::{
    SaveFile, SavePayload, SaveSlot, SavedCompanion, SavedEquipment, SavedItemStack,
    SavedMerchantState, SavedQuestState, list_save_slots, read_save_file, write_save_atomic,
};
use crate::world::WorldStats;
use crate::world::clock::WorldClock;
use crate::world::dungeons::{
    ActiveDungeon, DungeonProgress, generate_procedural_dungeon, load_handcrafted_dungeon,
};
use crate::world::ldtk::{OverworldMap, chunk_cell_for_pos};
use crate::world::schedules::{NpcRuntime, evaluate_schedule};
use crate::world::streaming::{Active, ActiveChunks, PlayerCell, PlayerMarker, Resident};
use crate::world::weather::{WeatherKind, WeatherState};
use crate::{ExiledForgeHeadlessPlugin, data};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppStateName {
    Menu,
    Playing,
    Paused,
    Shop,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttributesSnapshot {
    pub str_val: u32,
    pub agi_val: u32,
    pub int_val: u32,
    pub cha_val: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotbarSkillSlot {
    pub skill_id: Option<String>,
    pub cooldown_remaining: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotbarSnapshot {
    pub skills: Vec<HotbarSkillSlot>,
    pub consumables: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSnapshot {
    pub pos: [f32; 2],
    pub hp: u32,
    pub max_hp: u32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub level: u32,
    pub xp: u32,
    pub xp_next: u32,
    pub gold: u32,
    pub attributes: AttributesSnapshot,
    pub unspent_attr_points: u32,
    pub unspent_skill_points: u32,
    pub class_id: String,
    pub is_dodging: bool,
    pub is_invulnerable: bool,
    pub torch_lit: bool,
    pub active_hotbar: HotbarSnapshot,
    pub unlocked_skills: Vec<String>,
    pub defense: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnemySnapshot {
    pub id: String,
    pub archetype: String,
    pub pos: [f32; 2],
    pub hp: u32,
    pub max_hp: u32,
    pub alive: bool,
    pub active: bool,
    pub is_telegraphing: bool,
    pub telegraph_remaining_secs: f32,
    pub is_staggered: bool,
    pub boss_phase: u8,
    pub faction: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStackSnapshot {
    pub item_id: String,
    pub name: String,
    pub rarity: String,
    pub kind: String,
    pub quantity: u32,
    pub upgrade_level: u8,
    pub buy_price: u32,
    pub sell_price: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipmentSnapshot {
    pub weapon: Option<String>,
    pub armor: Option<String>,
    pub offhand: Option<String>,
    pub accessory: Option<String>,
    pub weapon_upgrade_level: u8,
    pub weapon_damage: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopItemSnapshot {
    pub item_id: String,
    pub quantity: u32,
    pub effective_buy_price: u32,
    pub effective_sell_price: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopSnapshot {
    pub npc_id: String,
    pub region: String,
    pub is_open: bool,
    pub last_restock_day: u32,
    pub items: Vec<ShopItemSnapshot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSnapshot {
    pub day: u32,
    pub hour: u8,
    pub minute: u8,
    pub phase: String,
    pub ambient_light_intensity: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NpcSnapshot {
    pub npc_id: String,
    pub pos: [f32; 2],
    pub activity: String,
    pub shop_open: bool,
    pub alive: bool,
    pub visible: bool,
    pub hostile_to_player: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompanionSnapshot {
    pub companion_id: String,
    pub name: String,
    pub pos: [f32; 2],
    pub hp: u32,
    pub max_hp: u32,
    pub level: u32,
    pub xp: u32,
    pub loyalty: u8,
    pub stance: String,
    pub knocked_out: bool,
    pub personal_quest_unlocked: bool,
    pub equipment: EquipmentSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogueOptionSnapshot {
    pub index: usize,
    pub text: String,
    pub available: bool,
    pub requirement_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogueSnapshot {
    pub npc_id: String,
    pub node_id: String,
    pub speaker: String,
    pub text: String,
    pub options: Vec<DialogueOptionSnapshot>,
    pub finished: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestSnapshot {
    pub quest_id: String,
    pub title: String,
    pub is_main_quest: bool,
    pub region: String,
    pub status: String,
    pub objectives_completed: usize,
    pub objectives_total: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DungeonSnapshot {
    pub dungeon_id: String,
    pub is_procedural: bool,
    pub seed: Option<u64>,
    pub level_scale: u32,
    pub room_count: usize,
    pub layout_hash: u64,
    pub connected_entry_to_boss: bool,
    pub enemy_count: usize,
    pub secret_doors_unlocked: usize,
    pub traps_detected: usize,
    pub boss_defeated: bool,
    pub lever_ids: Vec<String>,
    pub lore_note_ids: Vec<String>,
    pub trap_positions: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSlotInfo {
    pub slot: String,
    pub exists: bool,
    pub version: Option<u32>,
    pub class_id: Option<String>,
    pub player_level: Option<u32>,
    pub day: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSnapshot {
    pub current_bgm: Option<String>,
    pub active_ambience: Option<String>,
    pub recent_sfx_count: usize,
    pub paused: bool,
}

#[derive(Component)]
struct OverworldEntityTag;

#[derive(Component)]
struct DungeonEntityTag;

#[derive(Component)]
struct NocturnalTag;

#[derive(Resource, Default, Debug, Clone)]
struct DriverInputOverride {
    move_axis: Vec2,
    sprint: bool,
    block: bool,
    block_just_pressed: bool,
    attack_queued: bool,
    dodge_queued: bool,
}

fn apply_driver_input_override(
    mut ov: ResMut<DriverInputOverride>,
    mut unified: ResMut<UnifiedPlayerInput>,
) {
    if ov.move_axis.length_squared() > 0.0 && unified.move_axis.length_squared() == 0.0 {
        let len = ov.move_axis.length();
        unified.move_axis = if len > 1.0 {
            ov.move_axis / len
        } else {
            ov.move_axis
        };
    }
    if ov.sprint {
        unified.sprint_held = true;
    }
    if ov.block {
        unified.block_held = true;
    }
    if ov.block_just_pressed {
        unified.block_just_pressed = true;
        ov.block_just_pressed = false;
    }
    if ov.attack_queued {
        unified.attack_just_pressed = true;
        ov.attack_queued = false;
    }
    if ov.dodge_queued {
        unified.dodge_just_pressed = true;
        ov.dodge_queued = false;
    }
}

fn sync_schedules_and_nocturnal_system(
    clock: Res<WorldClock>,
    registry: Res<ContentRegistry>,
    rep: Res<ReputationState>,
    dungeon: Option<Res<ActiveDungeon>>,
    mut npc_q: Query<&mut NpcRuntime>,
    mut noc_q: Query<&mut EnemyEntity, With<NocturnalTag>>,
) {
    let hour = clock.hour();
    let is_night = clock.is_night();
    let oakhaven_hostile = rep.get("Oakhaven") <= -50;
    for mut npc in &mut npc_q {
        if let Some(def) = registry.npc(&NpcId::from(npc.npc_id.as_str())) {
            let (activity, pos, shop_open, visible) = evaluate_schedule(def, hour, is_night);
            npc.activity = activity;
            npc.pos = pos;
            npc.shop_open = shop_open;
            npc.visible = visible;
            if npc.npc_id == "captain_aldric" {
                npc.hostile_to_player = oakhaven_hostile;
            }
        }
    }
    if dungeon.is_none() {
        for mut enemy in &mut noc_q {
            if enemy.hp > 0 {
                enemy.alive = is_night;
            }
        }
    }
}

pub struct GameDriver {
    app: App,
    assets_dir: PathBuf,
    save_dir: PathBuf,
    seed: u64,
    player_entity: Entity,
}

impl GameDriver {
    pub fn new(assets_dir: &Path, save_dir: &Path) -> Result<Self, String> {
        Self::new_with_seed(assets_dir, save_dir, 42)
    }

    pub fn new_with_seed(assets_dir: &Path, save_dir: &Path, seed: u64) -> Result<Self, String> {
        let registry =
            data::load_registry_from_dir(assets_dir).map_err(|err| format!("{err}"))?;
        let overworld = OverworldMap::load(&assets_dir.join("maps").join("overworld.ldtk"))?;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / FIXED_SIM_HZ,
            )))
            .insert_resource(registry)
            .insert_resource(overworld.clone())
            .insert_resource(WeatherState::seeded(seed))
            .init_resource::<DriverInputOverride>()
            .add_plugins(ExiledForgeHeadlessPlugin {
                assets_dir: assets_dir.to_path_buf(),
            })
            .add_systems(
                FixedUpdate,
                apply_driver_input_override
                    .in_set(crate::core::GameSet::Input)
                    .after(crate::core::input::sync_unified_input),
            )
            .add_systems(
                FixedUpdate,
                sync_schedules_and_nocturnal_system.in_set(crate::core::GameSet::World),
            );

        let spawn_pos = overworld.spawn_pos;
        let player_entity = app
            .world_mut()
            .spawn((
                PlayerMarker,
                LogicalPosition(spawn_pos),
                Transform::from_translation(Vec3::new(spawn_pos.x, spawn_pos.y, 5.0)),
                PlayerCombatState::default(),
                default_player_input_map(),
            ))
            .id();

        app.world_mut()
            .resource_mut::<PlayerCell>()
            .0 = chunk_cell_for_pos(spawn_pos);

        // Warm up zero-dt initial frame.
        app.update();

        Ok(Self {
            app,
            assets_dir: assets_dir.to_path_buf(),
            save_dir: save_dir.to_path_buf(),
            seed,
            player_entity,
        })
    }

    fn respawn_overworld_entities(&mut self) {
        let existing: Vec<Entity> = self
            .app
            .world_mut()
            .query_filtered::<Entity, Or<(With<OverworldEntityTag>, With<DungeonEntityTag>)>>()
            .iter(self.app.world())
            .collect();
        for e in existing {
            self.app.world_mut().despawn(e);
        }

        let Some(overworld) = self.app.world().get_resource::<OverworldMap>().cloned() else {
            return;
        };
        let Some(registry) = self.app.world().get_resource::<ContentRegistry>().cloned() else {
            return;
        };
        let clock = self.app.world().resource::<WorldClock>().clone();
        let mut spawn_idx = 0u32;

        let mut chunks: Vec<_> = overworld.chunks.iter().collect();
        chunks.sort_by_key(|(c, _)| (c.x, c.y));

        for (&cell, chunk) in chunks {
            for ent in &chunk.entities {
                match ent.identifier.as_str() {
                    "NpcSpawn" => {
                        if let Some(npc_id) = ent.fields.get("npc_id")
                            && let Some(def) = registry.npc(&NpcId::from(npc_id.as_str()))
                        {
                            let (activity, pos, shop_open, visible) =
                                evaluate_schedule(def, clock.hour(), clock.is_night());
                            self.app.world_mut().spawn((
                                OverworldEntityTag,
                                Resident { cell },
                                Active,
                                NpcRuntime {
                                    npc_id: def.id.as_str().to_owned(),
                                    region: def.region.as_str().to_owned(),
                                    pos,
                                    activity,
                                    shop_open,
                                    alive: true,
                                    visible,
                                    hostile_to_player: false,
                                },
                            ));
                        }
                    }
                    "EnemySpawn" => {
                        if let Some(enemy_id) = ent.fields.get("enemy_id") {
                            spawn_idx += 1;
                            let id = format!("{enemy_id}_{spawn_idx}");
                            let nocturnal = ent
                                .fields
                                .get("nocturnal_only")
                                .is_some_and(|v| v == "true");
                            let mut commands = self.app.world_mut().commands();
                            spawn_enemy_entity(
                                &mut commands,
                                &registry,
                                id.clone(),
                                enemy_id,
                                ent.world_px,
                                cell,
                                1,
                            );
                            self.app.world_mut().flush();
                            let mut found = None;
                            let mut q = self.app.world_mut().query::<(Entity, &mut EnemyEntity)>();
                            for (e, mut data) in q.iter_mut(self.app.world_mut()) {
                                if data.id == id {
                                    if nocturnal && !clock.is_night() {
                                        data.alive = false;
                                    }
                                    found = Some(e);
                                    break;
                                }
                            }
                            if let Some(e) = found {
                                self.app.world_mut().entity_mut(e).insert(OverworldEntityTag);
                                if nocturnal {
                                    self.app.world_mut().entity_mut(e).insert(NocturnalTag);
                                }
                                if (cell.x).abs() <= 1 && (cell.y).abs() <= 1 {
                                    self.app.world_mut().entity_mut(e).insert(Active);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn respawn_dungeon_entities(&mut self, dungeon: &ActiveDungeon) {
        let existing: Vec<Entity> = self
            .app
            .world_mut()
            .query_filtered::<Entity, Or<(With<OverworldEntityTag>, With<DungeonEntityTag>)>>()
            .iter(self.app.world())
            .collect();
        for e in existing {
            self.app.world_mut().despawn(e);
        }

        let Some(registry) = self.app.world().get_resource::<ContentRegistry>().cloned() else {
            return;
        };
        let player_cell = chunk_cell_for_pos(dungeon.spawn_pos);
        for (idx, sp) in dungeon.spawns.iter().enumerate() {
            if sp.is_boss && dungeon.boss_defeated {
                continue;
            }
            let id = format!("{}_{}", sp.enemy_id, idx + 1);
            let mut commands = self.app.world_mut().commands();
            spawn_enemy_entity(
                &mut commands,
                &registry,
                id.clone(),
                &sp.enemy_id,
                sp.pos,
                player_cell,
                dungeon.level_scale,
            );
            self.app.world_mut().flush();
            let mut found = None;
            let mut q = self.app.world_mut().query::<(Entity, &EnemyEntity)>();
            for (e, data) in q.iter(self.app.world()) {
                if data.id == id {
                    found = Some(e);
                    break;
                }
            }
            if let Some(e) = found {
                self.app
                    .world_mut()
                    .entity_mut(e)
                    .insert((DungeonEntityTag, Active));
            }
        }
    }

    pub fn start_new_game(&mut self, class: &str) -> Result<(), String> {
        let registry = self
            .app
            .world()
            .resource::<ContentRegistry>()
            .clone();
        let rpg = PlayerRpg::from_class(class, &registry)?;
        let clock = WorldClock::default();
        let merchants = MerchantRegistry::init_from_content(&registry, clock.day);
        let quests = QuestTracker::init_from_content(&registry);
        let spawn_pos = self.app.world().resource::<OverworldMap>().spawn_pos;

        self.app.world_mut().remove_resource::<ActiveDungeon>();
        self.app.world_mut().remove_resource::<DialogueSession>();
        self.app.world_mut().insert_resource(rpg);
        self.app.world_mut().insert_resource(clock);
        self.app.world_mut().insert_resource(WeatherState::seeded(self.seed));
        self.app.world_mut().insert_resource(merchants);
        self.app.world_mut().insert_resource(quests);
        self.app.world_mut().insert_resource(ReputationState::default());
        self.app.world_mut().insert_resource(CompanionRoster::default());
        self.app.world_mut().insert_resource(DungeonProgress::default());
        self.app.world_mut().insert_resource(CombatFeedback::default());
        self.app.world_mut().insert_resource(WorldStats::default());
        self.app.world_mut().insert_resource(DriverInputOverride::default());
        self.app.world_mut().resource_mut::<TouchControlState>().clear_all();

        {
            let mut emut = self.app.world_mut().entity_mut(self.player_entity);
            if let Some(mut lp) = emut.get_mut::<LogicalPosition>() {
                lp.0 = spawn_pos;
            }
            if let Some(mut pc) = emut.get_mut::<PlayerCombatState>() {
                *pc = PlayerCombatState::default();
            }
        }
        self.app.world_mut().resource_mut::<PlayerCell>().0 = chunk_cell_for_pos(spawn_pos);
        self.respawn_overworld_entities();

        self.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set_if_different(AppState::Playing);
        self.step_ticks(2);
        Ok(())
    }

    pub fn step_ticks(&mut self, n: u32) {
        for _ in 0..n {
            self.app.update();
            let pending_auto = self
                .app
                .world()
                .resource::<QuestTracker>()
                .pending_autosave;
            if pending_auto {
                self.app.world_mut().resource_mut::<QuestTracker>().pending_autosave = false;
                let _ = self.save_game("auto");
            }
        }
    }

    pub fn step_seconds(&mut self, secs: f32) {
        let ticks = (secs * FIXED_SIM_HZ as f32).round().max(1.0) as u32;
        self.step_ticks(ticks);
    }

    pub fn app_state(&self) -> AppStateName {
        match self.app.world().resource::<State<AppState>>().get() {
            AppState::Menu => AppStateName::Menu,
            AppState::Playing => AppStateName::Playing,
            AppState::Paused => AppStateName::Paused,
            AppState::Shop => AppStateName::Shop,
            AppState::GameOver => AppStateName::GameOver,
        }
    }

    pub fn set_pause(&mut self, paused: bool) {
        let target = if paused {
            AppState::Paused
        } else {
            AppState::Playing
        };
        self.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set_if_different(target);
        self.app.update();
    }

    pub fn trigger_suspend(&mut self) {
        self.app.world_mut().write_message(AppLifecycle::Suspended);
        self.app.update();
    }

    pub fn trigger_resume(&mut self) {
        self.app.world_mut().write_message(AppLifecycle::Running);
        self.app.update();
    }

    fn dismiss_shop_if_open(&mut self) {
        if *self.app.world().resource::<State<AppState>>().get() == AppState::Shop {
            self.app
                .world_mut()
                .resource_mut::<NextState<AppState>>()
                .set_if_different(AppState::Playing);
            self.app.update();
        }
    }

    pub fn set_move_input(&mut self, dx: f32, dy: f32) {
        if dx.abs() > 0.0 || dy.abs() > 0.0 {
            self.dismiss_shop_if_open();
        }
        self.app.world_mut().resource_mut::<DriverInputOverride>().move_axis = Vec2::new(dx, dy);
    }

    pub fn set_touch_joystick(&mut self, finger_id: u64, dx: f32, dy: f32) {
        let layout = self.app.world().resource::<TouchLayout>().clone();
        let origin = Vec2::new(layout.joystick_center.x, layout.joystick_center.y);
        let mut touch = self.app.world_mut().resource_mut::<TouchControlState>();
        if touch.joystick_finger != Some(finger_id) {
            touch.handle_touch_event(finger_id, TouchPhase::Started, origin, &layout);
        }
        // Invert dy because screen touch coordinates use +Y down.
        let target = origin + Vec2::new(dx, -dy) * layout.joystick_radius;
        touch.handle_touch_event(finger_id, TouchPhase::Moved, target, &layout);
    }

    pub fn press_touch_button(&mut self, finger_id: u64, button: &str) {
        let btn = match button.trim().to_ascii_lowercase().as_str() {
            "attack" => TouchButton::Attack,
            "dodge" => TouchButton::Dodge,
            "block" => TouchButton::Block,
            "sprint" => TouchButton::Sprint,
            "pause" => TouchButton::Pause,
            _ => return,
        };
        let layout = self.app.world().resource::<TouchLayout>().clone();
        let pos = layout.button_rect(btn).center();
        self.app
            .world_mut()
            .resource_mut::<TouchControlState>()
            .handle_touch_event(finger_id, TouchPhase::Started, pos, &layout);
    }

    pub fn release_touch(&mut self, finger_id: u64) {
        let layout = self.app.world().resource::<TouchLayout>().clone();
        self.app
            .world_mut()
            .resource_mut::<TouchControlState>()
            .handle_touch_event(finger_id, TouchPhase::Ended, Vec2::ZERO, &layout);
    }

    pub fn set_sprint(&mut self, active: bool) {
        self.app.world_mut().resource_mut::<DriverInputOverride>().sprint = active;
    }

    pub fn trigger_dodge(&mut self) {
        self.dismiss_shop_if_open();
        self.app.world_mut().resource_mut::<DriverInputOverride>().dodge_queued = true;
    }

    pub fn trigger_attack(&mut self) {
        self.dismiss_shop_if_open();
        self.app.world_mut().resource_mut::<DriverInputOverride>().attack_queued = true;
    }

    pub fn set_block(&mut self, active: bool) {
        let mut ov = self.app.world_mut().resource_mut::<DriverInputOverride>();
        if active && !ov.block {
            ov.block_just_pressed = true;
        }
        ov.block = active;
    }

    pub fn use_hotbar_skill(&mut self, slot: usize) {
        let player_pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| p.0)
            .unwrap_or(Vec2::ZERO);
        let mut combat = self
            .app
            .world()
            .get::<PlayerCombatState>(self.player_entity)
            .cloned()
            .unwrap_or_default();
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let weather = self.app.world().resource::<WeatherState>().clone();
        let mut rpg = self.app.world().resource::<PlayerRpg>().clone();
        let mut companions = self.app.world().resource::<CompanionRoster>().clone();
        let mut quests = self.app.world().resource::<QuestTracker>().clone();
        let mut dg_prog = self.app.world().resource::<DungeonProgress>().clone();
        let mut active_dg = self.app.world().get_resource::<ActiveDungeon>().cloned();
        let mut feedback = self.app.world().resource::<CombatFeedback>().clone();
        let mut audio = self.app.world().resource::<AudioState>().clone();

        let mut enemy_entities: Vec<(Entity, LogicalPosition, EnemyEntity)> = self
            .app
            .world_mut()
            .query_filtered::<(Entity, &LogicalPosition, &EnemyEntity), With<Active>>()
            .iter(self.app.world())
            .map(|(e, p, d)| (e, *p, d.clone()))
            .collect();
        let mut refs: Vec<(&mut LogicalPosition, &mut EnemyEntity)> = enemy_entities
            .iter_mut()
            .map(|(_, p, d)| (p, d))
            .collect();

        execute_skill_slot(
            slot,
            player_pos,
            &mut combat,
            &mut rpg,
            &registry,
            &weather,
            &mut companions,
            &mut quests,
            &mut dg_prog,
            active_dg.as_mut(),
            &mut feedback,
            &mut audio,
            &mut refs,
        );

        for (e, p, d) in enemy_entities {
            let mut emut = self.app.world_mut().entity_mut(e);
            if let Some(mut lp) = emut.get_mut::<LogicalPosition>() {
                *lp = p;
            }
            if let Some(mut ed) = emut.get_mut::<EnemyEntity>() {
                *ed = d;
            }
        }
        if let Some(mut pc) = self
            .app
            .world_mut()
            .entity_mut(self.player_entity)
            .get_mut::<PlayerCombatState>()
        {
            *pc = combat;
        }
        self.app.world_mut().insert_resource(rpg);
        self.app.world_mut().insert_resource(companions);
        self.app.world_mut().insert_resource(quests);
        self.app.world_mut().insert_resource(dg_prog);
        if let Some(dg) = active_dg {
            self.app.world_mut().insert_resource(dg);
        }
        self.app.world_mut().insert_resource(feedback);
        self.app.world_mut().insert_resource(audio);
    }

    pub fn use_hotbar_consumable(&mut self, slot: usize) {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let mut rpg = self.app.world_mut().resource_mut::<PlayerRpg>();
        let Some(Some(item_id)) = rpg.hotbar_consumables.get(slot).cloned() else {
            return;
        };
        let Some(def) = registry.item(&ItemId::from(item_id.as_str())) else {
            return;
        };
        if let ItemKind::Consumable { effect, .. } = def.kind {
            match effect {
                ConsumableEffect::RestoreHp(amount) => {
                    if rpg.remove_item(&item_id, 1).is_ok() {
                        rpg.hp = (rpg.hp + amount).min(rpg.max_hp);
                    }
                }
                ConsumableEffect::RestoreMana(amount) => {
                    if rpg.remove_item(&item_id, 1).is_ok() {
                        rpg.mana = (rpg.mana + amount as f32).min(rpg.max_mana);
                    }
                }
                ConsumableEffect::LightTorch { .. } => {
                    rpg.torch_lit = !rpg.torch_lit;
                }
            }
        }
    }

    pub fn rebind_action(&mut self, action: &str, key: &str) -> Result<(), String> {
        let key_code = parse_key_code(key)?;
        let Some(mut map) = self
            .app
            .world_mut()
            .get_mut::<leafwing_input_manager::prelude::InputMap<PlayerAction>>(self.player_entity)
        else {
            return Err("player input map missing".to_owned());
        };
        match action.trim().to_ascii_lowercase().as_str() {
            "attack" => rebind_button_action(&mut map, PlayerAction::Attack, key_code),
            "dodge" => rebind_button_action(&mut map, PlayerAction::Dodge, key_code),
            "block" => rebind_button_action(&mut map, PlayerAction::Block, key_code),
            "sprint" => rebind_button_action(&mut map, PlayerAction::Sprint, key_code),
            "interact" => rebind_button_action(&mut map, PlayerAction::Interact, key_code),
            "pause" => rebind_button_action(&mut map, PlayerAction::Pause, key_code),
            "skill_1" => rebind_button_action(&mut map, PlayerAction::HotbarSkill1, key_code),
            "skill_2" => rebind_button_action(&mut map, PlayerAction::HotbarSkill2, key_code),
            "skill_3" => rebind_button_action(&mut map, PlayerAction::HotbarSkill3, key_code),
            "skill_4" => rebind_button_action(&mut map, PlayerAction::HotbarSkill4, key_code),
            "move_up" => {
                rebind_move_dpad(&mut map, key_code, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD);
                Ok(())
            }
            other => return Err(format!("unknown action '{other}'")),
        }
        .map_err(|e| e.to_string())
    }

    pub fn player_snapshot(&self) -> PlayerSnapshot {
        let rpg = self.app.world().resource::<PlayerRpg>();
        let registry = self.app.world().resource::<ContentRegistry>();
        let pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| [p.0.x, p.0.y])
            .unwrap_or([0.0, 0.0]);
        let combat = self
            .app
            .world()
            .get::<PlayerCombatState>(self.player_entity)
            .cloned()
            .unwrap_or_default();
        PlayerSnapshot {
            pos,
            hp: rpg.hp,
            max_hp: rpg.max_hp,
            stamina: rpg.stamina,
            max_stamina: rpg.max_stamina,
            mana: rpg.mana,
            max_mana: rpg.max_mana,
            level: rpg.level,
            xp: rpg.xp,
            xp_next: xp_next(rpg.level),
            gold: rpg.gold,
            attributes: AttributesSnapshot {
                str_val: rpg.str_val,
                agi_val: rpg.agi_val,
                int_val: rpg.int_val,
                cha_val: rpg.cha_val,
            },
            unspent_attr_points: rpg.unspent_attr_points,
            unspent_skill_points: rpg.unspent_skill_points,
            class_id: rpg.class_id.clone(),
            is_dodging: combat.dodge_timer > 0.0,
            is_invulnerable: combat.iframe_timer > 0.0,
            torch_lit: rpg.torch_lit,
            active_hotbar: HotbarSnapshot {
                skills: rpg
                    .hotbar_skills
                    .iter()
                    .map(|s| HotbarSkillSlot {
                        skill_id: s.skill_id.clone(),
                        cooldown_remaining: s.cooldown_remaining,
                    })
                    .collect(),
                consumables: rpg.hotbar_consumables.to_vec(),
            },
            unlocked_skills: rpg.unlocked_skills.clone(),
            defense: rpg.defense(registry),
        }
    }

    pub fn nearby_enemies(&self) -> Vec<EnemySnapshot> {
        let mut out = Vec::new();
        for eref in self.app.world().iter_entities() {
            if let (Some(pos), Some(enemy)) =
                (eref.get::<LogicalPosition>(), eref.get::<EnemyEntity>())
            {
                out.push(EnemySnapshot {
                    id: enemy.id.clone(),
                    archetype: enemy.archetype.clone(),
                    pos: [pos.0.x, pos.0.y],
                    hp: enemy.hp,
                    max_hp: enemy.max_hp,
                    alive: enemy.alive,
                    active: eref.contains::<Active>(),
                    is_telegraphing: enemy.telegraph_timer > 0.0,
                    telegraph_remaining_secs: enemy.telegraph_timer,
                    is_staggered: enemy.stagger_timer > 0.0,
                    boss_phase: enemy.boss_phase,
                    faction: enemy.faction.clone(),
                });
            }
        }
        out
    }

    pub fn hitstop_remaining_ms(&self) -> f32 {
        self.app.world().resource::<CombatFeedback>().hitstop_timer * 1000.0
    }

    pub fn recent_damage_numbers(&self) -> Vec<u32> {
        self.app
            .world()
            .resource::<CombatFeedback>()
            .damage_numbers
            .clone()
    }

    pub fn last_combat_events(&self) -> Vec<String> {
        self.app.world().resource::<CombatFeedback>().events.clone()
    }

    pub fn allocate_attribute(&mut self, attr: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        self.app
            .world_mut()
            .resource_mut::<PlayerRpg>()
            .allocate_attribute(attr, &registry)
    }

    pub fn unlock_skill(&mut self, skill_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        self.app
            .world_mut()
            .resource_mut::<PlayerRpg>()
            .unlock_skill(skill_id, &registry)
    }

    pub fn inventory_items(&self) -> Vec<ItemStackSnapshot> {
        let rpg = self.app.world().resource::<PlayerRpg>();
        let registry = self.app.world().resource::<ContentRegistry>();
        rpg.inventory
            .iter()
            .filter_map(|s| {
                let def = registry.item(&ItemId::from(s.item_id.as_str()))?;
                let kind = match def.kind {
                    ItemKind::Weapon { .. } => "weapon",
                    ItemKind::Armor { .. } => "armor",
                    ItemKind::Shield { .. } => "shield",
                    ItemKind::Accessory { .. } => "accessory",
                    ItemKind::Consumable { .. } => "consumable",
                    ItemKind::Material { .. } => "material",
                };
                Some(ItemStackSnapshot {
                    item_id: s.item_id.clone(),
                    name: def.name.clone(),
                    rarity: format!("{:?}", def.rarity),
                    kind: kind.to_owned(),
                    quantity: s.quantity,
                    upgrade_level: s.upgrade_level,
                    buy_price: def.buy_price,
                    sell_price: def.sell_price,
                })
            })
            .collect()
    }

    pub fn equipped_items(&self) -> EquipmentSnapshot {
        let rpg = self.app.world().resource::<PlayerRpg>();
        let registry = self.app.world().resource::<ContentRegistry>();
        EquipmentSnapshot {
            weapon: rpg.equipment.weapon.clone(),
            armor: rpg.equipment.armor.clone(),
            offhand: rpg.equipment.offhand.clone(),
            accessory: rpg.equipment.accessory.clone(),
            weapon_upgrade_level: rpg.equipment.weapon_upgrade_level,
            weapon_damage: rpg.equipment.weapon_damage(registry),
        }
    }

    pub fn equip_item(&mut self, item_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        self.app
            .world_mut()
            .resource_mut::<PlayerRpg>()
            .equip_item(item_id, &registry)
    }

    pub fn interact_merchant(&mut self, npc_id: &str) -> Result<ShopSnapshot, String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let clock = self.app.world().resource::<WorldClock>().clone();
        let rpg = self.app.world().resource::<PlayerRpg>().clone();
        let rep = self.app.world().resource::<ReputationState>().clone();
        let npc_def = registry
            .npc(&NpcId::from(npc_id))
            .ok_or_else(|| format!("unknown merchant '{npc_id}'"))?;
        let (_, _, shop_open, visible) = evaluate_schedule(npc_def, clock.hour(), clock.is_night());
        if !visible || (!shop_open && !npc_def.night_only) {
            return Err(format!("merchant '{npc_id}' is closed right now"));
        }

        let mut merchants = self.app.world_mut().resource_mut::<MerchantRegistry>();
        merchants.maybe_restock(npc_id, clock.day, &registry);
        let shop = merchants
            .shops
            .get(npc_id)
            .ok_or_else(|| format!("no shop inventory for '{npc_id}'"))?;
        let score = rep.get(&shop.region);
        let items = shop
            .stock
            .iter()
            .filter_map(|(id, qty)| {
                let def = registry.item(&ItemId::from(id.as_str()))?;
                Some(ShopItemSnapshot {
                    item_id: id.clone(),
                    quantity: *qty,
                    effective_buy_price: effective_buy_price(def.buy_price, score),
                    effective_sell_price: effective_sell_price(def.buy_price, score, rpg.cha_val),
                })
            })
            .collect();
        let snap = ShopSnapshot {
            npc_id: shop.npc_id.clone(),
            region: shop.region.clone(),
            is_open: true,
            last_restock_day: shop.last_restock_day,
            items,
        };
        self.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set_if_different(AppState::Shop);
        self.app.update();
        Ok(snap)
    }

    pub fn buy_item(&mut self, npc_id: &str, item_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let rep = self.app.world().resource::<ReputationState>().clone();
        let def = registry
            .item(&ItemId::from(item_id))
            .ok_or_else(|| format!("unknown item '{item_id}'"))?;
        let price = {
            let merchants = self.app.world().resource::<MerchantRegistry>();
            let shop = merchants
                .shops
                .get(npc_id)
                .ok_or_else(|| format!("unknown merchant '{npc_id}'"))?;
            let stock_qty = shop
                .stock
                .iter()
                .find(|(id, _)| id == item_id)
                .map(|(_, q)| *q)
                .unwrap_or(0);
            if stock_qty == 0 {
                return Err(format!("item '{item_id}' out of stock"));
            }
            effective_buy_price(def.buy_price, rep.get(&shop.region))
        };

        {
            let mut rpg = self.app.world_mut().resource_mut::<PlayerRpg>();
            if rpg.gold < price {
                return Err(format!("insufficient gold (have {}, need {price})", rpg.gold));
            }
            rpg.gold -= price;
            rpg.add_item(item_id, 1);
        }
        if let Some(shop) = self
            .app
            .world_mut()
            .resource_mut::<MerchantRegistry>()
            .shops
            .get_mut(npc_id)
            && let Some((_, q)) = shop.stock.iter_mut().find(|(id, _)| id == item_id)
        {
            *q = q.saturating_sub(1);
        }
        Ok(())
    }

    pub fn sell_item(&mut self, npc_id: &str, item_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let rep = self.app.world().resource::<ReputationState>().clone();
        let def = registry
            .item(&ItemId::from(item_id))
            .ok_or_else(|| format!("unknown item '{item_id}'"))?;
        let region = self
            .app
            .world()
            .resource::<MerchantRegistry>()
            .shops
            .get(npc_id)
            .map(|s| s.region.clone())
            .ok_or_else(|| format!("unknown merchant '{npc_id}'"))?;
        let mut rpg = self.app.world_mut().resource_mut::<PlayerRpg>();
        let sell = effective_sell_price(def.buy_price, rep.get(&region), rpg.cha_val);
        rpg.remove_item(item_id, 1)?;
        rpg.gold = rpg.gold.saturating_add(sell);
        Ok(())
    }

    pub fn upgrade_weapon(&mut self, item_id: &str) -> Result<u8, String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let mut rpg = self.app.world_mut().resource_mut::<PlayerRpg>();
        if rpg.equipment.weapon.as_deref() != Some(item_id) {
            return Err(format!("weapon '{item_id}' must be equipped to upgrade"));
        }
        let next_tier = rpg.equipment.weapon_upgrade_level + 1;
        if next_tier > MAX_UPGRADE_LEVEL {
            return Err("weapon already at max +5 upgrade tier".to_owned());
        }
        let tier_def = registry
            .upgrade_tier(next_tier)
            .ok_or_else(|| format!("missing upgrade recipe for +{next_tier}"))?;
        if rpg.gold < tier_def.gold_cost {
            return Err(format!(
                "insufficient gold (have {}, need {})",
                rpg.gold, tier_def.gold_cost
            ));
        }
        for mat in &tier_def.materials {
            if rpg.item_qty(mat.item_id.as_str()) < mat.quantity {
                return Err(format!(
                    "missing material '{}' x{}",
                    mat.item_id, mat.quantity
                ));
            }
        }
        rpg.gold -= tier_def.gold_cost;
        for mat in &tier_def.materials {
            rpg.remove_item(mat.item_id.as_str(), mat.quantity)?;
        }
        rpg.equipment.weapon_upgrade_level = next_tier;
        Ok(next_tier)
    }

    pub fn craft_recipe(&mut self, recipe_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let recipe = registry
            .recipe(&RecipeId::from(recipe_id))
            .ok_or_else(|| format!("unknown recipe '{recipe_id}'"))?;
        let mut rpg = self.app.world_mut().resource_mut::<PlayerRpg>();
        if rpg.gold < recipe.gold_cost {
            return Err(format!(
                "insufficient gold (have {}, need {})",
                rpg.gold, recipe.gold_cost
            ));
        }
        for mat in &recipe.materials {
            if rpg.item_qty(mat.item_id.as_str()) < mat.quantity {
                return Err(format!(
                    "missing material '{}' x{}",
                    mat.item_id, mat.quantity
                ));
            }
        }
        rpg.gold -= recipe.gold_cost;
        for mat in &recipe.materials {
            rpg.remove_item(mat.item_id.as_str(), mat.quantity)?;
        }
        rpg.add_item(recipe.output_item.as_str(), 1);
        Ok(())
    }

    pub fn world_clock(&self) -> ClockSnapshot {
        let clk = self.app.world().resource::<WorldClock>();
        let in_dg = self.app.world().contains_resource::<ActiveDungeon>();
        ClockSnapshot {
            day: clk.day,
            hour: clk.hour(),
            minute: clk.minute(),
            phase: clk.phase().to_owned(),
            ambient_light_intensity: clk.ambient_light_intensity(in_dg),
        }
    }

    pub fn advance_game_hours(&mut self, hours: f32) {
        self.app.world_mut().resource_mut::<WorldClock>().advance_hours(hours);
        self.app
            .world_mut()
            .resource_mut::<WeatherState>()
            .advance_hours(hours);
        self.app.update();
    }

    pub fn npc_snapshot(&self, npc_id: &str) -> Option<NpcSnapshot> {
        self.app
            .world()
            .iter_entities()
            .filter_map(|eref| eref.get::<NpcRuntime>())
            .find(|n| n.npc_id == npc_id)
            .map(|n| NpcSnapshot {
                npc_id: n.npc_id.clone(),
                pos: [n.pos.x, n.pos.y],
                activity: n.activity.as_str().to_owned(),
                shop_open: n.shop_open,
                alive: n.alive,
                visible: n.visible,
                hostile_to_player: n.hostile_to_player,
            })
    }

    pub fn weather(&self) -> String {
        self.app
            .world()
            .resource::<WeatherState>()
            .current
            .as_str()
            .to_owned()
    }

    pub fn active_chunk_count(&self) -> usize {
        if self.app.world().contains_resource::<ActiveDungeon>() {
            1
        } else {
            self.app.world().resource::<ActiveChunks>().coords.len()
        }
    }

    pub fn loaded_chunk_coords(&self) -> Vec<(i32, i32)> {
        self.app
            .world()
            .resource::<ActiveChunks>()
            .coords
            .iter()
            .map(|c| (c.x, c.y))
            .collect()
    }

    pub fn region_reputation(&self, region: &str) -> i32 {
        self.app.world().resource::<ReputationState>().get(region)
    }

    pub fn faction_skirmish_count(&self) -> u32 {
        self.app
            .world()
            .resource::<WorldStats>()
            .faction_skirmish_count
    }

    pub fn recruit_companion(&mut self, companion_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| p.0 + Vec2::new(-18.0, 0.0))
            .unwrap_or(Vec2::ZERO);
        self.app
            .world_mut()
            .resource_mut::<CompanionRoster>()
            .recruit(companion_id, pos, &registry)
    }

    pub fn swap_active_companion(&mut self, companion_id: &str) -> Result<(), String> {
        let pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| p.0)
            .unwrap_or(Vec2::ZERO);
        self.app
            .world_mut()
            .resource_mut::<CompanionRoster>()
            .swap_active(companion_id, pos)
    }

    fn snapshot_companion(
        comp: &crate::gameplay::companion::CompanionInstance,
        registry: &ContentRegistry,
    ) -> CompanionSnapshot {
        CompanionSnapshot {
            companion_id: comp.companion_id.clone(),
            name: comp.name.clone(),
            pos: [comp.pos.x, comp.pos.y],
            hp: comp.hp,
            max_hp: comp.max_hp,
            level: comp.level,
            xp: comp.xp,
            loyalty: comp.loyalty,
            stance: comp.stance.clone(),
            knocked_out: comp.knocked_out,
            personal_quest_unlocked: comp.personal_quest_unlocked,
            equipment: EquipmentSnapshot {
                weapon: comp.equipment.weapon.clone(),
                armor: comp.equipment.armor.clone(),
                offhand: comp.equipment.offhand.clone(),
                accessory: comp.equipment.accessory.clone(),
                weapon_upgrade_level: comp.equipment.weapon_upgrade_level,
                weapon_damage: comp.equipment.weapon_damage(registry),
            },
        }
    }

    pub fn active_companion(&self) -> Option<CompanionSnapshot> {
        let registry = self.app.world().resource::<ContentRegistry>();
        self.app
            .world()
            .resource::<CompanionRoster>()
            .active
            .as_ref()
            .map(|c| Self::snapshot_companion(c, registry))
    }

    pub fn benched_companions(&self) -> Vec<CompanionSnapshot> {
        let registry = self.app.world().resource::<ContentRegistry>();
        self.app
            .world()
            .resource::<CompanionRoster>()
            .benched
            .iter()
            .map(|c| Self::snapshot_companion(c, registry))
            .collect()
    }

    pub fn set_companion_stance(&mut self, stance: &str) -> Result<(), String> {
        self.app
            .world_mut()
            .resource_mut::<CompanionRoster>()
            .set_stance(stance)
    }

    pub fn equip_companion_item(&mut self, slot: &str, item_id: &str) -> Result<(), String> {
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let mut rpg = self.app.world().resource::<PlayerRpg>().clone();
        let mut roster = self.app.world().resource::<CompanionRoster>().clone();
        roster.equip_item(slot, item_id, &registry, &mut rpg)?;
        self.app.world_mut().insert_resource(rpg);
        self.app.world_mut().insert_resource(roster);
        Ok(())
    }

    pub fn revive_companion_with_potion(&mut self) -> Result<(), String> {
        let mut rpg = self.app.world().resource::<PlayerRpg>().clone();
        let mut roster = self.app.world().resource::<CompanionRoster>().clone();
        roster.revive_with_potion(&mut rpg)?;
        self.app.world_mut().insert_resource(rpg);
        self.app.world_mut().insert_resource(roster);
        Ok(())
    }

    fn snapshot_dialogue(dlg: &DialogueSession) -> DialogueSnapshot {
        DialogueSnapshot {
            npc_id: dlg.npc_id.clone(),
            node_id: dlg.node_id.clone(),
            speaker: dlg.speaker.clone(),
            text: dlg.text.clone(),
            options: dlg
                .options
                .iter()
                .map(|o| DialogueOptionSnapshot {
                    index: o.index,
                    text: o.text.clone(),
                    available: o.available,
                    requirement_hint: o.requirement_hint.clone(),
                })
                .collect(),
            finished: dlg.finished,
        }
    }

    pub fn start_dialogue(&mut self, npc_id: &str) -> Result<DialogueSnapshot, String> {
        self.dismiss_shop_if_open();
        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let rpg = self.app.world().resource::<PlayerRpg>().clone();
        let rep = self.app.world().resource::<ReputationState>().clone();
        let quests = self.app.world().resource::<QuestTracker>().clone();
        let dlg = open_npc_dialogue(npc_id, &registry, &rpg, &rep, &quests)?;
        let snap = Self::snapshot_dialogue(&dlg);
        self.app.world_mut().insert_resource(dlg);
        Ok(snap)
    }

    pub fn choose_dialogue_option(&mut self, index: usize) -> Result<DialogueSnapshot, String> {
        let dlg = self
            .app
            .world()
            .get_resource::<DialogueSession>()
            .cloned()
            .ok_or_else(|| "no active dialogue session".to_owned())?;
        let opt = dlg
            .options
            .iter()
            .find(|o| o.index == index)
            .ok_or_else(|| format!("invalid dialogue option index {index}"))?
            .clone();
        if !opt.available {
            return Err("dialogue option is locked by requirement".to_owned());
        }

        let registry = self.app.world().resource::<ContentRegistry>().clone();
        let mut rpg = self.app.world().resource::<PlayerRpg>().clone();
        let mut rep = self.app.world().resource::<ReputationState>().clone();
        let mut quests = self.app.world().resource::<QuestTracker>().clone();
        let mut roster = self.app.world().resource::<CompanionRoster>().clone();

        if let Some(qid) = &opt.accept_quest {
            quests.accept(qid);
        }
        if let Some(qid) = &opt.fail_quest {
            quests.fail(qid);
        }
        if let Some(qid) = &opt.complete_quest {
            quests.complete(qid, &dlg.npc_id, &registry, &mut rpg, &mut rep);
            if let Some(comp) = roster.active.as_mut() {
                comp.add_loyalty(15);
            }
        }
        for (region, delta) in &opt.rep_delta {
            rep.adjust(region, *delta);
        }
        if opt.is_companion_bond
            && let Some(comp) = roster.active.as_mut()
            && comp.companion_id == dlg.npc_id
        {
            comp.add_loyalty(15);
        }

        let pending_auto = quests.pending_autosave;
        quests.pending_autosave = false;

        self.app.world_mut().insert_resource(rpg.clone());
        self.app.world_mut().insert_resource(rep.clone());
        self.app.world_mut().insert_resource(quests);
        self.app.world_mut().insert_resource(roster);

        if pending_auto {
            let _ = self.save_game("auto");
        }

        let next = if let Some(next_id) = &opt.next_node {
            build_dialogue_node(&dlg.npc_id, next_id, &registry, &rpg, &rep).unwrap_or(
                DialogueSession {
                    npc_id: dlg.npc_id,
                    node_id: next_id.clone(),
                    speaker: dlg.speaker,
                    text: "...".to_owned(),
                    options: Vec::new(),
                    finished: true,
                },
            )
        } else {
            DialogueSession {
                npc_id: dlg.npc_id,
                node_id: format!("{}_end", dlg.node_id),
                speaker: dlg.speaker,
                text: "Understood.".to_owned(),
                options: Vec::new(),
                finished: true,
            }
        };
        let snap = Self::snapshot_dialogue(&next);
        self.app.world_mut().insert_resource(next);
        Ok(snap)
    }

    pub fn quest_status(&self, quest_id: &str) -> Option<QuestSnapshot> {
        let registry = self.app.world().resource::<ContentRegistry>();
        let def = registry.quest(&crate::data::ids::QuestId::from(quest_id))?;
        let tracker = self.app.world().resource::<QuestTracker>();
        let rt = tracker.quests.get(quest_id)?;
        let (done, total) = tracker.objectives_progress(quest_id, registry);
        Some(QuestSnapshot {
            quest_id: def.id.as_str().to_owned(),
            title: def.title.clone(),
            is_main_quest: def.is_main_quest,
            region: def.region.as_str().to_owned(),
            status: rt.status.clone(),
            objectives_completed: done,
            objectives_total: total,
        })
    }

    fn snapshot_dungeon(
        dg: &ActiveDungeon,
        progress: &DungeonProgress,
    ) -> DungeonSnapshot {
        DungeonSnapshot {
            dungeon_id: dg.dungeon_id.clone(),
            is_procedural: dg.is_procedural,
            seed: dg.seed,
            level_scale: dg.level_scale,
            room_count: dg.room_count,
            layout_hash: dg.layout_hash,
            connected_entry_to_boss: dg.connected_entry_to_boss,
            enemy_count: dg.spawns.len(),
            secret_doors_unlocked: progress.unlocked_secret_doors.len(),
            traps_detected: dg.traps_detected,
            boss_defeated: dg.boss_defeated,
            lever_ids: dg.levers.iter().map(|l| l.lever_id.clone()).collect(),
            lore_note_ids: dg.lore_notes.iter().map(|n| n.note_id.clone()).collect(),
            trap_positions: dg.traps.iter().map(|t| [t.pos.x, t.pos.y]).collect(),
        }
    }

    pub fn enter_handcrafted_dungeon(
        &mut self,
        dungeon_id: &str,
    ) -> Result<DungeonSnapshot, String> {
        self.dismiss_shop_if_open();
        let return_pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| p.0)
            .unwrap_or(Vec2::new(256.0, 256.0));
        let is_shadowblade = self.app.world().resource::<PlayerRpg>().class_id == "shadowblade";
        let progress = self.app.world().resource::<DungeonProgress>().clone();
        let dg = load_handcrafted_dungeon(
            &self.assets_dir,
            dungeon_id,
            return_pos,
            &progress,
            is_shadowblade,
        )?;
        let spawn = dg.spawn_pos;
        if let Some(mut lp) = self
            .app
            .world_mut()
            .entity_mut(self.player_entity)
            .get_mut::<LogicalPosition>()
        {
            lp.0 = spawn;
        }
        if let Some(comp) = self.app.world_mut().resource_mut::<CompanionRoster>().active.as_mut() {
            comp.pos = spawn + Vec2::new(-12.0, 0.0);
        }
        self.app.world_mut().resource_mut::<PlayerCell>().0 = chunk_cell_for_pos(spawn);
        self.respawn_dungeon_entities(&dg);
        let snap = Self::snapshot_dungeon(&dg, &progress);
        self.app.world_mut().insert_resource(dg);
        let _ = self.save_game("auto");
        self.app.update();
        Ok(snap)
    }

    pub fn enter_procedural_dungeon(&mut self, seed: u64) -> Result<DungeonSnapshot, String> {
        self.dismiss_shop_if_open();
        let return_pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| p.0)
            .unwrap_or(Vec2::new(256.0, 256.0));
        let rpg = self.app.world().resource::<PlayerRpg>();
        let level = rpg.level;
        let is_shadowblade = rpg.class_id == "shadowblade";
        let dg = generate_procedural_dungeon(seed, level, return_pos, is_shadowblade);
        let spawn = dg.spawn_pos;
        if let Some(mut lp) = self
            .app
            .world_mut()
            .entity_mut(self.player_entity)
            .get_mut::<LogicalPosition>()
        {
            lp.0 = spawn;
        }
        if let Some(comp) = self.app.world_mut().resource_mut::<CompanionRoster>().active.as_mut() {
            comp.pos = spawn + Vec2::new(-12.0, 0.0);
        }
        self.respawn_dungeon_entities(&dg);
        let progress = self.app.world().resource::<DungeonProgress>().clone();
        let snap = Self::snapshot_dungeon(&dg, &progress);
        self.app.world_mut().insert_resource(dg);
        let _ = self.save_game("auto");
        self.app.update();
        Ok(snap)
    }

    pub fn exit_dungeon(&mut self) -> Result<(), String> {
        let return_pos = self
            .app
            .world_mut()
            .remove_resource::<ActiveDungeon>()
            .map(|d| d.return_overworld_pos)
            .ok_or_else(|| "not inside a dungeon".to_owned())?;
        if let Some(mut lp) = self
            .app
            .world_mut()
            .entity_mut(self.player_entity)
            .get_mut::<LogicalPosition>()
        {
            lp.0 = return_pos;
        }
        self.app.world_mut().resource_mut::<PlayerCell>().0 = chunk_cell_for_pos(return_pos);
        self.respawn_overworld_entities();
        self.app.update();
        Ok(())
    }

    pub fn pull_dungeon_lever(&mut self, lever_id: &str) -> Result<(), String> {
        let door_id = {
            let dg = self
                .app
                .world()
                .get_resource::<ActiveDungeon>()
                .ok_or_else(|| "not inside a dungeon".to_owned())?;
            dg.levers
                .iter()
                .find(|l| l.lever_id == lever_id)
                .map(|l| l.door_id.clone())
                .ok_or_else(|| format!("unknown lever '{lever_id}'"))?
        };
        {
            let mut progress = self.app.world_mut().resource_mut::<DungeonProgress>();
            progress.pulled_levers.insert(lever_id.to_owned());
            progress.unlocked_secret_doors.insert(door_id);
        }
        if let Some(mut dg) = self.app.world_mut().get_resource_mut::<ActiveDungeon>() {
            dg.unlock_secret_door_tiles();
        }
        Ok(())
    }

    pub fn inspect_lore_note(&mut self, note_id: &str) -> Result<String, String> {
        let dg = self
            .app
            .world()
            .get_resource::<ActiveDungeon>()
            .ok_or_else(|| "not inside a dungeon".to_owned())?;
        dg.lore_notes
            .iter()
            .find(|n| n.note_id == note_id)
            .map(|n| n.text.clone())
            .ok_or_else(|| format!("unknown lore note '{note_id}'"))
    }

    fn save_companion(c: &crate::gameplay::companion::CompanionInstance) -> SavedCompanion {
        SavedCompanion {
            companion_id: c.companion_id.clone(),
            pos: [c.pos.x, c.pos.y],
            hp: c.hp,
            max_hp: c.max_hp,
            level: c.level,
            xp: c.xp,
            loyalty: c.loyalty,
            stance: c.stance.clone(),
            knocked_out: c.knocked_out,
            personal_quest_unlocked: c.personal_quest_unlocked,
            equipment: SavedEquipment {
                weapon: c.equipment.weapon.clone(),
                armor: c.equipment.armor.clone(),
                offhand: c.equipment.offhand.clone(),
                accessory: c.equipment.accessory.clone(),
                weapon_upgrade_level: c.equipment.weapon_upgrade_level,
            },
        }
    }

    pub fn save_game(&mut self, slot: &str) -> Result<(), String> {
        let parsed = SaveSlot::parse(slot).map_err(|e| e.to_string())?;
        let rpg = self.app.world().resource::<PlayerRpg>();
        let pos = self
            .app
            .world()
            .get::<LogicalPosition>(self.player_entity)
            .map(|p| [p.0.x, p.0.y])
            .unwrap_or([256.0, 256.0]);
        let clock = self.app.world().resource::<WorldClock>();
        let weather = self.app.world().resource::<WeatherState>();
        let rep = self.app.world().resource::<ReputationState>();
        let merchants = self.app.world().resource::<MerchantRegistry>();
        let quests = self.app.world().resource::<QuestTracker>();
        let roster = self.app.world().resource::<CompanionRoster>();
        let dg_prog = self.app.world().resource::<DungeonProgress>();

        let payload = SavePayload {
            class_id: rpg.class_id.clone(),
            player_pos: pos,
            hp: rpg.hp,
            stamina: rpg.stamina,
            mana: rpg.mana,
            level: rpg.level,
            xp: rpg.xp,
            gold: rpg.gold,
            str_val: rpg.str_val,
            agi_val: rpg.agi_val,
            int_val: rpg.int_val,
            cha_val: rpg.cha_val,
            unspent_attr_points: rpg.unspent_attr_points,
            unspent_skill_points: rpg.unspent_skill_points,
            unlocked_skills: rpg.unlocked_skills.clone(),
            hotbar_skills: std::array::from_fn(|i| rpg.hotbar_skills[i].skill_id.clone()),
            hotbar_consumables: rpg.hotbar_consumables.clone(),
            torch_lit: rpg.torch_lit,
            inventory: rpg
                .inventory
                .iter()
                .map(|s| SavedItemStack {
                    item_id: s.item_id.clone(),
                    quantity: s.quantity,
                    upgrade_level: s.upgrade_level,
                })
                .collect(),
            equipment: SavedEquipment {
                weapon: rpg.equipment.weapon.clone(),
                armor: rpg.equipment.armor.clone(),
                offhand: rpg.equipment.offhand.clone(),
                accessory: rpg.equipment.accessory.clone(),
                weapon_upgrade_level: rpg.equipment.weapon_upgrade_level,
            },
            clock_day: clock.day,
            clock_hour_f32: clock.hour_f32,
            weather: weather.current.as_str().to_owned(),
            reputations: rep.entries(),
            merchant_states: merchants
                .shops
                .values()
                .map(|s| SavedMerchantState {
                    npc_id: s.npc_id.clone(),
                    last_restock_day: s.last_restock_day,
                    stock: s.stock.clone(),
                })
                .collect(),
            quests: quests
                .quests
                .values()
                .map(|q| SavedQuestState {
                    quest_id: q.quest_id.clone(),
                    status: q.status.clone(),
                    kill_counts: q.kill_counts.iter().map(|(k, &v)| (k.clone(), v)).collect(),
                    talked_npcs: q.talked_npcs.clone(),
                })
                .collect(),
            active_companion: roster.active.as_ref().map(Self::save_companion),
            benched_companions: roster.benched.iter().map(Self::save_companion).collect(),
            pulled_levers: dg_prog.pulled_levers.iter().cloned().collect(),
            unlocked_secret_doors: dg_prog.unlocked_secret_doors.iter().cloned().collect(),
            defeated_bosses: dg_prog.defeated_bosses.iter().cloned().collect(),
            opened_chests: dg_prog.opened_chests.iter().cloned().collect(),
            rng_seed: self.seed,
        };
        let save = SaveFile::new(payload);
        write_save_atomic(&self.save_dir, parsed, &save)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn load_game(&mut self, slot: &str) -> Result<(), String> {
        let parsed = SaveSlot::parse(slot).map_err(|e| e.to_string())?;
        let save = read_save_file(&self.save_dir, parsed).map_err(|e| e.to_string())?;
        let p = save.payload;
        let registry = self.app.world().resource::<ContentRegistry>().clone();

        let mut rpg = PlayerRpg::from_class(&p.class_id, &registry)?;
        rpg.level = p.level;
        rpg.xp = p.xp;
        rpg.gold = p.gold;
        rpg.str_val = p.str_val;
        rpg.agi_val = p.agi_val;
        rpg.int_val = p.int_val;
        rpg.cha_val = p.cha_val;
        rpg.unspent_attr_points = p.unspent_attr_points;
        rpg.unspent_skill_points = p.unspent_skill_points;
        rpg.unlocked_skills = p.unlocked_skills;
        for i in 0..4 {
            rpg.hotbar_skills[i].skill_id = p.hotbar_skills[i].clone();
        }
        rpg.hotbar_consumables = p.hotbar_consumables;
        rpg.torch_lit = p.torch_lit;
        rpg.inventory = p
            .inventory
            .into_iter()
            .map(|s| crate::gameplay::rpg::InventoryStack {
                item_id: s.item_id,
                quantity: s.quantity,
                upgrade_level: s.upgrade_level,
            })
            .collect();
        rpg.equipment = crate::gameplay::rpg::EquipmentSlots {
            weapon: p.equipment.weapon,
            armor: p.equipment.armor,
            offhand: p.equipment.offhand,
            accessory: p.equipment.accessory,
            weapon_upgrade_level: p.equipment.weapon_upgrade_level,
        };
        rpg.recalc_derived_stats(&registry, false);
        rpg.hp = p.hp.min(rpg.max_hp);
        rpg.stamina = p.stamina.min(rpg.max_stamina);
        rpg.mana = p.mana.min(rpg.max_mana);

        let mut rep = ReputationState::default();
        for (region, score) in p.reputations {
            rep.set(&region, score);
        }

        let mut merchants = MerchantRegistry::init_from_content(&registry, p.clock_day);
        for ms in p.merchant_states {
            if let Some(shop) = merchants.shops.get_mut(&ms.npc_id) {
                shop.last_restock_day = ms.last_restock_day;
                shop.stock = ms.stock;
            }
        }

        let mut quests = QuestTracker::init_from_content(&registry);
        for qs in p.quests {
            if let Some(q) = quests.quests.get_mut(&qs.quest_id) {
                q.status = qs.status;
                q.kill_counts = qs.kill_counts.into_iter().collect();
                q.talked_npcs = qs.talked_npcs;
            }
        }

        let mut weather = WeatherState::seeded(p.rng_seed);
        weather.current = WeatherKind::from_name(&p.weather);

        let restore_comp = |sc: SavedCompanion, registry: &ContentRegistry| {
            let def = registry.companion(&crate::data::ids::CompanionId::from(sc.companion_id.as_str()));
            crate::gameplay::companion::CompanionInstance {
                companion_id: sc.companion_id,
                name: def.map(|d| d.name.clone()).unwrap_or_default(),
                pos: Vec2::new(sc.pos[0], sc.pos[1]),
                hp: sc.hp,
                max_hp: sc.max_hp,
                attack_damage: def.map(|d| d.attack_damage).unwrap_or(12),
                move_speed: def.map(|d| d.move_speed).unwrap_or(82.0),
                heals_player: def.is_some_and(|d| d.heals_player),
                level: sc.level,
                xp: sc.xp,
                loyalty: sc.loyalty,
                stance: sc.stance,
                knocked_out: sc.knocked_out,
                personal_quest_unlocked: sc.personal_quest_unlocked,
                equipment: crate::gameplay::rpg::EquipmentSlots {
                    weapon: sc.equipment.weapon,
                    armor: sc.equipment.armor,
                    offhand: sc.equipment.offhand,
                    accessory: sc.equipment.accessory,
                    weapon_upgrade_level: sc.equipment.weapon_upgrade_level,
                },
                action_cooldown: 0.0,
                guarding_timer: 0.0,
            }
        };
        let roster = CompanionRoster {
            active: p.active_companion.map(|c| restore_comp(c, &registry)),
            benched: p
                .benched_companions
                .into_iter()
                .map(|c| restore_comp(c, &registry))
                .collect(),
        };

        let dg_prog = DungeonProgress {
            pulled_levers: p.pulled_levers.into_iter().collect(),
            unlocked_secret_doors: p.unlocked_secret_doors.into_iter().collect(),
            defeated_bosses: p.defeated_bosses.into_iter().collect(),
            opened_chests: p.opened_chests.into_iter().collect(),
        };

        let pos = Vec2::new(p.player_pos[0], p.player_pos[1]);
        self.app.world_mut().remove_resource::<ActiveDungeon>();
        self.app.world_mut().insert_resource(rpg);
        self.app.world_mut().insert_resource(WorldClock {
            day: p.clock_day,
            hour_f32: p.clock_hour_f32,
        });
        self.app.world_mut().insert_resource(weather);
        self.app.world_mut().insert_resource(rep);
        self.app.world_mut().insert_resource(merchants);
        self.app.world_mut().insert_resource(quests);
        self.app.world_mut().insert_resource(roster);
        self.app.world_mut().insert_resource(dg_prog);
        if let Some(mut lp) = self
            .app
            .world_mut()
            .entity_mut(self.player_entity)
            .get_mut::<LogicalPosition>()
        {
            lp.0 = pos;
        }
        self.app.world_mut().resource_mut::<PlayerCell>().0 = chunk_cell_for_pos(pos);
        self.respawn_overworld_entities();
        self.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set_if_different(AppState::Playing);
        self.app.update();
        Ok(())
    }

    pub fn list_saves(&self) -> Vec<SaveSlotInfo> {
        list_save_slots(&self.save_dir)
            .into_iter()
            .map(|s| SaveSlotInfo {
                slot: s.slot,
                exists: s.exists,
                version: s.version,
                class_id: s.class_id,
                player_level: s.player_level,
                day: s.day,
            })
            .collect()
    }

    pub fn audio_state(&self) -> AudioSnapshot {
        let audio = self.app.world().resource::<AudioState>();
        AudioSnapshot {
            current_bgm: audio.current_bgm.clone(),
            active_ambience: audio.active_ambience.clone(),
            recent_sfx_count: audio.recent_sfx_count,
            paused: audio.paused,
        }
    }
}

fn parse_key_code(key: &str) -> Result<KeyCode, String> {
    match key {
        "KeyJ" => Ok(KeyCode::KeyJ),
        "KeyK" => Ok(KeyCode::KeyK),
        "KeyL" => Ok(KeyCode::KeyL),
        "KeyF" => Ok(KeyCode::KeyF),
        "KeyE" => Ok(KeyCode::KeyE),
        "KeyW" => Ok(KeyCode::KeyW),
        "KeyA" => Ok(KeyCode::KeyA),
        "KeyS" => Ok(KeyCode::KeyS),
        "KeyD" => Ok(KeyCode::KeyD),
        "Space" => Ok(KeyCode::Space),
        "ArrowUp" => Ok(KeyCode::ArrowUp),
        "ArrowDown" => Ok(KeyCode::ArrowDown),
        "ArrowLeft" => Ok(KeyCode::ArrowLeft),
        "ArrowRight" => Ok(KeyCode::ArrowRight),
        "ShiftLeft" => Ok(KeyCode::ShiftLeft),
        "ShiftRight" => Ok(KeyCode::ShiftRight),
        "Digit1" => Ok(KeyCode::Digit1),
        "Digit2" => Ok(KeyCode::Digit2),
        "Digit3" => Ok(KeyCode::Digit3),
        "Digit4" => Ok(KeyCode::Digit4),
        "Digit5" => Ok(KeyCode::Digit5),
        other => Err(format!("unsupported key '{other}'")),
    }
}
