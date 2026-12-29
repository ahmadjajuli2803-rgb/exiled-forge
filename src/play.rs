use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bevy::audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings};
use bevy::prelude::*;

use crate::audio::AudioState;
use crate::core::input::default_player_input_map;
use crate::core::touch::TouchControlState;
use crate::core::viewport::{
    InGameCamera, LogicalPosition, PIXEL_PERFECT_LAYERS, Z_ACTORS, Z_DECOR, Z_GROUND,
    Z_PROJECTILES, Z_TRAPS, Z_VFX, Z_WORLD_UI, snap_translation,
};
use crate::core::{AppState, GameSet, VisualSet, palette};
use crate::data::ContentRegistry;
use crate::data::ids::{ItemId, NpcId};
use crate::gameplay::combat::{
    CombatFeedback, EnemyEntity, PlayerCombatState, execute_skill_slot, spawn_enemy_entity,
};
use crate::gameplay::companion::CompanionRoster;
use crate::gameplay::narrative::{QuestTracker, ReputationState};
use crate::gameplay::rpg::{MAX_UPGRADE_LEVEL, MerchantRegistry, PlayerRpg, effective_buy_price};
use crate::world::clock::WorldClock;
use crate::world::dungeons::{
    ActiveDungeon, DungeonProgress, generate_procedural_dungeon, load_handcrafted_dungeon,
};
use crate::world::ldtk::{OverworldMap, TILE_SIZE_PX, chunk_cell_for_pos};
use crate::world::schedules::{NpcRuntime, evaluate_schedule};
use crate::world::streaming::{Active, ActiveChunks, PlayerCell, PlayerMarker};
use crate::world::weather::WeatherState;

const SUNKEN_CRYPT_PORTAL: Vec2 = Vec2::new(448.0, 128.0);
const ENDLESS_RIFT_PORTAL: Vec2 = Vec2::new(448.0, 432.0);
const INTERACT_RANGE_PX: f32 = 46.0;

#[derive(Debug, Clone, Copy)]
pub enum UiCommand {
    StartClass(&'static str),
    Resume,
    ReturnToMenu,
    Respawn,
    UseSkill(usize),
    UseHealPotion,
    ToggleTorch,
    Interact,
    BuyShopItem(&'static str),
    CloseShop,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct UiCommandQueue(pub Vec<UiCommand>);

#[derive(Resource, Default, Debug, Clone)]
pub struct UiToast {
    pub message: String,
    pub timer: f32,
}

impl UiToast {
    pub fn show(&mut self, msg: impl Into<String>, secs: f32) {
        self.message = msg.into();
        self.timer = secs;
    }
}

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearbyPrompt(pub Option<&'static str>);

#[derive(Resource, Debug, Clone)]
pub struct ShowcaseAssets(pub Vec<Handle<Image>>);

#[derive(Resource, Debug, Clone)]
struct LiveAssetsDir(PathBuf);

#[derive(Resource, Debug, Clone)]
struct SpriteAtlases {
    tileset: Handle<Image>,
    tile_layout: Handle<TextureAtlasLayout>,
    player: Handle<Image>,
    player_layout: Handle<TextureAtlasLayout>,
    goblin: Handle<Image>,
    goblin_layout: Handle<TextureAtlasLayout>,
    vfx: Handle<Image>,
    vfx_layout: Handle<TextureAtlasLayout>,
    ui_icons: Handle<Image>,
    ui_layout: Handle<TextureAtlasLayout>,
}

#[derive(Resource, Default)]
struct RenderedMapState {
    chunks: HashMap<IVec2, Vec<Entity>>,
    dungeon_id: Option<String>,
    dungeon_tiles: Vec<Entity>,
}

#[derive(Resource, Default)]
struct LiveAudioTrack {
    active_bgm: Option<String>,
    bgm_entity: Option<Entity>,
    was_paused: bool,
}

#[derive(Component)]
struct ShowcaseEntity;

#[derive(Component)]
struct LivePlayerEntity;

#[derive(Component)]
struct LiveWorldEntity;

#[derive(Component)]
struct LiveTileEntity;

#[derive(Component)]
struct LiveVfxEntity;

#[derive(Component)]
struct NocturnalLiveTag;

#[derive(Component)]
struct PlayerSlashVfx;

#[derive(Component)]
struct CompanionSprite;

#[derive(Component)]
struct TelegraphMarker(usize);

#[derive(Component)]
struct ProjectileVfx(usize);

#[derive(Component)]
struct BgmTrack;

#[derive(Component)]
struct SfxClip;

#[derive(Component)]
struct PortalMarker;

fn setup_showcase_and_atlases(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let tileset: Handle<Image> = asset_server.load("sprites/overworld_tileset.png");
    let player_img: Handle<Image> = asset_server.load("sprites/player_sheet.png");
    let goblin_img: Handle<Image> = asset_server.load("sprites/goblin_sheet.png");
    let vfx_img: Handle<Image> = asset_server.load("sprites/vfx_sheet.png");
    let ui_img: Handle<Image> = asset_server.load("sprites/ui_icons.png");

    commands.insert_resource(ShowcaseAssets(vec![
        tileset.clone(),
        player_img.clone(),
        goblin_img.clone(),
        vfx_img.clone(),
        ui_img.clone(),
    ]));

    let tile_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(16, 16),
        8,
        4,
        None,
        None,
    ));
    let player_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(24, 24),
        4,
        5,
        None,
        None,
    ));
    let goblin_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(24, 24),
        4,
        6,
        None,
        None,
    ));
    let vfx_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32),
        4,
        4,
        None,
        None,
    ));
    let ui_layout = atlas_layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(16, 16),
        10,
        2,
        None,
        None,
    ));

    commands.insert_resource(SpriteAtlases {
        tileset: tileset.clone(),
        tile_layout: tile_layout.clone(),
        player: player_img.clone(),
        player_layout: player_layout.clone(),
        goblin: goblin_img.clone(),
        goblin_layout: goblin_layout.clone(),
        vfx: vfx_img.clone(),
        vfx_layout: vfx_layout.clone(),
        ui_icons: ui_img.clone(),
        ui_layout: ui_layout.clone(),
    });

    spawn_showcase_scene(
        &mut commands,
        tileset,
        tile_layout,
        player_img,
        player_layout,
        goblin_img,
        goblin_layout,
        vfx_img,
        vfx_layout,
        ui_img,
        ui_layout,
    );
}

