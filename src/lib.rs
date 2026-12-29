pub mod audio;
pub mod core;
pub mod data;
pub mod e2e_api;
pub mod gameplay;
pub mod save;
pub mod ui;
pub mod world;

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::{Window, WindowPlugin, WindowResolution};
use bevy::winit::WinitSettings;

use crate::audio::AudioPlugin;
use crate::core::viewport::{
    PIXEL_PERFECT_LAYERS, Z_ACTORS, Z_DECOR, Z_GROUND, Z_VFX, Z_WORLD_UI, snap_translation,
};
use crate::core::{CoreHeadlessPlugin, CorePlugin};
use crate::data::ids::{EnemyId, ItemId};
use crate::data::{DataPlugin, load_registry_from_dir};
use crate::gameplay::GameplayPlugin;
use crate::ui::UiPlugin;
use crate::world::WorldPlugin;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

pub const REQUIRED_SPRITES: &[(&str, u32, u32)] = &[
    ("sprites/player_sheet.png", 96, 120),
    ("sprites/goblin_sheet.png", 96, 144),
    ("sprites/overworld_tileset.png", 128, 64),
    ("sprites/vfx_sheet.png", 128, 128),
    ("sprites/ui_icons.png", 160, 32),
];

pub const REQUIRED_MAPS: &[&str] = &[
    "maps/overworld.ldtk",
    "maps/dungeons/sunken_crypt.ldtk",
];

pub const REQUIRED_AUDIO: &[&str] = &[
    "audio/bgm_day.wav",
    "audio/bgm_night.wav",
    "audio/bgm_dungeon.wav",
    "audio/ambience_rain.wav",
    "audio/ambience_fog.wav",
    "audio/sfx_swing.wav",
    "audio/sfx_hit.wav",
    "audio/sfx_dodge.wav",
    "audio/sfx_parry.wav",
    "audio/sfx_spell.wav",
    "audio/sfx_heal.wav",
];

#[derive(Debug, Clone)]
pub struct AssetValidationReport {
    pub items: usize,
    pub enemies: usize,
    pub sprites: usize,
}

#[derive(Debug, Clone)]
pub struct HeadlessSmokeReport {
    pub ok: bool,
    pub ticks: u32,
    pub startup_ms: u64,
    pub rss_mb: f64,
    pub active_chunks: usize,
}

impl HeadlessSmokeReport {
    pub fn to_json(&self) -> String {
        let rss = if self.rss_mb.is_finite() {
            self.rss_mb
        } else {
            0.0
        };
        format!(
            "{{\"ok\":{},\"ticks\":{},\"startup_ms\":{},\"rss_mb\":{rss:.2},\"active_chunks\":{}}}",
            self.ok, self.ticks, self.startup_ms, self.active_chunks
        )
    }
}

#[derive(Debug, Clone)]
pub struct ExiledForgeHeadlessPlugin {
    pub assets_dir: PathBuf,
}

impl Default for ExiledForgeHeadlessPlugin {
    fn default() -> Self {
        Self {
            assets_dir: PathBuf::from("assets"),
        }
    }
}

impl Plugin for ExiledForgeHeadlessPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            CoreHeadlessPlugin,
            DataPlugin {
                assets_dir: self.assets_dir.clone(),
            },
            WorldPlugin,
            AudioPlugin,
            GameplayPlugin,
        ));
    }
}

#[derive(Debug, Clone)]
pub struct ExiledForgePlugin {
    pub assets_dir: PathBuf,
}

impl Default for ExiledForgePlugin {
    fn default() -> Self {
        Self {
            assets_dir: PathBuf::from("assets"),
        }
    }
}

impl Plugin for ExiledForgePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            CorePlugin,
            DataPlugin {
                assets_dir: self.assets_dir.clone(),
            },
            WorldPlugin,
            AudioPlugin,
            GameplayPlugin,
            UiPlugin,
            ShowcaseScenePlugin,
        ));
    }
}

#[derive(Resource, Debug, Clone)]
struct ShowcaseAssets(Vec<Handle<Image>>);

struct ShowcaseScenePlugin;

impl Plugin for ShowcaseScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_showcase_scene);
    }
}

