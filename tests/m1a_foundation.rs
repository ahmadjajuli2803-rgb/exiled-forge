use std::collections::HashSet;
use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::AppLifecycle;
use leafwing_input_manager::prelude::ActionState;

use exiled_forge::core::input::{
    InputRebindError, PlayerAction, UnifiedPlayerInput, default_player_input_map,
    normalize_move_axis, rebind_button_action, rebind_move_dpad,
};
use exiled_forge::core::lifecycle::LifecycleState;
use exiled_forge::core::touch::{
    MIN_TOUCH_GAP_DP, MIN_TOUCH_TARGET_DP, SafeAreaInsets, TouchButton, TouchControlState,
    TouchLayout, layout_touch_controls,
};
use exiled_forge::core::viewport::{
    LogicalPosition, Z_ACTORS, Z_DECOR, Z_DROPS, Z_GROUND, Z_LIGHTING, Z_PROJECTILES, Z_SHADOWS,
    Z_TRAPS, Z_VFX, Z_WORLD_UI, compute_outer_projection_scale, snap_to_pixel, snap_translation,
};
use exiled_forge::core::{AppState, CoreHeadlessPlugin, FIXED_SIM_HZ};
use exiled_forge::data::ids::{EnemyId, ItemId, RegionId};
use exiled_forge::data::items::{ItemKind, ItemRarity, WeaponBonus};
use exiled_forge::data::{ContentRegistry, DataError, load_registry_from_dir};
use exiled_forge::{run_headless_smoke, validate_assets};

fn headless_test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / FIXED_SIM_HZ,
        )))
        .add_plugins(CoreHeadlessPlugin);
    // Advance first zero-dt frame so subsequent updates execute fixed steps cleanly.
    app.update();
    app
}

#[test]
fn viewport_scale_handles_desktop_high_dpi_and_edge_sizes() {
    assert!((compute_outer_projection_scale(1920, 1080, 1.0) - 0.25).abs() < 1e-6);
    assert!((compute_outer_projection_scale(1280, 720, 1.0) - 0.5).abs() < 1e-6);
    assert!((compute_outer_projection_scale(960, 540, 1.0) - 0.5).abs() < 1e-6);
    assert!((compute_outer_projection_scale(2400, 1080, 3.0) - 0.75).abs() < 1e-6);
    assert!((compute_outer_projection_scale(2340, 1080, 2.75) - 0.6875).abs() < 1e-6);

    let sub_480 = compute_outer_projection_scale(320, 180, 1.0);
    assert!(sub_480.is_finite() && sub_480 > 1.0);

    assert_eq!(compute_outer_projection_scale(0, 0, 1.0), 1.0);
    assert_eq!(compute_outer_projection_scale(1920, 0, 2.0), 1.0);
    assert_eq!(compute_outer_projection_scale(1920, 1080, f32::NAN), 1.0);
}

#[test]
fn pixel_snapping_and_distinct_z_layers() {
    assert_eq!(snap_to_pixel(Vec2::new(12.4, -3.6)), Vec2::new(12.0, -4.0));
    assert_eq!(
        snap_translation(Vec2::new(1.5, -2.5), Z_ACTORS),
        Vec3::new(2.0, -3.0, Z_ACTORS)
    );

    let layers = [
        Z_GROUND,
        Z_DECOR,
        Z_TRAPS,
        Z_DROPS,
        Z_SHADOWS,
        Z_ACTORS,
        Z_PROJECTILES,
        Z_VFX,
        Z_LIGHTING,
        Z_WORLD_UI,
    ];
    for pair in layers.windows(2) {
        assert!(pair[0] < pair[1], "z layers must be strictly increasing");
    }

    let mut app = headless_test_app();
    let entity = app
        .world_mut()
        .spawn((LogicalPosition(Vec2::new(10.6, -7.4)), Transform::default()))
        .id();
    app.update();
    let transform = app
        .world()
        .get::<Transform>(entity)
        .expect("spawned entity should have Transform");
    assert_eq!(transform.translation.x, 11.0);
    assert_eq!(transform.translation.y, -7.0);
}

