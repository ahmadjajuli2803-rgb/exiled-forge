use bevy::picking::prelude::{Pickable, PointerPress};
use bevy::prelude::*;

use crate::core::touch::{
    JOYSTICK_MIN_DIAMETER_DP, SAFE_AREA_MARGIN_DP, TOUCH_BUTTON_MIN_DP, TouchButton,
    TouchControlState, TouchLayout,
};
use crate::core::{AppState, VisualSet, palette};
use crate::gameplay::narrative::QuestTracker;
use crate::gameplay::rpg::PlayerRpg;
use crate::play::{NearbyPrompt, UiCommand, UiCommandQueue, UiToast};
use crate::world::clock::WorldClock;
use crate::world::weather::WeatherState;

/// Shared mobile UI ergonomics constants referenced by Bevy layout nodes.
pub const UI_TOUCH_MIN_DP: f32 = TOUCH_BUTTON_MIN_DP;
pub const UI_JOYSTICK_DIAMETER_DP: f32 = JOYSTICK_MIN_DIAMETER_DP;
pub const UI_SAFE_AREA_DP: f32 = SAFE_AREA_MARGIN_DP;

#[derive(Component)]
struct HudText;

#[derive(Component)]
struct ToastText;

#[derive(Component)]
struct MenuOverlay;

#[derive(Component)]
struct PauseOverlay;

#[derive(Component)]
struct ShopOverlay;

#[derive(Component)]
struct ShopGoldText;

#[derive(Component)]
struct GameOverOverlay;

#[derive(Component)]
struct TouchHudRoot;

#[derive(Component)]
struct JoystickRing;

#[derive(Component)]
struct JoystickKnob;

#[derive(Component)]
struct TouchPadNode(TouchButton);

#[derive(Component)]
struct SkillBtnText;

#[derive(Component)]
struct PotionBtnText;

#[derive(Component)]
struct ActBtnNode;

#[derive(Component)]
struct ActBtnText;

fn spawn_action_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    sub: &str,
    primary: bool,
    cmd: UiCommand,
    min_width: f32,
) {
    let (bg, border, fg, sub_fg) = if primary {
        (
            palette::MOLTEN_EMBER,
            palette::PARCHMENT,
            palette::TWILIGHT_SLATE,
            palette::FORGED_IRON,
        )
    } else {
        (
            palette::FORGED_IRON,
            palette::IRON_RIM,
            palette::PARCHMENT,
            palette::MUTED_PEWTER,
        )
    };
    parent
        .spawn((
            Node {
                min_width: Val::Px(min_width),
                min_height: Val::Px(UI_TOUCH_MIN_DP),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .observe(
            move |mut press: On<PointerPress>, mut q: ResMut<UiCommandQueue>| {
                q.0.push(cmd);
                press.propagate(false);
            },
        )
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont::from_font_size(14.0),
                TextColor(fg),
                Pickable::IGNORE,
            ));
            if !sub.is_empty() {
                btn.spawn((
                    Text::new(sub),
                    TextFont::from_font_size(11.0),
                    TextColor(sub_fg),
                    Pickable::IGNORE,
                ));
            }
        });
}