fn setup_showcase_scene(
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
            ));
        }
    }

    // Forge anvil and lit torches along the stone backdrop.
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
        ));
    }

    // Hero and Ashwood Goblin sprites on the actor plane.
    commands.spawn((
        Sprite::from_atlas_image(
            player_img,
            TextureAtlas {
                layout: player_layout,
                index: 9,
            },
        ),
        Transform::from_translation(snap_translation(Vec2::new(-32.0, -8.0), Z_ACTORS)),
        PIXEL_PERFECT_LAYERS,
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
        Transform::from_translation(snap_translation(Vec2::new(36.0, -8.0), Z_ACTORS)),
        PIXEL_PERFECT_LAYERS,
    ));

    // Molten slash arc and heavy telegraph warning flare.
    commands.spawn((
        Sprite::from_atlas_image(
            vfx_img.clone(),
            TextureAtlas {
                layout: vfx_layout.clone(),
                index: 1,
            },
        ),
        Transform::from_translation(snap_translation(Vec2::new(-10.0, -6.0), Z_VFX)),
        PIXEL_PERFECT_LAYERS,
    ));
    commands.spawn((
        Sprite::from_atlas_image(
            vfx_img,
            TextureAtlas {
                layout: vfx_layout,
                index: 13,
            },
        ),
        Transform::from_translation(snap_translation(Vec2::new(36.0, 16.0), Z_VFX)),
        PIXEL_PERFECT_LAYERS,
    ));

    // Sample action icons rendered on the world-UI layer for visual smoke inspection.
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
        ));
    }
}

#[derive(Resource)]
struct RenderSmokeState {
    output_path: PathBuf,
    started_at: Instant,
    total_frames: u32,
    ready_frames: u32,
    attempts: u32,
    requested: bool,
}

struct RenderSmokePlugin {
    output_path: PathBuf,
}

impl Plugin for RenderSmokePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(RenderSmokeState {
            output_path: self.output_path.clone(),
            started_at: Instant::now(),
            total_frames: 0,
            ready_frames: 0,
            attempts: 0,
            requested: false,
        })
        .add_systems(Update, drive_render_smoke);
    }
}

fn drive_render_smoke(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    assets: Option<Res<ShowcaseAssets>>,
    canvas: Option<Res<crate::core::viewport::VirtualCanvasHandle>>,
    mut state: ResMut<RenderSmokeState>,
    mut exit_writer: MessageWriter<AppExit>,
) {
    state.total_frames = state.total_frames.saturating_add(1);

    if state.total_frames >= 300 || state.started_at.elapsed() >= Duration::from_secs(30) {
        error!(
            "Render smoke timed out after {} frames ({:.1}s)",
            state.total_frames,
            state.started_at.elapsed().as_secs_f32()
        );
        exit_writer.write(AppExit::error());
        return;
    }

    if state.requested {
        return;
    }

    let all_loaded = assets.as_ref().is_some_and(|list| {
        !list.0.is_empty()
            && list
                .0
                .iter()
                .all(|handle| asset_server.is_loaded_with_dependencies(handle.id()))
    });
    if !all_loaded {
        return;
    }

    state.ready_frames = state.ready_frames.saturating_add(1);
    let wait_target = if state.attempts == 0 { 30 } else { 15 };
    if state.ready_frames < wait_target {
        return;
    }

    let use_canvas_fallback = state.attempts >= 2;
    let target = if use_canvas_fallback
        && let Some(canvas_handle) = canvas
    {
        info!("Render smoke falling back to offscreen VirtualCanvasHandle capture");
        Screenshot::image(canvas_handle.0.clone())
    } else {
        Screenshot::primary_window()
    };

    let out = state.output_path.clone();
    let mut saver = save_to_disk(out.clone());
    let attempt_idx = state.attempts;
    commands.spawn(target).observe(
        move |captured: On<ScreenshotCaptured>,
              mut smoke: ResMut<RenderSmokeState>,
              mut exit_writer: MessageWriter<AppExit>| {
            let has_non_black = captured
                .image
                .data
                .as_ref()
                .is_some_and(|bytes| {
                    bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|px| px[0] > 0 || px[1] > 0 || px[2] > 0)
                });
            if !has_non_black && attempt_idx < 3 {
                warn!("Render smoke attempt {attempt_idx} captured all-black frame; retrying");
                smoke.requested = false;
                smoke.ready_frames = 0;
                return;
            }
            saver(captured);
            let ok = std::fs::metadata(&out).is_ok_and(|meta| meta.len() > 0);
            if ok && has_non_black {
                exit_writer.write(AppExit::Success);
            } else {
                error!(
                    "Screenshot failed verification (ok={ok}, has_non_black={has_non_black}): {}",
                    out.display()
                );
                exit_writer.write(AppExit::error());
            }
        },
    );
    state.attempts = state.attempts.saturating_add(1);
    state.requested = true;
}

pub fn read_png_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let mut file =
        File::open(path).map_err(|err| format!("failed to open {}: {err}", path.display()))?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header)
        .map_err(|err| format!("failed to read PNG header {}: {err}", path.display()))?;

    if header[0..8] != PNG_SIGNATURE {
        return Err(format!("invalid PNG signature in {}", path.display()));
    }
    if &header[12..16] != b"IHDR" {
        return Err(format!("missing IHDR chunk in {}", path.display()));
    }

    let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    Ok((width, height))
}