#[test]
fn lifecycle_suspend_pauses_playing_and_clears_active_touches() {
    let mut app = headless_test_app();
    assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Menu);

    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set_if_different(AppState::Playing);
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );

    let layout = app.world().resource::<TouchLayout>().clone();
    let attack_center = layout.button_rect(TouchButton::Attack).center();
    {
        let mut touch = app.world_mut().resource_mut::<TouchControlState>();
        touch.handle_touch_event(1, TouchPhase::Started, Vec2::new(90.0, 360.0), &layout);
        touch.handle_touch_event(1, TouchPhase::Moved, Vec2::new(150.0, 360.0), &layout);
        touch.handle_touch_event(2, TouchPhase::Started, attack_center, &layout);
        assert!(touch.joystick_vector.x > 0.5);
        assert!(touch.is_button_held(TouchButton::Attack));
    }

    app.world_mut()
        .write_message(AppLifecycle::Suspended);
    app.update();
    app.update();

    let lifecycle = *app.world().resource::<LifecycleState>();
    assert!(lifecycle.suspended);
    assert!(lifecycle.paused_by_suspend);
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Paused
    );
    let touch = app.world().resource::<TouchControlState>();
    assert_eq!(touch.active_finger_count(), 0);
    assert_eq!(touch.joystick_vector, Vec2::ZERO);

    app.world_mut().write_message(AppLifecycle::Running);
    app.update();
    assert!(!app.world().resource::<LifecycleState>().suspended);
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Paused
    );
}

#[test]
fn leafwing_input_diagonal_normalization_and_rebinding() {
    let diag = normalize_move_axis(Vec2::new(1.0, 1.0));
    assert!((diag.length() - 1.0).abs() < 1e-5);
    assert_eq!(normalize_move_axis(Vec2::new(0.05, 0.05)), Vec2::ZERO);
    assert_eq!(normalize_move_axis(Vec2::new(f32::NAN, 1.0)), Vec2::ZERO);

    let mut app = headless_test_app();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set_if_different(AppState::Playing);
    let player = app.world_mut().spawn(default_player_input_map()).id();
    app.update();

    // Press W + D simultaneously and verify diagonal input is clamped to unit circle.
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::KeyD);
        keys.press(KeyCode::KeyJ);
    }
    app.update();

    let unified = *app.world().resource::<UnifiedPlayerInput>();
    assert!((unified.move_axis.length() - 1.0).abs() < 1e-4);
    assert!(unified.move_axis.x > 0.7 && unified.move_axis.y > 0.7);
    assert!(unified.attack_just_pressed);

    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyW);
        keys.release(KeyCode::KeyD);
        keys.release(KeyCode::KeyJ);
    }
    app.update();

    // Rebind Attack from KeyJ to KeyF and verify old binding stops firing.
    {
        let mut map = app
            .world_mut()
            .get_mut::<leafwing_input_manager::prelude::InputMap<PlayerAction>>(player)
            .expect("player should have InputMap");
        assert_eq!(
            rebind_button_action(&mut map, PlayerAction::Move, KeyCode::KeyF),
            Err(InputRebindError::NonButtonAction)
        );
        rebind_button_action(&mut map, PlayerAction::Attack, KeyCode::KeyF)
            .expect("Attack rebind should succeed");
        rebind_move_dpad(&mut map, KeyCode::KeyI, KeyCode::KeyK, KeyCode::KeyJ, KeyCode::KeyL);
    }

    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyJ);
    }
    app.update();
    let state = app
        .world()
        .get::<ActionState<PlayerAction>>(player)
        .expect("player should have ActionState");
    assert!(!state.pressed(&PlayerAction::Attack));

    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyJ);
        keys.press(KeyCode::KeyF);
    }
    app.update();
    let unified_after = *app.world().resource::<UnifiedPlayerInput>();
    assert!(unified_after.attack_just_pressed);
}