fn spawn_showcase_scene(
    commands: &mut Commands,
    tileset: Handle<Image>,
    tile_layout: Handle<TextureAtlasLayout>,
    player_img: Handle<Image>,
    player_layout: Handle<TextureAtlasLayout>,
    goblin_img: Handle<Image>,
    goblin_layout: Handle<TextureAtlasLayout>,
    vfx_img: Handle<Image>,
    vfx_layout: Handle<TextureAtlasLayout>,
    ui_img: Handle<Image>,
    ui_layout: Handle<TextureAtlasLayout>,
) {
    // Ground plaza and twilight meadow strip centered in the 480x270 canvas.
    for row in -5_i32..=4 {
        for col in -10_i32..=10 {
            let tile_idx = if (-2..=1).contains(&row) && (-5..=5).contains(&col) {
                if (row + col).rem_euclid(2) == 0 { 5 } else { 6 }
            } else if row == 2 && (-5..=5).contains(&col) {
                9
            } else if row == 3 && (-5..=5).contains(&col) {
                8
            } else {
                (row + col).rem_euclid(3) as usize
            };
            commands.spawn((
                Sprite::from_atlas_image(
                    tileset.clone(),
                    TextureAtlas {
                        layout: tile_layout.clone(),
                        index: tile_idx,
                    },
                ),
                Transform::from_translation(snap_translation(
                    Vec2::new(col as f32 * 16.0, row as f32 * 16.0),
                    Z_GROUND,
                )),
                PIXEL_PERFECT_LAYERS,
                ShowcaseEntity,
            ));
        }
    }

    for (x, y, idx) in [(-64.0, 32.0, 30), (64.0, 32.0, 31), (0.0, 16.0, 26)] {
        commands.spawn((
            Sprite::from_atlas_image(
                tileset.clone(),
                TextureAtlas {
                    layout: tile_layout.clone(),
                    index: idx,
                },
            ),
            Transform::from_translation(snap_translation(Vec2::new(x, y), Z_DECOR)),
            PIXEL_PERFECT_LAYERS,
            ShowcaseEntity,
        ));
    }

    commands.spawn((
        Sprite::from_atlas_image(
            player_img,
            TextureAtlas {
                layout: player_layout,
                index: 9,
            },
        ),
        Transform::from_translation(snap_translation(Vec2::new(-32.0, -32.0), Z_ACTORS)),
        PIXEL_PERFECT_LAYERS,
        ShowcaseEntity,
    ));

    let mut goblin_sprite = Sprite::from_atlas_image(
        goblin_img,
        TextureAtlas {
            layout: goblin_layout,
            index: 10,
        },
    );
    goblin_sprite.flip_x = true;
    commands.spawn((
        goblin_sprite,
        Transform::from_translation(snap_translation(Vec2::new(36.0, -32.0), Z_ACTORS)),
        PIXEL_PERFECT_LAYERS,
        ShowcaseEntity,
    ));

    commands.spawn((
        Sprite::from_atlas_image(
            vfx_img.clone(),
            TextureAtlas {
                layout: vfx_layout.clone(),
                index: 1,
            },
        ),
        Transform::from_translation(snap_translation(Vec2::new(-10.0, -30.0), Z_VFX)),
        PIXEL_PERFECT_LAYERS,
        ShowcaseEntity,
    ));
    commands.spawn((
        Sprite::from_atlas_image(
            vfx_img,
            TextureAtlas {
                layout: vfx_layout,
                index: 13,
            },
        ),
        Transform::from_translation(snap_translation(Vec2::new(36.0, -8.0), Z_VFX)),
        PIXEL_PERFECT_LAYERS,
        ShowcaseEntity,
    ));

    for (slot, icon_idx) in [0usize, 1, 2, 3, 4].into_iter().enumerate() {
        commands.spawn((
            Sprite::from_atlas_image(
                ui_img.clone(),
                TextureAtlas {
                    layout: ui_layout.clone(),
                    index: icon_idx,
                },
            ),
            Transform::from_translation(snap_translation(
                Vec2::new(-40.0 + slot as f32 * 20.0, -96.0),
                Z_WORLD_UI,
            )),
            PIXEL_PERFECT_LAYERS,
            ShowcaseEntity,
        ));
    }
}

fn load_overworld_map(assets_dir: &Path) -> Result<OverworldMap, String> {
    #[cfg(target_os = "android")]
    {
        let _ = assets_dir;
        OverworldMap::load_from_android_apk()
    }
    #[cfg(not(target_os = "android"))]
    {
        OverworldMap::load(&assets_dir.join("maps").join("overworld.ldtk"))
    }
}

fn npc_tint(npc_id: &str) -> Color {
    match npc_id {
        "merchant_tomas" => Color::srgb_u8(0xF5, 0xC8, 0x5B),
        "blacksmith_doran" => Color::srgb_u8(0xF0, 0x8A, 0x38),
        "miller_bram" => Color::srgb_u8(0xB4, 0xBC, 0xCB),
        "captain_aldric" => Color::srgb_u8(0x72, 0xBD, 0xFF),
        "innkeeper_mara" => Color::srgb_u8(0xF2, 0x78, 0x82),
        "vesper_nightbroker" => Color::srgb_u8(0xD3, 0x9B, 0xFF),
        _ => Color::WHITE,
    }
}

fn enemy_tint(archetype: &str) -> Color {
    match archetype {
        "goblin" => Color::WHITE,
        "crypt_rat" => Color::srgb_u8(0xB4, 0xA8, 0x9A),
        "shadow_stalker" => Color::srgb_u8(0x9A, 0x78, 0xC9),
        "wraith" => Color::srgb_u8(0x72, 0xBD, 0xFF),
        "bandit" => Color::srgb_u8(0xD9, 0x76, 0x29),
        "town_guard" => Color::srgb_u8(0x72, 0xBD, 0xFF),
        "skeleton_knight" => Color::srgb_u8(0xD8, 0xDE, 0xE9),
        "crypt_warden_boss" | "rift_lord" => Color::srgb_u8(0xF0, 0x8A, 0x38),
        _ => Color::WHITE,
    }
}

fn clear_rendered_tiles(commands: &mut Commands, rendered: &mut RenderedMapState) {
    for (_, ents) in rendered.chunks.drain() {
        for e in ents {
            commands.entity(e).despawn();
        }
    }
    for e in rendered.dungeon_tiles.drain(..) {
        commands.entity(e).despawn();
    }
    rendered.dungeon_id = None;
}