pub fn validate_assets(assets_dir: &Path) -> Result<AssetValidationReport, String> {
    let registry = load_registry_from_dir(assets_dir).map_err(|err| err.to_string())?;

    if registry.item(&ItemId::from("sunforged_blade")).is_none() {
        return Err("items.ron is missing required PRD item 'sunforged_blade'".to_owned());
    }
    if registry.enemy(&EnemyId::from("goblin")).is_none() {
        return Err("enemies.ron is missing required enemy 'goblin'".to_owned());
    }

    for item in registry.items() {
        if item.name.contains('\u{2014}')
            || item.lore.as_deref().is_some_and(|l| l.contains('\u{2014}'))
        {
            return Err(format!("item '{}' contains forbidden em dash", item.id));
        }
    }
    for enemy in registry.enemies() {
        if enemy.name.contains('\u{2014}') {
            return Err(format!("enemy '{}' contains forbidden em dash", enemy.id));
        }
    }

    for &(rel_path, expected_w, expected_h) in REQUIRED_SPRITES {
        let full_path = assets_dir.join(rel_path);
        let (w, h) = read_png_dimensions(&full_path)?;
        if (w, h) != (expected_w, expected_h) {
            return Err(format!(
                "sprite {} has dimensions {w}x{h}, expected {expected_w}x{expected_h}",
                full_path.display()
            ));
        }
    }

    for rel_map in REQUIRED_MAPS {
        let map_path = assets_dir.join(rel_map);
        let chunks = crate::world::ldtk::load_ldtk_chunks(&map_path)?;
        if chunks.is_empty() {
            return Err(format!("LDtk map {} contains 0 levels", map_path.display()));
        }
    }

    for rel_audio in REQUIRED_AUDIO {
        let audio_path = assets_dir.join(rel_audio);
        let mut file = File::open(&audio_path)
            .map_err(|err| format!("missing audio {}: {err}", audio_path.display()))?;
        let mut hdr = [0u8; 12];
        file.read_exact(&mut hdr)
            .map_err(|err| format!("invalid audio header {}: {err}", audio_path.display()))?;
        if &hdr[0..4] != b"RIFF" || &hdr[8..12] != b"WAVE" {
            return Err(format!("audio {} is not a valid WAV file", audio_path.display()));
        }
    }

    Ok(AssetValidationReport {
        items: registry.item_count(),
        enemies: registry.enemy_count(),
        sprites: REQUIRED_SPRITES.len(),
    })
}

pub fn read_rss_mb() -> f64 {
    #[cfg(target_os = "linux")]
    {
        let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
            return 0.0;
        };
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:")
                && let Some(kib_str) = rest.split_whitespace().next()
                && let Ok(kib) = kib_str.parse::<u64>()
            {
                return (kib as f64) / 1024.0;
            }
        }
        0.0
    }
    #[cfg(not(target_os = "linux"))]
    {
        0.0
    }
}

pub fn run_headless_smoke(ticks: u32, assets_dir: &Path) -> Result<HeadlessSmokeReport, String> {
    if ticks == 0 {
        return Err("--ticks must be greater than 0".to_owned());
    }

    let started = Instant::now();
    let _ = validate_assets(assets_dir)?;
    let save_dir = std::env::temp_dir().join("exiled-forge-smoke");
    let mut driver = crate::e2e_api::GameDriver::new(assets_dir, &save_dir)?;
    driver.start_new_game("vanguard")?;
    driver.step_ticks(ticks);

    let startup_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(HeadlessSmokeReport {
        ok: true,
        ticks,
        startup_ms,
        rss_mb: read_rss_mb(),
        active_chunks: driver.active_chunk_count(),
    })
}

fn build_graphical_app(render_smoke_out: Option<PathBuf>) -> App {
    let mut app = App::new();

    #[cfg(target_os = "android")]
    let window = Window {
        title: "Exiled Forge".into(),
        mode: bevy::window::WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
        ..default()
    };

    #[cfg(not(target_os = "android"))]
    let window = Window {
        title: "Exiled Forge".into(),
        resolution: WindowResolution::new(960, 540),
        resizable: render_smoke_out.is_none(),
        ..default()
    };

    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            }),
    )
    .add_plugins(ExiledForgePlugin::default());

    if let Some(output_path) = render_smoke_out {
        // Keep continuous frames running so wgpu polls async screenshot readback.
        app.insert_resource(WinitSettings::game())
            .add_plugins(RenderSmokePlugin { output_path });
    } else {
        #[cfg(target_os = "android")]
        app.insert_resource(WinitSettings::mobile());
        #[cfg(not(target_os = "android"))]
        app.insert_resource(WinitSettings::game());
    }

    app
}

pub fn run_desktop() -> AppExit {
    build_graphical_app(None).run()
}

pub fn run_render_smoke(output_path: PathBuf) -> AppExit {
    build_graphical_app(Some(output_path)).run()
}

#[bevy::prelude::bevy_main]
pub fn main() {
    let _ = build_graphical_app(None).run();
}