#[test]
fn touch_layout_meets_48dp_targets_8dp_gaps_and_safe_areas_across_screens() {
    let cases = [
        (Vec2::new(854.0, 480.0), SafeAreaInsets::default()),
        (
            Vec2::new(915.0, 412.0),
            SafeAreaInsets {
                left: 44.0,
                right: 24.0,
                top: 8.0,
                bottom: 21.0,
            },
        ),
        (
            Vec2::new(1024.0, 768.0),
            SafeAreaInsets {
                left: 20.0,
                right: 20.0,
                top: 16.0,
                bottom: 20.0,
            },
        ),
        (
            Vec2::new(640.0, 360.0),
            SafeAreaInsets {
                left: 32.0,
                right: 20.0,
                top: 8.0,
                bottom: 16.0,
            },
        ),
        (
            Vec2::new(568.0, 320.0),
            SafeAreaInsets {
                left: 44.0,
                right: 24.0,
                top: 8.0,
                bottom: 21.0,
            },
        ),
    ];

    for (screen, insets) in cases {
        let layout = layout_touch_controls(screen, insets);
        assert!(layout.joystick_radius >= MIN_TOUCH_TARGET_DP);

        let joy_rect = layout.joystick_bounds();
        assert!(joy_rect.x >= insets.left);
        assert!(joy_rect.y >= insets.top);
        assert!(joy_rect.bottom() <= screen.y - insets.bottom);

        for (btn, rect) in layout.buttons {
            assert!(
                rect.width >= MIN_TOUCH_TARGET_DP && rect.height >= MIN_TOUCH_TARGET_DP,
                "button {btn:?} too small on {screen:?}: {rect:?}"
            );
            assert!(
                rect.x >= insets.left
                    && rect.right() <= screen.x - insets.right
                    && rect.y >= insets.top
                    && rect.bottom() <= screen.y - insets.bottom,
                "button {btn:?} outside safe area on {screen:?}: {rect:?}"
            );
            assert!(
                rect.x >= layout.joystick_zone_max_x + MIN_TOUCH_GAP_DP - 1e-3,
                "button {btn:?} intrudes on joystick zone on {screen:?}"
            );
            assert!(
                joy_rect.min_gap_to(rect) >= MIN_TOUCH_GAP_DP,
                "joystick overlaps or too close to {btn:?} on {screen:?}"
            );
        }

        for i in 0..layout.buttons.len() {
            for j in (i + 1)..layout.buttons.len() {
                let (b1, r1) = layout.buttons[i];
                let (b2, r2) = layout.buttons[j];
                let gap = r1.min_gap_to(r2);
                assert!(
                    gap >= MIN_TOUCH_GAP_DP,
                    "gap between {b1:?} and {b2:?} is {gap} < {MIN_TOUCH_GAP_DP} on {screen:?}"
                );
            }
        }
    }
}