fn spawn_overworld_actors(
    commands: &mut Commands,
    overworld: &OverworldMap,
    registry: &ContentRegistry,
    clock: &WorldClock,
    atlases: &SpriteAtlases,
) {
    let mut chunks: Vec<_> = overworld.chunks.iter().collect();
    chunks.sort_by_key(|(c, _)| (c.x, c.y));
    let mut spawn_idx = 0u32;

    for (&cell, chunk) in chunks {
        for ent in &chunk.entities {
            match ent.identifier.as_str() {
                "NpcSpawn" => {
                    if let Some(npc_id) = ent.fields.get("npc_id")
                        && let Some(def) = registry.npc(&NpcId::from(npc_id.as_str()))
                    {
                        let (activity, pos, shop_open, visible) =
                            evaluate_schedule(def, clock.hour(), clock.is_night());
                        let mut sprite = Sprite::from_atlas_image(
                            atlases.player.clone(),
                            TextureAtlas {
                                layout: atlases.player_layout.clone(),
                                index: 0,
                            },
                        );
                        sprite.color = npc_tint(def.id.as_str());
                        commands.spawn((
                            LiveWorldEntity,
                            crate::world::streaming::Resident { cell },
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
                            sprite,
                            Transform::from_translation(snap_translation(pos, Z_ACTORS)),
                            if visible {
                                Visibility::Visible
                            } else {
                                Visibility::Hidden
                            },
                            PIXEL_PERFECT_LAYERS,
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
                        spawn_enemy_entity(
                            commands,
                            registry,
                            id,
                            enemy_id,
                            ent.world_px,
                            cell,
                            1,
                        );
                        let _ = nocturnal;
                    }
                }
                "DungeonPortal" | "RiftPortal" => {
                    let is_rift = ent.identifier == "RiftPortal";
                    let mut sprite = Sprite::from_atlas_image(
                        atlases.tileset.clone(),
                        TextureAtlas {
                            layout: atlases.tile_layout.clone(),
                            index: 15,
                        },
                    );
                    if is_rift {
                        sprite.color = Color::srgb_u8(0xD3, 0x9B, 0xFF);
                    }
                    commands.spawn((
                        LiveWorldEntity,
                        PortalMarker,
                        sprite,
                        Transform::from_translation(snap_translation(ent.world_px, Z_DECOR)),
                        PIXEL_PERFECT_LAYERS,
                    ));
                }
                "WallTorch" => {
                    commands.spawn((
                        LiveWorldEntity,
                        Sprite::from_atlas_image(
                            atlases.tileset.clone(),
                            TextureAtlas {
                                layout: atlases.tile_layout.clone(),
                                index: 30,
                            },
                        ),
                        Transform::from_translation(snap_translation(ent.world_px, Z_DECOR)),
                        PIXEL_PERFECT_LAYERS,
                    ));
                }
                _ => {}
            }
        }
    }
}

fn spawn_dungeon_actors(
    commands: &mut Commands,
    dungeon: &ActiveDungeon,
    registry: &ContentRegistry,
) {
    let cell = chunk_cell_for_pos(dungeon.spawn_pos);
    for (idx, sp) in dungeon.spawns.iter().enumerate() {
        if sp.is_boss && dungeon.boss_defeated {
            continue;
        }
        let id = format!("{}_{}", sp.enemy_id, idx + 1);
        spawn_enemy_entity(
            commands,
            registry,
            id,
            &sp.enemy_id,
            sp.pos,
            cell,
            dungeon.level_scale,
        );
    }
}

fn spawn_pooled_vfx(commands: &mut Commands, atlases: &SpriteAtlases) {
    commands.spawn((
        LiveVfxEntity,
        PlayerSlashVfx,
        Sprite::from_atlas_image(
            atlases.vfx.clone(),
            TextureAtlas {
                layout: atlases.vfx_layout.clone(),
                index: 1,
            },
        ),
        Transform::default(),
        Visibility::Hidden,
        PIXEL_PERFECT_LAYERS,
    ));

    let mut comp_sprite = Sprite::from_atlas_image(
        atlases.player.clone(),
        TextureAtlas {
            layout: atlases.player_layout.clone(),
            index: 0,
        },
    );
    comp_sprite.color = palette::GOLD_TEXT;
    commands.spawn((
        LiveVfxEntity,
        CompanionSprite,
        comp_sprite,
        Transform::default(),
        Visibility::Hidden,
        PIXEL_PERFECT_LAYERS,
    ));

    for idx in 0..8usize {
        commands.spawn((
            LiveVfxEntity,
            TelegraphMarker(idx),
            Sprite::from_atlas_image(
                atlases.vfx.clone(),
                TextureAtlas {
                    layout: atlases.vfx_layout.clone(),
                    index: 13,
                },
            ),
            Transform::default(),
            Visibility::Hidden,
            PIXEL_PERFECT_LAYERS,
        ));
    }

    for idx in 0..8usize {
        commands.spawn((
            LiveVfxEntity,
            ProjectileVfx(idx),
            Sprite::from_atlas_image(
                atlases.vfx.clone(),
                TextureAtlas {
                    layout: atlases.vfx_layout.clone(),
                    index: 5,
                },
            ),
            Transform::default(),
            Visibility::Hidden,
            PIXEL_PERFECT_LAYERS,
        ));
    }
}

fn start_new_live_game(
    class_id: &str,
    commands: &mut Commands,
    assets_dir: &Path,
    registry: &ContentRegistry,
    atlases: &SpriteAtlases,
    rendered: &mut RenderedMapState,
    touch: &mut TouchControlState,
    toast: &mut UiToast,
    next_state: &mut NextState<AppState>,
    existing_showcase: &Query<Entity, With<ShowcaseEntity>>,
    existing_player: &Query<Entity, With<LivePlayerEntity>>,
    existing_world: &Query<Entity, With<LiveWorldEntity>>,
    existing_vfx: &Query<Entity, With<LiveVfxEntity>>,
    existing_enemies: &Query<Entity, With<EnemyEntity>>,
) {
    let overworld = match load_overworld_map(assets_dir) {
        Ok(m) => m,
        Err(err) => {
            error!("Failed loading overworld map: {err}");
            toast.show(format!("Map load error: {err}"), 6.0);
            return;
        }
    };
    let rpg = match PlayerRpg::from_class(class_id, registry) {
        Ok(r) => r,
        Err(err) => {
            toast.show(format!("Class error: {err}"), 4.0);
            return;
        }
    };

    for e in existing_showcase {
        commands.entity(e).despawn();
    }
    for e in existing_player {
        commands.entity(e).despawn();
    }
    for e in existing_world {
        commands.entity(e).despawn();
    }
    for e in existing_vfx {
        commands.entity(e).despawn();
    }
    for e in existing_enemies {
        commands.entity(e).despawn();
    }
    clear_rendered_tiles(commands, rendered);

    let clock = WorldClock::default();
    let spawn_pos = overworld.spawn_pos;
    spawn_overworld_actors(commands, &overworld, registry, &clock, atlases);
    spawn_pooled_vfx(commands, atlases);

    commands.spawn((
        LivePlayerEntity,
        PlayerMarker,
        LogicalPosition(spawn_pos),
        Transform::from_translation(snap_translation(spawn_pos, Z_ACTORS)),
        PlayerCombatState::default(),
        default_player_input_map(),
        Sprite::from_atlas_image(
            atlases.player.clone(),
            TextureAtlas {
                layout: atlases.player_layout.clone(),
                index: 0,
            },
        ),
        PIXEL_PERFECT_LAYERS,
    ));

    commands.insert_resource(overworld);
    commands.remove_resource::<ActiveDungeon>();
    commands.insert_resource(rpg);
    commands.insert_resource(MerchantRegistry::init_from_content(registry, clock.day));
    commands.insert_resource(ReputationState::default());
    commands.insert_resource(QuestTracker::init_from_content(registry));
    commands.insert_resource(CompanionRoster::default());
    commands.insert_resource(clock);
    commands.insert_resource(WeatherState::seeded(42));
    commands.insert_resource(DungeonProgress::default());
    commands.insert_resource(CombatFeedback::default());
    commands.insert_resource(PlayerCell(chunk_cell_for_pos(spawn_pos)));
    touch.clear_all();
    toast.show("Entered Oakhaven. Drag left to move, tap right pads to fight.", 4.5);
    next_state.set_if_different(AppState::Playing);
}

#[derive(bevy::ecs::system::SystemParam)]
struct LiveCtx<'w> {
    registry: Option<Res<'w, ContentRegistry>>,
    assets_dir: Res<'w, LiveAssetsDir>,
    atlases: Option<Res<'w, SpriteAtlases>>,
    overworld: Option<Res<'w, OverworldMap>>,
    dungeon: Option<Res<'w, ActiveDungeon>>,
    dungeon_progress: ResMut<'w, DungeonProgress>,
    clock: Res<'w, WorldClock>,
    weather: Res<'w, WeatherState>,
    rpg: ResMut<'w, PlayerRpg>,
    merchants: ResMut<'w, MerchantRegistry>,
    rep: ResMut<'w, ReputationState>,
    quests: ResMut<'w, QuestTracker>,
    companions: ResMut<'w, CompanionRoster>,
    feedback: ResMut<'w, CombatFeedback>,
    audio: ResMut<'w, AudioState>,
    touch: ResMut<'w, TouchControlState>,
    rendered: ResMut<'w, RenderedMapState>,
    toast: ResMut<'w, UiToast>,
    prompt: ResMut<'w, NearbyPrompt>,
    cmd_q: ResMut<'w, UiCommandQueue>,
    next_state: ResMut<'w, NextState<AppState>>,
    state: Res<'w, State<AppState>>,
    player_cell: ResMut<'w, PlayerCell>,
}

fn handle_live_commands_and_hotkeys(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut ctx: LiveCtx<'_>,
    existing_showcase: Query<Entity, With<ShowcaseEntity>>,
    existing_player: Query<Entity, With<LivePlayerEntity>>,
    existing_world: Query<Entity, With<LiveWorldEntity>>,
    existing_vfx: Query<Entity, With<LiveVfxEntity>>,
    existing_enemies: Query<Entity, With<EnemyEntity>>,
    mut player_q: Query<(&mut LogicalPosition, &mut PlayerCombatState), With<PlayerMarker>>,
    mut enemy_q: Query<
        (&mut LogicalPosition, &mut EnemyEntity),
        (Without<PlayerMarker>, With<Active>),
    >,
    npc_q: Query<&NpcRuntime>,
) {
    if ctx.toast.timer > 0.0 {
        ctx.toast.timer = (ctx.toast.timer - time.delta_secs()).max(0.0);
    }

    let cur_state = *ctx.state.get();
    if cur_state == AppState::Menu {
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Digit1) {
            ctx.cmd_q.0.push(UiCommand::StartClass("vanguard"));
        } else if keys.just_pressed(KeyCode::Digit2) {
            ctx.cmd_q.0.push(UiCommand::StartClass("shadowblade"));
        } else if keys.just_pressed(KeyCode::Digit3) {
            ctx.cmd_q.0.push(UiCommand::StartClass("arcanist"));
        } else if keys.just_pressed(KeyCode::Digit4) {
            ctx.cmd_q.0.push(UiCommand::StartClass("templar"));
        }
    } else if cur_state == AppState::Paused && keys.just_pressed(KeyCode::Escape) {
        ctx.cmd_q.0.push(UiCommand::Resume);
    } else if cur_state == AppState::Shop && keys.just_pressed(KeyCode::Escape) {
        ctx.cmd_q.0.push(UiCommand::CloseShop);
    } else if cur_state == AppState::Playing {
        if keys.just_pressed(KeyCode::Digit1) {
            ctx.cmd_q.0.push(UiCommand::UseSkill(0));
        }
        if keys.just_pressed(KeyCode::KeyQ) {
            ctx.cmd_q.0.push(UiCommand::UseHealPotion);
        }
        if keys.just_pressed(KeyCode::KeyR) {
            ctx.cmd_q.0.push(UiCommand::ToggleTorch);
        }
        if keys.just_pressed(KeyCode::KeyE) {
            ctx.cmd_q.0.push(UiCommand::Interact);
        }
    }

    // Update nearby interact prompt.
    let player_pos = player_q.single().map(|(p, _)| p.0).unwrap_or(Vec2::ZERO);
    ctx.prompt.0 = if cur_state != AppState::Playing {
        None
    } else if let Some(dg) = ctx.dungeon.as_deref() {
        if dg.spawn_pos.distance(player_pos) <= INTERACT_RANGE_PX {
            Some("EXIT")
        } else if dg.levers.iter().any(|l| l.pos.distance(player_pos) <= INTERACT_RANGE_PX) {
            Some("LEVER")
        } else {
            None
        }
    } else if SUNKEN_CRYPT_PORTAL.distance(player_pos) <= INTERACT_RANGE_PX {
        Some("CRYPT")
    } else if ENDLESS_RIFT_PORTAL.distance(player_pos) <= INTERACT_RANGE_PX {
        Some("RIFT")
    } else if let Some(npc) = npc_q
        .iter()
        .filter(|n| n.visible && n.pos.distance(player_pos) <= INTERACT_RANGE_PX)
        .min_by(|a, b| a.pos.distance(player_pos).total_cmp(&b.pos.distance(player_pos)))
    {
        match npc.npc_id.as_str() {
            "merchant_tomas" => Some("SHOP"),
            "blacksmith_doran" => Some("FORGE"),
            "innkeeper_mara" => Some("REST"),
            "captain_aldric" => Some("ALLY"),
            _ => Some("TALK"),
        }
    } else {
        None
    };

    let cmds = std::mem::take(&mut ctx.cmd_q.0);
    if cmds.is_empty() {
        return;
    }

    let (Some(registry), Some(atlases)) = (ctx.registry.as_deref(), ctx.atlases.as_deref()) else {
        return;
    };

    for cmd in cmds {
        match cmd {
            UiCommand::StartClass(class_id) => {
                start_new_live_game(
                    class_id,
                    &mut commands,
                    &ctx.assets_dir.0,
                    registry,
                    atlases,
                    &mut ctx.rendered,
                    &mut ctx.touch,
                    &mut ctx.toast,
                    &mut ctx.next_state,
                    &existing_showcase,
                    &existing_player,
                    &existing_world,
                    &existing_vfx,
                    &existing_enemies,
                );
            }
            UiCommand::Resume => {
                ctx.touch.clear_all();
                ctx.next_state.set_if_different(AppState::Playing);
            }
            UiCommand::CloseShop => {
                ctx.touch.clear_all();
                ctx.next_state.set_if_different(AppState::Playing);
            }
            UiCommand::ReturnToMenu => {
                for e in &existing_player {
                    commands.entity(e).despawn();
                }
                for e in &existing_world {
                    commands.entity(e).despawn();
                }
                for e in &existing_vfx {
                    commands.entity(e).despawn();
                }
                for e in &existing_enemies {
                    commands.entity(e).despawn();
                }
                clear_rendered_tiles(&mut commands, &mut ctx.rendered);
                commands.remove_resource::<ActiveDungeon>();
                spawn_showcase_scene(
                    &mut commands,
                    atlases.tileset.clone(),
                    atlases.tile_layout.clone(),
                    atlases.player.clone(),
                    atlases.player_layout.clone(),
                    atlases.goblin.clone(),
                    atlases.goblin_layout.clone(),
                    atlases.vfx.clone(),
                    atlases.vfx_layout.clone(),
                    atlases.ui_icons.clone(),
                    atlases.ui_layout.clone(),
                );
                ctx.touch.clear_all();
                ctx.next_state.set_if_different(AppState::Menu);
            }
            UiCommand::Respawn => {
                let spawn = ctx
                    .overworld
                    .as_deref()
                    .map(|m| m.spawn_pos)
                    .unwrap_or(Vec2::new(256.0, 256.0));
                if let Ok((mut p_pos, mut p_combat)) = player_q.single_mut() {
                    p_pos.0 = spawn;
                    *p_combat = PlayerCombatState::default();
                }
                ctx.rpg.hp = ctx.rpg.max_hp;
                ctx.rpg.stamina = ctx.rpg.max_stamina;
                ctx.rpg.mana = ctx.rpg.max_mana;
                ctx.player_cell.0 = chunk_cell_for_pos(spawn);
                if ctx.dungeon.is_some() {
                    for e in &existing_enemies {
                        commands.entity(e).despawn();
                    }
                    commands.remove_resource::<ActiveDungeon>();
                    if let Some(ow) = ctx.overworld.as_deref() {
                        spawn_overworld_actors(&mut commands, ow, registry, &ctx.clock, atlases);
                    }
                }
                ctx.touch.clear_all();
                ctx.toast.show("Respawned at Oakhaven.", 3.0);
                ctx.next_state.set_if_different(AppState::Playing);
            }
            UiCommand::UseSkill(slot) => {
                if let Ok((p_pos, mut p_combat)) = player_q.single_mut() {
                    let mut active_dg = ctx.dungeon.as_deref().cloned();
                    let mut enemy_refs: Vec<(Mut<'_, LogicalPosition>, Mut<'_, EnemyEntity>)> =
                        enemy_q.iter_mut().collect();
                    let mut pairs: Vec<(&mut LogicalPosition, &mut EnemyEntity)> = enemy_refs
                        .iter_mut()
                        .map(|(p, e)| (&mut **p, &mut **e))
                        .collect();
                    let ok = execute_skill_slot(
                        slot,
                        p_pos.0,
                        &mut p_combat,
                        &mut ctx.rpg,
                        registry,
                        &ctx.weather,
                        &mut ctx.companions,
                        &mut ctx.quests,
                        &mut ctx.dungeon_progress,
                        active_dg.as_mut(),
                        &mut ctx.feedback,
                        &mut ctx.audio,
                        &mut pairs,
                    );
                    if let Some(dg) = active_dg {
                        commands.insert_resource(dg);
                    }
                    if !ok {
                        ctx.toast.show("Skill cooling down or low mana/stamina.", 1.8);
                    }
                }
            }
            UiCommand::UseHealPotion => {
                if ctx.rpg.hp >= ctx.rpg.max_hp {
                    ctx.toast.show("HP already full.", 1.5);
                } else if ctx.rpg.remove_item("minor_health_potion", 1).is_ok() {
                    ctx.rpg.hp = (ctx.rpg.hp + 45).min(ctx.rpg.max_hp);
                    ctx.audio.emit_sfx("sfx_heal");
                    ctx.toast.show("Drank Health Potion (+45 HP).", 2.0);
                } else {
                    ctx.toast.show("No Health Potions left.", 2.0);
                }
            }
            UiCommand::ToggleTorch => {
                ctx.rpg.torch_lit = !ctx.rpg.torch_lit;
                ctx.toast.show(
                    if ctx.rpg.torch_lit {
                        "Torch lit."
                    } else {
                        "Torch doused."
                    },
                    1.5,
                );
            }
            UiCommand::BuyShopItem(item_id) => {
                let Some(def) = registry.item(&ItemId::from(item_id)) else {
                    continue;
                };
                let price = effective_buy_price(def.buy_price, ctx.rep.get("Oakhaven"));
                if ctx.rpg.gold < price {
                    ctx.toast.show(format!("Need {price}G (have {}G).", ctx.rpg.gold), 2.5);
                    continue;
                }
                ctx.rpg.gold -= price;
                ctx.rpg.add_item(item_id, 1);
                if matches!(
                    def.kind,
                    crate::data::items::ItemKind::Weapon { .. }
                        | crate::data::items::ItemKind::Armor { .. }
                        | crate::data::items::ItemKind::Accessory { .. }
                ) {
                    let _ = ctx.rpg.equip_item(item_id, registry);
                }
                ctx.toast.show(format!("Bought {} (-{price}G).", def.name), 2.5);
            }
            UiCommand::Interact => {
                let Ok((mut p_pos, _)) = player_q.single_mut() else {
                    continue;
                };
                let pos = p_pos.0;
                if let Some(dg) = ctx.dungeon.as_deref() {
                    if dg.spawn_pos.distance(pos) <= INTERACT_RANGE_PX {
                        let back = dg.return_overworld_pos;
                        for e in &existing_enemies {
                            commands.entity(e).despawn();
                        }
                        commands.remove_resource::<ActiveDungeon>();
                        p_pos.0 = back;
                        ctx.player_cell.0 = chunk_cell_for_pos(back);
                        if let Some(ow) = ctx.overworld.as_deref() {
                            spawn_overworld_actors(&mut commands, ow, registry, &ctx.clock, atlases);
                        }
                        ctx.toast.show("Returned to Oakhaven.", 2.5);
                        continue;
                    }
                    if let Some(lever) = dg
                        .levers
                        .iter()
                        .find(|l| l.pos.distance(pos) <= INTERACT_RANGE_PX)
                    {
                        ctx.dungeon_progress.pulled_levers.insert(lever.lever_id.clone());
                        ctx.dungeon_progress
                            .unlocked_secret_doors
                            .insert(lever.door_id.clone());
                        let mut next_dg = dg.clone();
                        next_dg.unlock_secret_door_tiles();
                        commands.insert_resource(next_dg);
                        ctx.toast.show("Lever pulled. Secret stone door opened.", 3.0);
                        continue;
                    }
                    continue;
                }

                if SUNKEN_CRYPT_PORTAL.distance(pos) <= INTERACT_RANGE_PX {
                    let is_shadow = ctx.rpg.class_id == "shadowblade";
                    match load_handcrafted_dungeon(
                        &ctx.assets_dir.0,
                        "sunken_crypt",
                        pos,
                        &ctx.dungeon_progress,
                        is_shadow,
                    ) {
                        Ok(dg) => {
                            for e in &existing_world {
                                commands.entity(e).despawn();
                            }
                            for e in &existing_enemies {
                                commands.entity(e).despawn();
                            }
                            p_pos.0 = dg.spawn_pos;
                            ctx.player_cell.0 = chunk_cell_for_pos(dg.spawn_pos);
                            spawn_dungeon_actors(&mut commands, &dg, registry);
                            commands.insert_resource(dg);
                            ctx.toast.show("Entered Sunken Crypt. Return to arch to exit.", 3.5);
                        }
                        Err(err) => ctx.toast.show(format!("Crypt error: {err}"), 3.5),
                    }
                    continue;
                }

                if ENDLESS_RIFT_PORTAL.distance(pos) <= INTERACT_RANGE_PX {
                    let seed = u64::from(ctx.clock.day) * 1000
                        + u64::from(ctx.clock.hour()) * 10
                        + u64::from(ctx.rpg.level);
                    let dg = generate_procedural_dungeon(
                        seed,
                        ctx.rpg.level,
                        pos,
                        ctx.rpg.class_id == "shadowblade",
                    );
                    for e in &existing_world {
                        commands.entity(e).despawn();
                    }
                    for e in &existing_enemies {
                        commands.entity(e).despawn();
                    }
                    p_pos.0 = dg.spawn_pos;
                    ctx.player_cell.0 = chunk_cell_for_pos(dg.spawn_pos);
                    spawn_dungeon_actors(&mut commands, &dg, registry);
                    commands.insert_resource(dg);
                    ctx.toast.show("Entered Endless Rift.", 3.0);
                    continue;
                }

                if let Some(npc) = npc_q
                    .iter()
                    .filter(|n| n.visible && n.pos.distance(pos) <= INTERACT_RANGE_PX)
                    .min_by(|a, b| a.pos.distance(pos).total_cmp(&b.pos.distance(pos)))
                {
                    match npc.npc_id.as_str() {
                        "merchant_tomas" => {
                            if npc.shop_open {
                                ctx.merchants.maybe_restock("merchant_tomas", ctx.clock.day, registry);
                                ctx.touch.clear_all();
                                ctx.next_state.set_if_different(AppState::Shop);
                            } else {
                                ctx.toast.show("Tomas is open 08:00 to 18:00.", 2.5);
                            }
                        }
                        "innkeeper_mara" => {
                            ctx.rpg.hp = ctx.rpg.max_hp;
                            ctx.rpg.stamina = ctx.rpg.max_stamina;
                            ctx.rpg.mana = ctx.rpg.max_mana;
                            ctx.audio.emit_sfx("sfx_heal");
                            ctx.toast.show("Rested at the inn. HP, SP, MP restored.", 2.8);
                        }
                        "blacksmith_doran" => {
                            let next = ctx.rpg.equipment.weapon_upgrade_level + 1;
                            if next > MAX_UPGRADE_LEVEL {
                                ctx.toast.show("Weapon already at +5 max.", 2.5);
                            } else if let Some(tier) = registry.upgrade_tier(next) {
                                let has_mats = tier
                                    .materials
                                    .iter()
                                    .all(|m| ctx.rpg.item_qty(m.item_id.as_str()) >= m.quantity);
                                if ctx.rpg.gold >= tier.gold_cost && has_mats {
                                    ctx.rpg.gold -= tier.gold_cost;
                                    for m in &tier.materials {
                                        let _ = ctx.rpg.remove_item(m.item_id.as_str(), m.quantity);
                                    }
                                    ctx.rpg.equipment.weapon_upgrade_level = next;
                                    ctx.toast.show(format!("Forged weapon to +{next}!"), 3.0);
                                } else {
                                    ctx.toast.show(
                                        format!("Forge +{next} needs {}G + iron scrap.", tier.gold_cost),
                                        3.0,
                                    );
                                }
                            }
                        }
                        "captain_aldric" => {
                            let next_comp = match ctx.companions.active.as_ref().map(|c| c.companion_id.as_str()) {
                                Some("ser_kaelen") => "lyra_ashvale",
                                _ => "ser_kaelen",
                            };
                            if ctx.companions.recruit(next_comp, pos + Vec2::new(-18.0, 0.0), registry).is_ok() {
                                let name = if next_comp == "lyra_ashvale" { "Lyra Ashvale" } else { "Ser Kaelen" };
                                ctx.toast.show(format!("{name} joined your party."), 3.0);
                            }
                        }
                        "miller_bram" => {
                            let status = ctx
                                .quests
                                .quests
                                .get("sq_millers_cellar")
                                .map(|q| q.status.clone())
                                .unwrap_or_else(|| "NotStarted".to_owned());
                            if status == "NotStarted" {
                                ctx.quests.accept("sq_millers_cellar");
                                ctx.toast.show("Quest: Hunt 6 crypt rats south of town.", 3.5);
                            } else if status == "Active" {
                                if ctx.quests.kills_complete_for("sq_millers_cellar", registry) {
                                    ctx.quests.complete(
                                        "sq_millers_cellar",
                                        "miller_bram",
                                        registry,
                                        &mut ctx.rpg,
                                        &mut ctx.rep,
                                    );
                                    ctx.toast.show("Quest complete! +180 XP, +95G, +10 Rep.", 3.5);
                                } else {
                                    let count = ctx
                                        .quests
                                        .quests
                                        .get("sq_millers_cellar")
                                        .and_then(|q| q.kill_counts.get("crypt_rat"))
                                        .copied()
                                        .unwrap_or(0);
                                    ctx.toast.show(format!("Crypt rats slain: {count}/6."), 2.5);
                                }
                            } else {
                                ctx.toast.show("Bram thanks you for clearing the cellar.", 2.5);
                            }
                        }
                        _ => {
                            ctx.toast.show("East lever opens the Sunken Crypt vault.", 3.0);
                        }
                    }
                }
            }
        }
    }
}

