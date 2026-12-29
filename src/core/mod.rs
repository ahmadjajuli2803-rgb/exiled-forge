pub mod input;
pub mod lifecycle;
pub mod touch;
pub mod viewport;

use bevy::prelude::*;
use bevy::window::AppLifecycle;
use leafwing_input_manager::prelude::InputManagerPlugin;

use crate::core::input::{PlayerAction, UnifiedPlayerInput, sync_unified_input};
use crate::core::lifecycle::{LifecycleState, app_is_active, handle_app_lifecycle};
use crate::core::touch::{
    SafeAreaInsets, TouchControlState, TouchLayout, ingest_touch_inputs,
    sync_touch_layout_to_window,
};
use crate::core::viewport::{
    fit_canvas_to_window, setup_pixel_perfect_viewport, sync_pixel_snapped_transforms,
};

pub const FIXED_SIM_HZ: f64 = 60.0;

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    Menu,
    Playing,
    Paused,
    Shop,
    GameOver,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSet {
    Input,
    Movement,
    Combat,
    World,
    PostSim,
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VisualSet {
    CameraFollow,
    PixelSnap,
    UiSync,
}

/// WCAG AA verified twilight-forge UI palette constants.
pub mod palette {
    use bevy::color::Color;

    pub const LETTERBOX_BG: Color = Color::srgb_u8(0x0B, 0x0E, 0x16);
    pub const TWILIGHT_SLATE: Color = Color::srgb_u8(0x14, 0x18, 0x24);
    pub const FORGED_IRON: Color = Color::srgb_u8(0x2A, 0x31, 0x42);
    pub const PRESSED_IRON: Color = Color::srgb_u8(0x3D, 0x47, 0x61);
    pub const IRON_RIM: Color = Color::srgb_u8(0x7B, 0x87, 0xA1);
    pub const PARCHMENT: Color = Color::srgb_u8(0xE8, 0xDF, 0xC8);
    pub const MUTED_PEWTER: Color = Color::srgb_u8(0xB4, 0xBC, 0xCB);
    pub const MOLTEN_EMBER: Color = Color::srgb_u8(0xF0, 0x8A, 0x38);
    pub const EMBER_PRESSED: Color = Color::srgb_u8(0xD9, 0x76, 0x29);

    pub const HP_FILL: Color = Color::srgb_u8(0xC9, 0x3B, 0x47);
    pub const STAMINA_FILL: Color = Color::srgb_u8(0x2D, 0x8A, 0x43);
    pub const MANA_FILL: Color = Color::srgb_u8(0x2C, 0x6E, 0xC2);

    pub const HP_TEXT: Color = Color::srgb_u8(0xF2, 0x78, 0x82);
    pub const STAMINA_TEXT: Color = Color::srgb_u8(0x6C, 0xD4, 0x7A);
    pub const MANA_TEXT: Color = Color::srgb_u8(0x6C, 0xB4, 0xFF);
    pub const DANGER_TEXT: Color = Color::srgb_u8(0xFF, 0x7A, 0x7A);
    pub const GOLD_TEXT: Color = Color::srgb_u8(0xF5, 0xC8, 0x5B);

    pub const RARITY_COMMON: Color = Color::srgb_u8(0xD8, 0xDE, 0xE9);
    pub const RARITY_UNCOMMON: Color = Color::srgb_u8(0x6E, 0xDB, 0x8F);
    pub const RARITY_RARE: Color = Color::srgb_u8(0x72, 0xBD, 0xFF);
    pub const RARITY_EPIC: Color = Color::srgb_u8(0xD3, 0x9B, 0xFF);

    pub const DISABLED_SLATE: Color = Color::srgb_u8(0x8E, 0x98, 0xAC);
    pub const DISABLED_IRON: Color = Color::srgb_u8(0x9A, 0xA5, 0xBA);
}

pub struct CoreHeadlessPlugin;

impl Plugin for CoreHeadlessPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bevy::input::InputPlugin>() {
            app.add_plugins(bevy::input::InputPlugin);
        }

        app.init_state::<AppState>()
            .insert_resource(Time::<Fixed>::from_hz(FIXED_SIM_HZ))
            .add_message::<AppLifecycle>()
            .add_plugins(InputManagerPlugin::<PlayerAction>::default())
            .init_resource::<LifecycleState>()
            .init_resource::<SafeAreaInsets>()
            .init_resource::<TouchLayout>()
            .init_resource::<TouchControlState>()
            .init_resource::<UnifiedPlayerInput>()
            .configure_sets(
                FixedUpdate,
                (
                    GameSet::Input,
                    GameSet::Movement,
                    GameSet::Combat,
                    GameSet::World,
                    GameSet::PostSim,
                )
                    .chain()
                    .run_if(in_state(AppState::Playing))
                    .run_if(app_is_active),
            )
            .configure_sets(
                Update,
                (
                    VisualSet::CameraFollow,
                    VisualSet::PixelSnap,
                    VisualSet::UiSync,
                )
                    .chain(),
            )
            .add_systems(PreUpdate, (handle_app_lifecycle, ingest_touch_inputs))
            .add_systems(FixedUpdate, sync_unified_input.in_set(GameSet::Input))
            .add_systems(
                Update,
                sync_pixel_snapped_transforms.in_set(VisualSet::PixelSnap),
            );
    }
}

pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(CoreHeadlessPlugin)
            .add_systems(Startup, setup_pixel_perfect_viewport)
            .add_systems(
                Update,
                (fit_canvas_to_window, sync_touch_layout_to_window).before(VisualSet::UiSync),
            );
    }
}