#[test]
fn multi_touch_independent_finger_isolation_and_y_inversion() {
    let mut app = headless_test_app();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set_if_different(AppState::Playing);
    app.update();

    let layout = app.world().resource::<TouchLayout>().clone();
    let attack_pos = layout.button_rect(TouchButton::Attack).center();
    let block_pos = layout.button_rect(TouchButton::Block).center();
    let joy_start = Vec2::new(100.0, 340.0);
    // Dragging upward on screen (-Y) must produce positive Bevy 2D world +Y.
    let joy_up = Vec2::new(100.0, 260.0);

    let dummy_window = Entity::PLACEHOLDER;
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: joy_start,
        window: dummy_window,
        force: None,
        id: 1,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Moved,
        position: joy_up,
        window: dummy_window,
        force: None,
        id: 1,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: attack_pos,
        window: dummy_window,
        force: None,
        id: 2,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Started,
        position: block_pos,
        window: dummy_window,
        force: None,
        id: 3,
    });
    app.update();

    let unified = *app.world().resource::<UnifiedPlayerInput>();
    assert!(unified.move_axis.y > 0.9 && unified.move_axis.length() <= 1.0 + 1e-5);
    assert!(unified.attack_just_pressed);
    assert!(unified.block_held);
    assert!(unified.block_just_pressed);

    // End Attack (finger 2) and Cancel Block (finger 3); joystick finger 1 stays undisturbed.
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Ended,
        position: attack_pos,
        window: dummy_window,
        force: None,
        id: 2,
    });
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Canceled,
        position: block_pos,
        window: dummy_window,
        force: None,
        id: 3,
    });
    app.update();

    let unified_mid = *app.world().resource::<UnifiedPlayerInput>();
    assert!(unified_mid.move_axis.y > 0.9);
    assert!(!unified_mid.attack_just_pressed);
    assert!(!unified_mid.block_held);

    // Canceling finger 1 zeroes joystick cleanly.
    app.world_mut().write_message(TouchInput {
        phase: TouchPhase::Canceled,
        position: joy_up,
        window: dummy_window,
        force: None,
        id: 1,
    });
    app.update();

    let unified_end = *app.world().resource::<UnifiedPlayerInput>();
    assert_eq!(unified_end.move_axis, Vec2::ZERO);
}

#[test]
fn ron_assets_parse_with_exact_prd_sunforged_blade_and_goblin() {
    let assets_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let report = validate_assets(&assets_dir).expect("M1a assets must validate cleanly");
    assert!(report.items >= 7);
    assert!(report.enemies >= 1);
    assert_eq!(report.sprites, 5);

    let registry = load_registry_from_dir(&assets_dir).expect("RON registry must load");

    let blade = registry
        .item(&ItemId::from("sunforged_blade"))
        .expect("sunforged_blade must exist");
    assert_eq!(blade.name, "Sunforged Blade");
    assert_eq!(blade.rarity, ItemRarity::Rare);
    assert_eq!(blade.rarity.badge_code(), "[R]");
    assert_eq!(blade.buy_price, 450);
    assert_eq!(blade.sell_price, 210);
    assert_eq!(
        blade.kind,
        ItemKind::Weapon {
            damage: 24,
            stamina_cost: 12,
            range: 30.0,
            bonus: WeaponBonus::FireDamage(6),
        }
    );

    let rarities: HashSet<ItemRarity> = registry.items().map(|item| item.rarity).collect();
    assert!(rarities.contains(&ItemRarity::Common));
    assert!(rarities.contains(&ItemRarity::Uncommon));
    assert!(rarities.contains(&ItemRarity::Rare));
    assert!(rarities.contains(&ItemRarity::Epic));

    let goblin = registry
        .enemy(&EnemyId::from("goblin"))
        .expect("goblin must exist");
    assert!((0.40..=0.70).contains(&goblin.heavy_telegraph_secs));
    assert!(!goblin.loot_table.is_empty());

    let region = RegionId::new("Oakhaven");
    assert_eq!(region.as_str(), "Oakhaven");
}