fn sync_live_schedules_and_nocturnal(
    clock: Res<WorldClock>,
    registry: Option<Res<ContentRegistry>>,
    rep: Res<ReputationState>,
    dungeon: Option<Res<ActiveDungeon>>,
    mut npc_q: Query<&mut NpcRuntime>,
    mut noc_q: Query<&mut EnemyEntity, With<NocturnalLiveTag>>,
) {
    let Some(registry) = registry else {
        return;
    };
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

fn sync_live_tiles(
    state: Res<State<AppState>>,
    mut commands: Commands,
    atlases: Option<Res<SpriteAtlases>>,
    overworld: Option<Res<OverworldMap>>,
    dungeon: Option<Res<ActiveDungeon>>,
    active_chunks: Res<ActiveChunks>,
    mut rendered: ResMut<RenderedMapState>,
) {
    if *state.get() == AppState::Menu {
        return;
    }
    let Some(atlases) = atlases else {
        return;
    };

    if let Some(dg) = dungeon.as_deref() {
        if rendered.dungeon_id.as_deref() == Some(dg.dungeon_id.as_str()) {
            return;
        }
        clear_rendered_tiles(&mut commands, &mut rendered);
        let mut ents = Vec::new();
        for ty in 0..dg.grid_h {
            for tx in 0..dg.grid_w {
                let cell = dg.grid.get(ty * dg.grid_w + tx).copied().unwrap_or(1);
                let idx = if cell == 1 {
                    9
                } else if (tx + ty) % 2 == 0 {
                    5
                } else {
                    6
                };
                let z = if cell == 1 { Z_DECOR } else { Z_GROUND };
                let world = Vec2::new(
                    tx as f32 * TILE_SIZE_PX + 8.0,
                    ty as f32 * TILE_SIZE_PX + 8.0,
                );
                let e = commands
                    .spawn((
                        LiveTileEntity,
                        Sprite::from_atlas_image(
                            atlases.tileset.clone(),
                            TextureAtlas {
                                layout: atlases.tile_layout.clone(),
                                index: idx,
                            },
                        ),
                        Transform::from_translation(snap_translation(world, z)),
                        PIXEL_PERFECT_LAYERS,
                    ))
                    .id();
                ents.push(e);
            }
        }
        for trap in &dg.traps {
            let mut sp = Sprite::from_atlas_image(
                atlases.vfx.clone(),
                TextureAtlas {
                    layout: atlases.vfx_layout.clone(),
                    index: 12,
                },
            );
            sp.color = Color::srgb_u8(0xC9, 0x3B, 0x47);
            ents.push(
                commands
                    .spawn((
                        LiveTileEntity,
                        sp,
                        Transform::from_translation(snap_translation(trap.pos, Z_TRAPS)),
                        PIXEL_PERFECT_LAYERS,
                    ))
                    .id(),
            );
        }
        for lever in &dg.levers {
            ents.push(
                commands
                    .spawn((
                        LiveTileEntity,
                        Sprite::from_atlas_image(
                            atlases.tileset.clone(),
                            TextureAtlas {
                                layout: atlases.tile_layout.clone(),
                                index: 26,
                            },
                        ),
                        Transform::from_translation(snap_translation(lever.pos, Z_DECOR)),
                        PIXEL_PERFECT_LAYERS,
                    ))
                    .id(),
            );
        }
        ents.push(
            commands
                .spawn((
                    LiveTileEntity,
                    Sprite::from_atlas_image(
                        atlases.tileset.clone(),
                        TextureAtlas {
                            layout: atlases.tile_layout.clone(),
                            index: 15,
                        },
                    ),
                    Transform::from_translation(snap_translation(dg.spawn_pos, Z_DECOR)),
                    PIXEL_PERFECT_LAYERS,
                ))
                .id(),
        );
        rendered.dungeon_id = Some(dg.dungeon_id.clone());
        rendered.dungeon_tiles = ents;
        return;
    }

    if rendered.dungeon_id.is_some() {
        clear_rendered_tiles(&mut commands, &mut rendered);
    }
    let Some(ow) = overworld.as_deref() else {
        return;
    };

    let want: Vec<IVec2> = if active_chunks.coords.is_empty() {
        vec![IVec2::ZERO]
    } else {
        active_chunks.coords.clone()
    };

    let stale: Vec<IVec2> = rendered
        .chunks
        .keys()
        .copied()
        .filter(|c| !want.contains(c))
        .collect();
    for cell in stale {
        if let Some(ents) = rendered.chunks.remove(&cell) {
            for e in ents {
                commands.entity(e).despawn();
            }
        }
    }

    for cell in want {
        if rendered.chunks.contains_key(&cell) {
            continue;
        }
        let Some(chunk) = ow.chunks.get(&cell) else {
            continue;
        };
        let mut ents = Vec::with_capacity(chunk.grid_w * chunk.grid_h);
        for ty in 0..chunk.grid_h {
            for tx in 0..chunk.grid_w {
                let val = chunk.grid.get(ty * chunk.grid_w + tx).copied().unwrap_or(0);
                let is_road = cell.y == 0 && (14..=18).contains(&ty);
                let is_plaza = cell == IVec2::ZERO && (10..=22).contains(&tx) && (11..=19).contains(&ty);
                let idx = if val == 1 {
                    if cell == IVec2::ZERO && (8..=23).contains(&tx) && (4..=7).contains(&ty) {
                        25
                    } else {
                        9
                    }
                } else if is_plaza {
                    if (tx + ty) % 2 == 0 { 5 } else { 6 }
                } else if is_road {
                    7
                } else {
                    (tx + ty) % 3
                };
                let z = if val == 1 { Z_DECOR } else { Z_GROUND };
                let world = Vec2::new(
                    cell.x as f32 * 512.0 + tx as f32 * TILE_SIZE_PX + 8.0,
                    cell.y as f32 * 512.0 + ty as f32 * TILE_SIZE_PX + 8.0,
                );
                let e = commands
                    .spawn((
                        LiveTileEntity,
                        Sprite::from_atlas_image(
                            atlases.tileset.clone(),
                            TextureAtlas {
                                layout: atlases.tile_layout.clone(),
                                index: idx,
                            },
                        ),
                        Transform::from_translation(snap_translation(world, z)),
                        PIXEL_PERFECT_LAYERS,
                    ))
                    .id();
                ents.push(e);
            }
        }
        rendered.chunks.insert(cell, ents);
    }
}

fn sync_live_camera(
    state: Res<State<AppState>>,
    player_q: Query<&LogicalPosition, With<PlayerMarker>>,
    mut cam_q: Query<&mut Transform, With<InGameCamera>>,
) {
    let Ok(mut cam_tf) = cam_q.single_mut() else {
        return;
    };
    if *state.get() == AppState::Menu {
        cam_tf.translation.x = 0.0;
        cam_tf.translation.y = 0.0;
        return;
    }
    if let Ok(p) = player_q.single() {
        cam_tf.translation.x = p.0.x.round();
        cam_tf.translation.y = p.0.y.round();
    }
}

fn sync_live_visuals(
    time: Res<Time>,
    mut commands: Commands,
    atlases: Option<Res<SpriteAtlases>>,
    feedback: Res<CombatFeedback>,
    companions: Res<CompanionRoster>,
    input: Res<crate::core::input::UnifiedPlayerInput>,
    registry: Option<Res<ContentRegistry>>,
    missing_enemies: Query<(Entity, &LogicalPosition, &EnemyEntity), Without<Sprite>>,
    mut player_q: Query<
        (&LogicalPosition, &PlayerCombatState, &mut Sprite, &mut Transform),
        (With<PlayerMarker>, Without<EnemyEntity>, Without<NpcRuntime>),
    >,
    mut enemy_q: Query<
        (&LogicalPosition, &EnemyEntity, &mut Sprite, &mut Visibility, &mut Transform),
        (Without<PlayerMarker>, Without<NpcRuntime>),
    >,
    mut npc_q: Query<
        (&NpcRuntime, &mut Visibility, &mut Transform),
        (Without<PlayerMarker>, Without<EnemyEntity>),
    >,
    mut slash_q: Query<
        (&mut Transform, &mut Visibility, &mut Sprite),
        (
            With<PlayerSlashVfx>,
            Without<PlayerMarker>,
            Without<EnemyEntity>,
            Without<NpcRuntime>,
            Without<CompanionSprite>,
            Without<TelegraphMarker>,
            Without<ProjectileVfx>,
        ),
    >,
    mut comp_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<CompanionSprite>,
            Without<PlayerMarker>,
            Without<EnemyEntity>,
            Without<NpcRuntime>,
            Without<PlayerSlashVfx>,
            Without<TelegraphMarker>,
            Without<ProjectileVfx>,
        ),
    >,
    mut tele_q: Query<
        (&TelegraphMarker, &mut Transform, &mut Visibility),
        (
            Without<PlayerMarker>,
            Without<EnemyEntity>,
            Without<NpcRuntime>,
            Without<PlayerSlashVfx>,
            Without<CompanionSprite>,
            Without<ProjectileVfx>,
        ),
    >,
    mut proj_q: Query<
        (&ProjectileVfx, &mut Transform, &mut Visibility),
        (
            Without<PlayerMarker>,
            Without<EnemyEntity>,
            Without<NpcRuntime>,
            Without<PlayerSlashVfx>,
            Without<CompanionSprite>,
            Without<TelegraphMarker>,
        ),
    >,
) {
    let Some(atlases) = atlases else {
        return;
    };
    let t = time.elapsed_secs();
    let frame = (t * 8.0) as usize % 4;

    for (entity, pos, enemy) in &missing_enemies {
        let mut sprite = Sprite::from_atlas_image(
            atlases.goblin.clone(),
            TextureAtlas {
                layout: atlases.goblin_layout.clone(),
                index: 0,
            },
        );
        sprite.color = enemy_tint(&enemy.archetype);
        commands.entity(entity).insert((
            sprite,
            Transform::from_translation(snap_translation(pos.0, Z_ACTORS)),
            PIXEL_PERFECT_LAYERS,
        ));
        if let Some(reg) = registry.as_deref()
            && let Some(def) = reg.enemy(&crate::data::ids::EnemyId::from(enemy.archetype.as_str()))
            && def.nocturnal_only
        {
            commands.entity(entity).insert(NocturnalLiveTag);
        }
    }

    if let Ok((p_pos, combat, mut sprite, mut tf)) = player_q.single_mut() {
        tf.translation = snap_translation(p_pos.0, Z_ACTORS);
        sprite.flip_x = combat.facing.x < -0.1;
        let row = if combat.dodge_timer > 0.0 {
            3
        } else if combat.swing_timer > 0.0 {
            2
        } else if combat.is_blocking || combat.parry_timer > 0.0 {
            4
        } else if input.move_axis.length_squared() > 0.01 {
            1
        } else {
            0
        };
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = row * 4 + frame;
        }
        if let Ok((mut s_tf, mut s_vis, mut s_sp)) = slash_q.single_mut() {
            if combat.swing_timer > 0.0 {
                let offset = combat.facing.normalize_or_zero() * 14.0;
                s_tf.translation = snap_translation(p_pos.0 + offset, Z_VFX);
                s_sp.flip_x = combat.facing.x < 0.0;
                *s_vis = Visibility::Visible;
            } else {
                *s_vis = Visibility::Hidden;
            }
        }
    }

    let mut telegraph_positions = Vec::new();
    for (pos, enemy, mut sprite, mut vis, mut tf) in &mut enemy_q {
        tf.translation = snap_translation(pos.0, Z_ACTORS);
        sprite.flip_x = enemy.facing.x < -0.1;
        if !enemy.alive && enemy.hp > 0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Visible;
        if !enemy.alive {
            if let Some(atlas) = sprite.texture_atlas.as_mut() {
                atlas.index = 23;
            }
            sprite.color = enemy_tint(&enemy.archetype).with_alpha(0.35);
            continue;
        }
        sprite.color = enemy_tint(&enemy.archetype);
        let row = if enemy.stagger_timer > 0.0 {
            4
        } else if enemy.telegraph_timer > 0.0 {
            telegraph_positions.push(pos.0 + Vec2::new(0.0, 20.0));
            2
        } else if enemy.alerted {
            1
        } else {
            0
        };
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = row * 4 + frame;
        }
    }

    for (npc, mut vis, mut tf) in &mut npc_q {
        tf.translation = snap_translation(npc.pos, Z_ACTORS);
        *vis = if npc.visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if let Ok((mut c_tf, mut c_vis)) = comp_q.single_mut() {
        if let Some(comp) = companions.active.as_ref() {
            c_tf.translation = snap_translation(comp.pos, Z_ACTORS);
            *c_vis = Visibility::Visible;
        } else {
            *c_vis = Visibility::Hidden;
        }
    }

    for (marker, mut tf, mut vis) in &mut tele_q {
        if let Some(&tp) = telegraph_positions.get(marker.0) {
            tf.translation = snap_translation(tp, Z_VFX);
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    for (marker, mut tf, mut vis) in &mut proj_q {
        if let Some(proj) = feedback.projectiles.get(marker.0) {
            tf.translation = snap_translation(proj.pos, Z_PROJECTILES);
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_live_audio_playback(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut audio_state: ResMut<AudioState>,
    mut track: ResMut<LiveAudioTrack>,
    bgm_sinks: Query<&AudioSink, With<BgmTrack>>,
) {
    if track.active_bgm != audio_state.current_bgm {
        if let Some(old) = track.bgm_entity.take() {
            commands.entity(old).despawn();
        }
        if let Some(bgm) = audio_state.current_bgm.clone() {
            let handle: Handle<bevy::audio::AudioSource> =
                asset_server.load(format!("audio/{bgm}.wav"));
            let ent = commands
                .spawn((
                    AudioPlayer::new(handle),
                    PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::Linear(0.35)),
                    BgmTrack,
                ))
                .id();
            track.bgm_entity = Some(ent);
        }
        track.active_bgm = audio_state.current_bgm.clone();
    }

    if track.was_paused != audio_state.paused {
        for sink in &bgm_sinks {
            if audio_state.paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
        track.was_paused = audio_state.paused;
    }

    for sfx in audio_state.pending_sfx.drain(..) {
        let handle: Handle<bevy::audio::AudioSource> =
            asset_server.load(format!("audio/{sfx}.wav"));
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(0.65)),
            SfxClip,
        ));
    }
}

pub struct LivePlayPlugin {
    pub assets_dir: PathBuf,
}

impl Plugin for LivePlayPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(LiveAssetsDir(self.assets_dir.clone()))
            .init_resource::<UiCommandQueue>()
            .init_resource::<UiToast>()
            .init_resource::<NearbyPrompt>()
            .init_resource::<RenderedMapState>()
            .init_resource::<LiveAudioTrack>()
            .add_systems(Startup, setup_showcase_and_atlases)
            .add_systems(
                FixedUpdate,
                sync_live_schedules_and_nocturnal.in_set(GameSet::World),
            )
            .add_systems(
                Update,
                (
                    handle_live_commands_and_hotkeys,
                    sync_live_tiles,
                    sync_live_audio_playback,
                )
                    .chain(),
            )
            .add_systems(Update, sync_live_camera.in_set(VisualSet::CameraFollow))
            .add_systems(Update, sync_live_visuals.in_set(VisualSet::UiSync));
    }
}