fn setup_ui(mut commands: Commands) {
    // Top-left status bar and toast banner.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(UI_SAFE_AREA_DP),
                top: Val::Px(UI_SAFE_AREA_DP),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(palette::TWILIGHT_SLATE),
                BorderColor::all(palette::IRON_RIM),
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Text::new("Exiled Forge | Loading..."),
                    TextFont::from_font_size(13.0),
                    TextColor(palette::PARCHMENT),
                    HudText,
                    Pickable::IGNORE,
                ));
            });
            root.spawn((
                Text::new(""),
                TextFont::from_font_size(12.0),
                TextColor(palette::GOLD_TEXT),
                ToastText,
                Pickable::IGNORE,
            ));
        });

    // Main Menu with 4 tappable class cards kept above the hero/goblin showcase.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(16.0),
                right: Val::Percent(16.0),
                top: Val::Px(50.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(palette::TWILIGHT_SLATE),
            BorderColor::all(palette::MOLTEN_EMBER),
            MenuOverlay,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("Exiled Forge"),
                TextFont::from_font_size(22.0),
                TextColor(palette::MOLTEN_EMBER),
                Pickable::IGNORE,
            ));
            panel.spawn((
                Text::new("Select a class to enter Oakhaven (100% offline)"),
                TextFont::from_font_size(12.0),
                TextColor(palette::MUTED_PEWTER),
                Pickable::IGNORE,
            ));
            panel
                .spawn((Node {
                    width: Val::Percent(100.0),
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                },))
                .with_children(|grid| {
                    spawn_action_button(
                        grid,
                        "Vanguard",
                        "Shield & Sword",
                        true,
                        UiCommand::StartClass("vanguard"),
                        136.0,
                    );
                    spawn_action_button(
                        grid,
                        "Shadowblade",
                        "Daggers & Traps",
                        false,
                        UiCommand::StartClass("shadowblade"),
                        136.0,
                    );
                    spawn_action_button(
                        grid,
                        "Arcanist",
                        "Elemental Spells",
                        false,
                        UiCommand::StartClass("arcanist"),
                        136.0,
                    );
                    spawn_action_button(
                        grid,
                        "Templar",
                        "Mace & Healing",
                        false,
                        UiCommand::StartClass("templar"),
                        136.0,
                    );
                });
        });

    // Pause overlay.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(28.0),
                right: Val::Percent(28.0),
                top: Val::Percent(24.0),
                padding: UiRect::all(Val::Px(18.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                display: Display::None,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(palette::TWILIGHT_SLATE),
            BorderColor::all(palette::MOLTEN_EMBER),
            PauseOverlay,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("Paused"),
                TextFont::from_font_size(22.0),
                TextColor(palette::MOLTEN_EMBER),
                Pickable::IGNORE,
            ));
            panel.spawn((
                Text::new("Simulation halted. Resume when ready."),
                TextFont::from_font_size(12.0),
                TextColor(palette::MUTED_PEWTER),
                Pickable::IGNORE,
            ));
            spawn_action_button(panel, "Resume", "", true, UiCommand::Resume, 180.0);
            spawn_action_button(
                panel,
                "Main Menu",
                "",
                false,
                UiCommand::ReturnToMenu,
                180.0,
            );
        });

    // Merchant Tomas quick-buy stall overlay.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(18.0),
                right: Val::Percent(18.0),
                top: Val::Percent(18.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                display: Display::None,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(palette::TWILIGHT_SLATE),
            BorderColor::all(palette::GOLD_TEXT),
            ShopOverlay,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("Merchant Tomas"),
                TextFont::from_font_size(20.0),
                TextColor(palette::GOLD_TEXT),
                Pickable::IGNORE,
            ));
            panel.spawn((
                Text::new("Gold: 150G"),
                TextFont::from_font_size(13.0),
                TextColor(palette::PARCHMENT),
                ShopGoldText,
                Pickable::IGNORE,
            ));
            panel
                .spawn((Node {
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                },))
                .with_children(|row| {
                    spawn_action_button(
                        row,
                        "Health Potion",
                        "35G (+45 HP)",
                        false,
                        UiCommand::BuyShopItem("minor_health_potion"),
                        132.0,
                    );
                    spawn_action_button(
                        row,
                        "Leather Armor",
                        "60G (+DEF)",
                        false,
                        UiCommand::BuyShopItem("leather_armor"),
                        132.0,
                    );
                    spawn_action_button(
                        row,
                        "Sunforged Blade",
                        "450G (Rare)",
                        true,
                        UiCommand::BuyShopItem("sunforged_blade"),
                        138.0,
                    );
                });
            spawn_action_button(panel, "Close Shop", "", false, UiCommand::CloseShop, 160.0);
        });

    // Game Over overlay.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(25.0),
                right: Val::Percent(25.0),
                top: Val::Percent(26.0),
                padding: UiRect::all(Val::Px(18.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(10.0),
                display: Display::None,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(palette::TWILIGHT_SLATE),
            BorderColor::all(palette::DANGER_TEXT),
            GameOverOverlay,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("Fallen"),
                TextFont::from_font_size(24.0),
                TextColor(palette::DANGER_TEXT),
                Pickable::IGNORE,
            ));
            panel.spawn((
                Text::new("Your hearth went cold. Return to Oakhaven."),
                TextFont::from_font_size(12.0),
                TextColor(palette::MUTED_PEWTER),
                Pickable::IGNORE,
            ));
            spawn_action_button(
                panel,
                "Respawn at Oakhaven",
                "",
                true,
                UiCommand::Respawn,
                200.0,
            );
            spawn_action_button(
                panel,
                "Main Menu",
                "",
                false,
                UiCommand::ReturnToMenu,
                200.0,
            );
        });

    // On-screen Android touch HUD (visible only in Playing state).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::None,
                ..default()
            },
            Pickable::IGNORE,
            TouchHudRoot,
        ))
        .with_children(|hud| {
            // Left floating virtual joystick visual ring and knob.
            hud.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(UI_JOYSTICK_DIAMETER_DP),
                    height: Val::Px(UI_JOYSTICK_DIAMETER_DP),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(palette::TWILIGHT_SLATE.with_alpha(0.55)),
                BorderColor::all(palette::IRON_RIM.with_alpha(0.85)),
                Pickable::IGNORE,
                JoystickRing,
            ));
            hud.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(40.0),
                    height: Val::Px(40.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(palette::MOLTEN_EMBER.with_alpha(0.85)),
                BorderColor::all(palette::PARCHMENT),
                Pickable::IGNORE,
                JoystickKnob,
            ));

            // Right 5 combat touch pads synced to TouchLayout rects.
            let pads = [
                (TouchButton::Attack, "ATK", palette::MOLTEN_EMBER),
                (TouchButton::Dodge, "ROLL", palette::IRON_RIM),
                (TouchButton::Block, "BLK", palette::IRON_RIM),
                (TouchButton::Sprint, "RUN", palette::IRON_RIM),
                (TouchButton::Pause, "II", palette::IRON_RIM),
            ];
            for (kind, label, border) in pads {
                hud.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(UI_TOUCH_MIN_DP),
                        height: Val::Px(UI_TOUCH_MIN_DP),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(palette::FORGED_IRON.with_alpha(0.80)),
                    BorderColor::all(border),
                    Pickable::IGNORE,
                    TouchPadNode(kind),
                ))
                .with_children(|pad| {
                    pad.spawn((
                        Text::new(label),
                        TextFont::from_font_size(12.0),
                        TextColor(palette::PARCHMENT),
                        Pickable::IGNORE,
                    ));
                });
            }

            // Bottom-center 3 tappable quick buttons (SKILL, POT, ACT).
            hud.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(UI_SAFE_AREA_DP),
                    left: Val::Percent(30.0),
                    right: Val::Percent(30.0),
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        min_width: Val::Px(64.0),
                        min_height: Val::Px(UI_TOUCH_MIN_DP),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(palette::FORGED_IRON.with_alpha(0.88)),
                    BorderColor::all(palette::MANA_TEXT),
                ))
                .observe(
                    |mut press: On<PointerPress>, mut q: ResMut<UiCommandQueue>| {
                        q.0.push(UiCommand::UseSkill(0));
                        press.propagate(false);
                    },
                )
                .with_children(|b| {
                    b.spawn((
                        Text::new("SKILL"),
                        TextFont::from_font_size(12.0),
                        TextColor(palette::PARCHMENT),
                        SkillBtnText,
                        Pickable::IGNORE,
                    ));
                });

                bar.spawn((
                    Node {
                        min_width: Val::Px(64.0),
                        min_height: Val::Px(UI_TOUCH_MIN_DP),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(palette::FORGED_IRON.with_alpha(0.88)),
                    BorderColor::all(palette::HP_TEXT),
                ))
                .observe(
                    |mut press: On<PointerPress>, mut q: ResMut<UiCommandQueue>| {
                        q.0.push(UiCommand::UseHealPotion);
                        press.propagate(false);
                    },
                )
                .with_children(|b| {
                    b.spawn((
                        Text::new("POT"),
                        TextFont::from_font_size(12.0),
                        TextColor(palette::PARCHMENT),
                        PotionBtnText,
                        Pickable::IGNORE,
                    ));
                });

                bar.spawn((
                    Node {
                        min_width: Val::Px(68.0),
                        min_height: Val::Px(UI_TOUCH_MIN_DP),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(palette::FORGED_IRON.with_alpha(0.88)),
                    BorderColor::all(palette::IRON_RIM),
                    ActBtnNode,
                ))
                .observe(
                    |mut press: On<PointerPress>, mut q: ResMut<UiCommandQueue>| {
                        q.0.push(UiCommand::Interact);
                        press.propagate(false);
                    },
                )
                .with_children(|b| {
                    b.spawn((
                        Text::new("ACT"),
                        TextFont::from_font_size(12.0),
                        TextColor(palette::PARCHMENT),
                        ActBtnText,
                        Pickable::IGNORE,
                    ));
                });
            });
        });
}

