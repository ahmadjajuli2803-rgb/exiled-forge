use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::window::{PrimaryWindow, WindowResized};

use crate::core::palette;

pub const VIRTUAL_WIDTH: u32 = 480;
pub const VIRTUAL_HEIGHT: u32 = 270;

pub const PIXEL_PERFECT_LAYERS: RenderLayers = RenderLayers::layer(0);
pub const HIGH_RES_LAYERS: RenderLayers = RenderLayers::layer(1);

// Explicit distinct Z planes keep Bevy 0.20 Mesh2d sprite draw ordering deterministic.
pub const Z_GROUND: f32 = 0.0;
pub const Z_DECOR: f32 = 1.0;
pub const Z_TRAPS: f32 = 2.0;
pub const Z_DROPS: f32 = 3.0;
pub const Z_SHADOWS: f32 = 4.0;
pub const Z_ACTORS: f32 = 5.0;
pub const Z_PROJECTILES: f32 = 6.0;
pub const Z_VFX: f32 = 7.0;
pub const Z_LIGHTING: f32 = 8.0;
pub const Z_WORLD_UI: f32 = 9.0;

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct InGameCamera;

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct OuterCamera;

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct PixelCanvas;

#[derive(Component, Debug, Clone, Copy, Default, PartialEq)]
pub struct LogicalPosition(pub Vec2);

#[derive(Resource, Clone, Debug)]
pub struct VirtualCanvasHandle(pub Handle<Image>);

pub fn snap_to_pixel(pos: Vec2) -> Vec2 {
    pos.round()
}

pub fn snap_translation(pos: Vec2, z: f32) -> Vec3 {
    Vec3::new(pos.x.round(), pos.y.round(), z)
}

/// Computes `OrthographicProjection::scale` for the outer camera so the 480x270
/// canvas maps to an exact integer physical-pixel multiple on high-DPI displays.
pub fn compute_outer_projection_scale(
    physical_width: u32,
    physical_height: u32,
    scale_factor: f32,
) -> f32 {
    if physical_width == 0
        || physical_height == 0
        || !scale_factor.is_finite()
        || scale_factor <= 0.0
    {
        return 1.0;
    }

    let fit_w = physical_width as f32 / VIRTUAL_WIDTH as f32;
    let fit_h = physical_height as f32 / VIRTUAL_HEIGHT as f32;
    let min_fit = fit_w.min(fit_h);

    let phys_scale = if min_fit >= 1.0 {
        min_fit.floor()
    } else {
        // Avoid infinity when minimized or shrunk below 480x270.
        min_fit.max(0.1)
    };

    scale_factor / phys_scale
}

pub fn setup_pixel_perfect_viewport(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
) {
    let mut canvas = Image::new_target_texture(
        VIRTUAL_WIDTH,
        VIRTUAL_HEIGHT,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    canvas.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let canvas_handle = images.add(canvas);

    commands.insert_resource(VirtualCanvasHandle(canvas_handle.clone()));

    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(palette::TWILIGHT_SLATE),
            ..default()
        },
        bevy::render::view::Tonemapping::None,
        RenderTarget::Image(canvas_handle.clone().into()),
        Msaa::Off,
        InGameCamera,
        PIXEL_PERFECT_LAYERS,
    ));

    commands.spawn((
        Sprite::from_image(canvas_handle),
        Transform::default(),
        PixelCanvas,
        HIGH_RES_LAYERS,
    ));

    commands.spawn((
        Camera2d,
        Camera {
            order: 0,
            clear_color: ClearColorConfig::Custom(palette::LETTERBOX_BG),
            ..default()
        },
        bevy::render::view::Tonemapping::None,
        Msaa::Off,
        OuterCamera,
        IsDefaultUiCamera,
        HIGH_RES_LAYERS,
    ));
}

pub fn fit_canvas_to_window(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut resized: MessageReader<WindowResized>,
    outer_camera: Option<Single<&mut Projection, With<OuterCamera>>>,
    mut last_metrics: Local<Option<(u32, u32, u32)>>,
) {
    for _ in resized.read() {}

    let (Some(window), Some(mut projection)) = (window, outer_camera) else {
        return;
    };

    let phys_w = window.physical_width();
    let phys_h = window.physical_height();
    let scale_factor = window.scale_factor();
    let key = (phys_w, phys_h, scale_factor.to_bits());

    if *last_metrics == Some(key) {
        return;
    }

    if let Projection::Orthographic(ortho) = &mut **projection {
        ortho.scale = compute_outer_projection_scale(phys_w, phys_h, scale_factor);
        *last_metrics = Some(key);
    }
}

pub fn sync_pixel_snapped_transforms(
    mut query: Query<(&LogicalPosition, &mut Transform), Changed<LogicalPosition>>,
) {
    for (logical, mut transform) in &mut query {
        let snapped = snap_to_pixel(logical.0);
        transform.translation.x = snapped.x;
        transform.translation.y = snapped.y;
    }
}