#[test]
fn ron_validation_rejects_malformed_and_broken_reference_inputs() {
    const VALID_ITEMS: &str = r#"[
        (
            id: "iron_shortsword",
            name: "Iron Shortsword",
            rarity: Common,
            kind: Weapon(damage: 12, stamina_cost: 9, range: 26.0),
            buy_price: 80,
            sell_price: 40,
        ),
    ]"#;
    const VALID_ENEMIES: &str = r#"[
        (
            id: "goblin",
            name: "Goblin",
            max_hp: 40,
            move_speed: 55.0,
            attack_damage: 10,
            attack_range: 20.0,
            aggro_radius: 120.0,
            heavy_telegraph_secs: 0.50,
            attack_cooldown_secs: 1.0,
            knockback_resistance: 0.1,
            xp_reward: 30,
            gold_drop: (min: 5, max: 10),
            loot_table: [(item_id: "iron_shortsword", chance_pct: 50)],
        ),
    ]"#;

    assert!(
        ContentRegistry::from_ron_readers(Cursor::new(VALID_ITEMS), Cursor::new(VALID_ENEMIES))
            .is_ok()
    );

    // Unknown field typo must fail under deny_unknown_fields.
    let unknown_field = r#"[(id: "a", name: "A", rarity: Common, kind: Material(max_stack: 5), buy_price: 10, sell_price: 5, bogus: 1)]"#;
    assert!(matches!(
        ContentRegistry::from_ron_readers(Cursor::new(unknown_field), Cursor::new("[]")),
        Err(DataError::Parse { .. })
    ));

    // Empty ID.
    let empty_id = r#"[(id: "  ", name: "A", rarity: Common, kind: Material(max_stack: 5), buy_price: 10, sell_price: 5)]"#;
    assert!(matches!(
        ContentRegistry::from_ron_readers(Cursor::new(empty_id), Cursor::new("[]")),
        Err(DataError::EmptyId { .. })
    ));

    // Duplicate ID.
    let dup_id = r#"[
        (id: "x", name: "X1", rarity: Common, kind: Material(max_stack: 5), buy_price: 10, sell_price: 5),
        (id: "x", name: "X2", rarity: Common, kind: Material(max_stack: 5), buy_price: 10, sell_price: 5),
    ]"#;
    assert!(matches!(
        ContentRegistry::from_ron_readers(Cursor::new(dup_id), Cursor::new("[]")),
        Err(DataError::DuplicateId { .. })
    ));

    // sell_price > buy_price.
    let bad_price = r#"[(id: "p", name: "P", rarity: Common, kind: Material(max_stack: 5), buy_price: 10, sell_price: 25)]"#;
    assert!(matches!(
        ContentRegistry::from_ron_readers(Cursor::new(bad_price), Cursor::new("[]")),
        Err(DataError::InvalidField { .. })
    ));

    // Heavy telegraph outside 0.40..=0.70.
    for bad_telegraph in ["0.25", "0.85"] {
        let enemy = format!(
            r#"[(id: "g", name: "G", max_hp: 40, move_speed: 55.0, attack_damage: 10, attack_range: 20.0, aggro_radius: 120.0, heavy_telegraph_secs: {bad_telegraph}, attack_cooldown_secs: 1.0, knockback_resistance: 0.1, xp_reward: 30, gold_drop: (min: 5, max: 10), loot_table: [])]"#
        );
        assert!(matches!(
            ContentRegistry::from_ron_readers(Cursor::new(VALID_ITEMS), Cursor::new(enemy)),
            Err(DataError::InvalidField { .. })
        ));
    }

    // Broken loot_table item reference.
    let broken_ref = r#"[(id: "g", name: "G", max_hp: 40, move_speed: 55.0, attack_damage: 10, attack_range: 20.0, aggro_radius: 120.0, heavy_telegraph_secs: 0.55, attack_cooldown_secs: 1.0, knockback_resistance: 0.1, xp_reward: 30, gold_drop: (min: 5, max: 10), loot_table: [(item_id: "nonexistent", chance_pct: 50)])]"#;
    assert!(matches!(
        ContentRegistry::from_ron_readers(Cursor::new(VALID_ITEMS), Cursor::new(broken_ref)),
        Err(DataError::BrokenReference { .. })
    ));
}

#[test]
fn headless_smoke_executes_fixed_ticks_under_memory_budget() {
    let assets_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let report = run_headless_smoke(60, &assets_dir).expect("headless smoke must succeed");
    assert!(report.ok);
    assert_eq!(report.ticks, 60);
    assert!(report.rss_mb < 500.0);
    assert!(report.to_json().contains("\"ok\":true"));
}
