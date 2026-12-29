use bevy::prelude::*;

use crate::core::touch::{
    JOYSTICK_MIN_DIAMETER_DP, SAFE_AREA_MARGIN_DP, TOUCH_BUTTON_MIN_DP, TouchLayout,
};
use crate::core::{AppState, VisualSet, palette};
use crate::gameplay::rpg::PlayerRpg;
use crate::world::clock::WorldClock;
use crate::world::weather::WeatherState;

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct OverlayRoot;

#[derive(Component)]
struct OverlayTitle;

#[derive(Component)]
struct OverlayBody;

/// Shared mobile UI ergonomics constants referenced by Bevy layout nodes.
pub const UI_TOUCH_MIN_DP: f32 = TOUCH_BUTTON_MIN_DP;
pub const UI_JOYSTICK_DIAMETER_DP: f32 = JOYSTICK_MIN_DIAMETER_DP;
pub const UI_SAFE_AREA_DP: f32 = SAFE_AREA_MARGIN_DP;

fn setup_ui(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(UI_SAFE_AREA_DP),
                top: Val::Px(UI_SAFE_AREA_DP),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(palette::TWILIGHT_SLATE),
            BorderColor::all(palette::IRON_RIM),
            HudRoot,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Exiled Forge | Loading..."),
                TextFont::from_font_size(14.0),
                TextColor(palette::PARCHMENT),
                HudText,
            ));
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(25.0),
                right: Val::Percent(25.0),
                top: Val::Percent(10.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(palette::TWILIGHT_SLATE),
            BorderColor::all(palette::MOLTEN_EMBER),
            OverlayRoot,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Exiled Forge"),
                TextFont::from_font_size(24.0),
                TextColor(palette::MOLTEN_EMBER),
                OverlayTitle,
            ));
            parent.spawn((
                Text::new("Offline Pixel Action RPG"),
                TextFont::from_font_size(14.0),
                TextColor(palette::MUTED_PEWTER),
                OverlayBody,
            ));
        });
}

fn sync_ui(
    state: Res<State<AppState>>,
    rpg: Res<PlayerRpg>,
    clock: Res<WorldClock>,
    weather: Res<WeatherState>,
    layout: Res<TouchLayout>,
    mut hud_q: Query<&mut Text, (With<HudText>, Without<OverlayTitle>, Without<OverlayBody>)>,
    mut overlay_vis_q: Query<&mut Visibility, With<OverlayRoot>>,
    mut title_q: Query<&mut Text, (With<OverlayTitle>, Without<HudText>, Without<OverlayBody>)>,
    mut body_q: Query<&mut Text, (With<OverlayBody>, Without<HudText>, Without<OverlayTitle>)>,
) {
    let _ = layout.screen_dp;
    if let Ok(mut hud) = hud_q.single_mut() {
        **hud = format!(
            "LV {} | HP {}/{} | SP {:.0}/{:.0} | MP {:.0}/{:.0} | G {} | Day {} {:02}:{:02} {}",
            rpg.level,
            rpg.hp,
            rpg.max_hp,
            rpg.stamina,
            rpg.max_stamina,
            rpg.mana,
            rpg.max_mana,
            rpg.gold,
            clock.day,
            clock.hour(),
            clock.minute(),
            weather.current.as_str(),
        );
    }

    let (show, title, body) = match state.get() {
        AppState::Menu => (
            true,
            "Exiled Forge",
            "Press Start or select a class to enter Oakhaven. Fully offline.",
        ),
        AppState::Playing => (false, "", ""),
        AppState::Paused => (
            true,
            "Paused",
            "Simulation halted. Press Pause or Escape to resume.",
        ),
        AppState::Shop => (
            true,
            "Merchant Stall",
            "Open 08:00 to 18:00. Empty stock restocks every 3 days. Errors display here.",
        ),
        AppState::GameOver => (
            true,
            "Fallen",
            "Your hearth went cold. Load the last save or respawn at Oakhaven Inn.",
        ),
    };

    if let Ok(mut vis) = overlay_vis_q.single_mut() {
        *vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if show {
        if let Ok(mut t) = title_q.single_mut() {
            **t = title.to_owned();
        }
        if let Ok(mut b) = body_q.single_mut() {
            **b = body.to_owned();
        }
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_ui)
            .add_systems(Update, sync_ui.in_set(VisualSet::UiSync));
    }
}