fn set_display(node: &mut Node, visible: bool) {
    let want = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != want {
        node.display = want;
    }
}

fn sync_ui(
    state: Res<State<AppState>>,
    rpg: Res<PlayerRpg>,
    clock: Res<WorldClock>,
    weather: Res<WeatherState>,
    quests: Res<QuestTracker>,
    toast: Res<UiToast>,
    prompt: Res<NearbyPrompt>,
    layout: Res<TouchLayout>,
    touch: Res<TouchControlState>,
    mut texts: ParamSet<(
        Query<&mut Text, With<HudText>>,
        Query<&mut Text, With<ToastText>>,
        Query<&mut Text, With<ShopGoldText>>,
        Query<&mut Text, With<SkillBtnText>>,
        Query<&mut Text, With<PotionBtnText>>,
        Query<&mut Text, With<ActBtnText>>,
    )>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<MenuOverlay>>,
        Query<&mut Node, With<PauseOverlay>>,
        Query<&mut Node, With<ShopOverlay>>,
        Query<&mut Node, With<GameOverOverlay>>,
        Query<&mut Node, With<TouchHudRoot>>,
        Query<&mut Node, With<JoystickRing>>,
        Query<&mut Node, With<JoystickKnob>>,
        Query<(&TouchPadNode, &mut Node, &mut BackgroundColor)>,
    )>,
    mut act_q: Query<&mut BorderColor, With<ActBtnNode>>,
) {
    if let Ok(mut hud) = texts.p0().single_mut() {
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

    if let Ok(mut t) = texts.p1().single_mut() {
        if toast.timer > 0.0 && !toast.message.is_empty() {
            **t = toast.message.clone();
        } else if let Some(q) = quests.quests.get("sq_millers_cellar")
            && q.status == "Active"
        {
            let count = q.kill_counts.get("crypt_rat").copied().unwrap_or(0);
            **t = format!("Quest: Crypt Rats {count}/6");
        } else {
            **t = String::new();
        }
    }

    if let Ok(mut sg) = texts.p2().single_mut() {
        **sg = format!("Gold: {}G", rpg.gold);
    }

    if let Ok(mut sk) = texts.p3().single_mut() {
        let cd = rpg.hotbar_skills[0].cooldown_remaining;
        **sk = if cd > 0.05 {
            format!("{cd:.1}s")
        } else {
            "SKILL".to_owned()
        };
    }

    if let Ok(mut pot) = texts.p4().single_mut() {
        let qty = rpg.item_qty("minor_health_potion");
        **pot = format!("POT {qty}");
    }

    if let Ok(mut act) = texts.p5().single_mut() {
        **act = prompt.0.unwrap_or("ACT").to_owned();
    }
    if let Ok(mut border) = act_q.single_mut() {
        *border = BorderColor::all(if prompt.0.is_some() {
            palette::MOLTEN_EMBER
        } else {
            palette::IRON_RIM
        });
    }

    let cur = *state.get();
    if let Ok(mut n) = nodes.p0().single_mut() {
        set_display(&mut n, cur == AppState::Menu);
    }
    if let Ok(mut n) = nodes.p1().single_mut() {
        set_display(&mut n, cur == AppState::Paused);
    }
    if let Ok(mut n) = nodes.p2().single_mut() {
        set_display(&mut n, cur == AppState::Shop);
    }
    if let Ok(mut n) = nodes.p3().single_mut() {
        set_display(&mut n, cur == AppState::GameOver);
    }
    if let Ok(mut n) = nodes.p4().single_mut() {
        set_display(&mut n, cur == AppState::Playing);
    }

    if cur != AppState::Playing {
        return;
    }

    // Sync floating virtual joystick ring and knob to touch state.
    let joy_r = layout.joystick_radius.max(UI_JOYSTICK_DIAMETER_DP * 0.5);
    let ring_center = if touch.joystick_finger.is_some() {
        touch.joystick_origin
    } else {
        layout.joystick_center
    };
    if let Ok(mut ring) = nodes.p5().single_mut() {
        ring.width = Val::Px(joy_r * 2.0);
        ring.height = Val::Px(joy_r * 2.0);
        ring.left = Val::Px(ring_center.x - joy_r);
        ring.top = Val::Px(ring_center.y - joy_r);
    }
    let knob_offset = Vec2::new(
        touch.joystick_vector.x * joy_r * 0.65,
        -touch.joystick_vector.y * joy_r * 0.65,
    );
    let knob_center = ring_center + knob_offset;
    if let Ok(mut knob) = nodes.p6().single_mut() {
        knob.left = Val::Px(knob_center.x - 20.0);
        knob.top = Val::Px(knob_center.y - 20.0);
    }

    // Sync 5 right-side combat pads to TouchLayout rects.
    for (pad, mut node, mut bg) in &mut nodes.p7() {
        let rect = layout.button_rect(pad.0);
        node.left = Val::Px(rect.x);
        node.top = Val::Px(rect.y);
        node.width = Val::Px(rect.width);
        node.height = Val::Px(rect.height);
        let held = touch.is_button_held(pad.0);
        *bg = BackgroundColor(if held {
            if pad.0 == TouchButton::Attack {
                palette::EMBER_PRESSED
            } else {
                palette::PRESSED_IRON
            }
        } else {
            palette::FORGED_IRON.with_alpha(0.82)
        });
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_ui)
            .add_systems(Update, sync_ui.in_set(VisualSet::UiSync));
    }
}
