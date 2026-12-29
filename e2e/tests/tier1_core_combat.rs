//! Tier 1 isolated happy-path E2E tests covering features F01 through F15 (76 tests).

use exiled_forge_e2e::artifacts;
use exiled_forge_e2e::assertions::{assert_approx_eq, assert_in_range_f32};
use exiled_forge_e2e::cli;
use exiled_forge_e2e::contract::AppStateName;
use exiled_forge_e2e::harness::{new_driver, new_started_driver, new_started_seeded_driver};
use exiled_forge_e2e::oracles::{
    chebyshev_distance, chunk_coords_for_pos, distance_2d, expect_max_hp, expect_max_mana,
    expect_max_stamina, expect_xp_next,
};
use exiled_forge_e2e::paths;
use exiled_forge_e2e::save_probe;
use exiled_forge_e2e::validators::{assert_repo_validator_ok, check_passed};

// F01: 100% Offline Single-Player Architecture (5 tests)

#[test]
fn f01_cargo_manifest_forbids_network_and_telemetry_crates() {
    let report = assert_repo_validator_ok("check_offline_and_crates.py", &["--check", "manifest"]);
    assert!(check_passed(&report, "cargo_toml_banned_crates"));
}

#[test]
fn f01_cargo_lock_contains_zero_network_http_crates() {
    let report = assert_repo_validator_ok("check_offline_and_crates.py", &["--check", "lockfile"]);
    assert!(check_passed(&report, "cargo_lock_banned_crates"));
}

#[test]
fn f01_source_tree_has_zero_network_socket_or_http_calls() {
    let report = assert_repo_validator_ok("check_offline_and_crates.py", &["--check", "source"]);
    assert!(check_passed(&report, "src_no_network_primitives"));
}

#[test]
fn f01_headless_gameplay_boots_and_ticks_fully_offline() {
    let mut session = new_started_driver("vanguard");
    session.step_ticks(120);
    assert_eq!(session.app_state(), AppStateName::Playing);
    let player = session.player_snapshot();
    assert!(player.hp > 0 && player.max_hp > 0);
    assert!(session.active_chunk_count() >= 1);
}

#[test]
fn f01_offline_save_and_load_persists_strictly_to_local_save_dir() {
    let mut session = new_started_driver("vanguard");
    session.set_move_input(1.0, 0.0);
    session.step_seconds(0.4);
    session.set_move_input(0.0, 0.0);
    session.step_ticks(2);
    let saved_pos = session.player_snapshot().pos;

    session
        .save_game("manual_1")
        .expect("saving manual_1 to local TempDir should succeed");
    let slot_file = save_probe::find_slot_file(session.save_dir_path(), "manual_1")
        .expect("persisted manual_1 save file must exist inside TempDir");
    let size = artifacts::require_file_nonempty(&slot_file)
        .expect("persisted save file must be non-empty");
    assert!(size > 0);

    let mut reopened = session
        .reopen_same_saves()
        .expect("reopening fresh GameDriver on same save dir should succeed");
    reopened
        .load_game("manual_1")
        .expect("loading manual_1 should succeed");
    reopened.step_ticks(2);

    let loaded = reopened.player_snapshot();
    assert_eq!(loaded.class_id, "vanguard");
    assert!(
        distance_2d(loaded.pos, saved_pos) <= 0.1,
        "loaded pos {:?} diverged from saved pos {:?}",
        loaded.pos,
        saved_pos
    );
}

// F02: Cross-Platform Desktop + Android Primary Target (5 tests)

#[test]
fn f02_crate_declares_dual_lib_cdylib_and_desktop_bin() {
    let report = assert_repo_validator_ok("check_android_apk.py", &["--check", "crate-layout"]);
    assert!(check_passed(
        &report,
        "cargo_toml_android_cdylib_and_game_activity"
    ));
    assert!(check_passed(&report, "android_rust_entrypoints"));
}

#[test]
fn f02_android_gradle_project_targets_arm64_game_activity_sdk35() {
    let report = assert_repo_validator_ok("check_android_apk.py", &["--check", "gradle"]);
    assert!(check_passed(&report, "gradle_build_requirements"));
}

#[test]
fn f02_android_manifest_is_landscape_and_requests_zero_internet_permission() {
    let report = assert_repo_validator_ok("check_android_apk.py", &["--check", "manifest"]);
    assert!(check_passed(&report, "android_manifest_valid_and_offline"));
    assert!(check_passed(&report, "android_manifest_launcher_landscape"));
}

#[test]
fn f02_android_build_script_and_apk_bundle_native_libs_and_assets() {
    let build_script = paths::repo_root().join("scripts").join("build_android.sh");
    artifacts::require_file_nonempty(&build_script)
        .expect("scripts/build_android.sh must exist and be non-empty");
    let report = assert_repo_validator_ok("check_android_apk.py", &["--check", "apk"]);
    assert!(check_passed(&report, "apk_exists_and_under_150mb"));
    assert!(check_passed(&report, "apk_zip_required_entries"));
    assert!(check_passed(&report, "aapt2_dump_badging"));
    assert!(check_passed(&report, "apksigner_verify"));
}

#[test]
fn f02_desktop_binary_cli_headless_smoke_exits_zero() {
    let (out, smoke) =
        cli::run_headless_smoke(60).expect("exiled-forge --headless-smoke --ticks 60 must run");
    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    assert!(smoke.ok);
    assert_eq!(smoke.ticks, 60);
    assert!(smoke.active_chunks >= 1);
}

// F03: Top-Level AppState Machine (5 tests)

#[test]
fn f03_boots_into_menu_state_before_starting_game() {
    let mut session = new_driver();
    let clock0 = session.world_clock();
    session.step_ticks(4);
    assert_eq!(session.app_state(), AppStateName::Menu);
    let clock1 = session.world_clock();
    assert_eq!(
        (clock1.day, clock1.hour, clock1.minute),
        (clock0.day, clock0.hour, clock0.minute)
    );
}

#[test]
fn f03_start_new_game_transitions_menu_to_playing() {
    let mut session = new_driver();
    assert_eq!(session.app_state(), AppStateName::Menu);
    session
        .start_new_game("vanguard")
        .expect("start_new_game(vanguard) must succeed");
    session.step_ticks(2);
    assert_eq!(session.app_state(), AppStateName::Playing);
    let p = session.player_snapshot();
    assert!(p.max_hp > 0 && p.hp == p.max_hp);
}

#[test]
fn f03_pause_and_resume_freezes_and_resumes_simulation() {
    let mut session = new_started_driver("vanguard");
    let pos0 = session.player_snapshot().pos;
    let clock0 = session.world_clock();

    session.set_pause(true);
    session.step_ticks(2);
    assert_eq!(session.app_state(), AppStateName::Paused);

    session.set_move_input(1.0, 0.0);
    session.step_seconds(1.5);
    assert_eq!(session.app_state(), AppStateName::Paused);
    assert!(distance_2d(session.player_snapshot().pos, pos0) < 0.01);
    let clock_paused = session.world_clock();
    assert_eq!(
        (clock_paused.day, clock_paused.hour, clock_paused.minute),
        (clock0.day, clock0.hour, clock0.minute)
    );

    session.set_pause(false);
    session.step_ticks(2);
    assert_eq!(session.app_state(), AppStateName::Playing);
    session.step_seconds(0.4);
    assert!(session.player_snapshot().pos[0] > pos0[0]);
}

#[test]
fn f03_merchant_interaction_during_open_hours_enters_shop_state() {
    let mut session = new_started_driver("vanguard");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("interacting with merchant_tomas during open hours must succeed");
    assert!(shop.is_open);
    assert!(!shop.items.is_empty());
    assert_eq!(session.app_state(), AppStateName::Shop);
}

#[test]
fn f03_player_defeat_enters_game_over_state() {
    let mut session = new_started_seeded_driver("arcanist", 11);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("should reach a hostile goblin on the overworld");
    assert!(goblin.alive);

    for _ in 0..400 {
        if session.app_state() == AppStateName::GameOver {
            break;
        }
        if let Some(enemy) = session
            .nearby_enemies()
            .into_iter()
            .find(|e| e.id == goblin.id)
            && distance_2d(session.player_snapshot().pos, enemy.pos) > 22.0
        {
            session.walk_toward(enemy.pos, 16.0, 0.5);
        }
        session.step_seconds(0.25);
    }

    assert_eq!(session.player_snapshot().hp, 0);
    assert_eq!(session.app_state(), AppStateName::GameOver);
}

// F04: Pixel-Perfect 480x270 16-bit Crisp Viewport (5 tests)

#[test]
fn f04_ldtk_maps_use_16px_pixel_art_tile_grid_matching_480x270() {
    let ow = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "overworld"]);
    assert!(check_passed(&ow, "ldtk_overworld_32x32"));
    let dg = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "dungeon"]);
    assert!(check_passed(&dg, "ldtk_sunken_crypt"));
}

#[test]
fn f04_sprites_directory_contains_valid_crisp_16bit_png_sheets() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "sprites"]);
    assert!(check_passed(&report, "sprites_valid_png"));
}

#[test]
fn f04_app_configures_480x270_nearest_neighbor_viewport() {
    let report =
        assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "viewport-config"]);
    assert!(check_passed(&report, "viewport_480x270_config"));
}

#[test]
fn f04_distinct_z_layers_prevent_bevy_0_20_equal_z_flicker() {
    let report =
        assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "viewport-config"]);
    assert!(check_passed(&report, "viewport_distinct_z_layers"));
}

#[test]
fn f04_simulation_position_integrates_smoothly_at_60hz_fixed_step() {
    let mut session = new_started_driver("vanguard");
    session.set_move_input(1.0, 0.0);
    let mut prev_x = session.player_snapshot().pos[0];
    let mut deltas = Vec::with_capacity(10);
    for _ in 0..10 {
        session.step_ticks(1);
        let cur_x = session.player_snapshot().pos[0];
        let dx = cur_x - prev_x;
        assert!(dx > 0.0, "expected positive 60 Hz x-step, got {dx}");
        deltas.push(dx);
        prev_x = cur_x;
    }
    let first = deltas[0];
    for dx in &deltas[1..] {
        assert_approx_eq(
            *dx,
            first,
            first * 0.25 + 0.05,
            "per-tick x velocity consistency",
        );
    }
}

// F05: 2D Dynamic Lighting, Torches & Fog (5 tests)

#[test]
fn f05_daytime_ambient_light_intensity_is_bright() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(12);
    session.step_ticks(6);
    let clock = session.world_clock();
    assert_eq!(clock.phase, "Day");
    assert!(
        clock.ambient_light_intensity >= 0.85,
        "midday ambient intensity {} < 0.85",
        clock.ambient_light_intensity
    );
}

#[test]
fn f05_nighttime_ambient_light_drops_below_daytime() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(12);
    session.step_ticks(6);
    let day_light = session.world_clock().ambient_light_intensity;

    session.advance_to_hour(23);
    session.step_ticks(6);
    let night_clock = session.world_clock();
    assert_eq!(night_clock.phase, "Night");
    assert!(night_clock.ambient_light_intensity < day_light);
    assert!(
        night_clock.ambient_light_intensity <= 0.35,
        "night ambient intensity {} > 0.35",
        night_clock.ambient_light_intensity
    );
}

#[test]
fn f05_dawn_and_dusk_ambient_light_transitions_smoothly() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(2);
    let night = session.world_clock().ambient_light_intensity;

    session.advance_to_hour(6);
    session.advance_game_hours(0.5);
    session.step_ticks(4);
    let dawn = session.world_clock().ambient_light_intensity;

    session.advance_to_hour(12);
    let day = session.world_clock().ambient_light_intensity;

    session.advance_to_hour(19);
    session.advance_game_hours(0.5);
    session.step_ticks(4);
    let dusk = session.world_clock().ambient_light_intensity;

    assert!(
        night < dawn && dawn < day,
        "expected night ({night}) < dawn ({dawn}) < day ({day})"
    );
    assert!(
        night < dusk && dusk < day,
        "expected night ({night}) < dusk ({dusk}) < day ({day})"
    );
}

#[test]
fn f05_player_torch_toggles_lit_state_on_and_off() {
    let mut session = new_started_driver("vanguard");
    assert!(!session.player_snapshot().torch_lit);
    let torch_slot = session
        .find_consumable_slot("torch")
        .expect("vanguard hotbar must expose a torch quick slot");

    session.use_hotbar_consumable(torch_slot);
    session.step_ticks(3);
    assert!(session.player_snapshot().torch_lit);

    session.use_hotbar_consumable(torch_slot);
    session.step_ticks(3);
    assert!(!session.player_snapshot().torch_lit);
}

#[test]
fn f05_dungeon_ambient_lighting_is_dim_with_placed_wall_torches() {
    let crypt_path = paths::maps_dir().join("dungeons").join("sunken_crypt.ldtk");
    let entities = artifacts::find_ldtk_entity_identifiers(&crypt_path)
        .expect("sunken_crypt.ldtk must parse cleanly");
    let torch_count = entities
        .iter()
        .filter(|id| id.to_ascii_lowercase().contains("torch"))
        .count();
    assert!(
        torch_count >= 2,
        "expected >= 2 wall torch entities in sunken_crypt.ldtk, found {torch_count}"
    );

    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(12);
    let overworld_ambient = session.world_clock().ambient_light_intensity;
    session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("entering sunken_crypt should succeed");
    session.step_ticks(4);
    let dungeon_ambient = session.world_clock().ambient_light_intensity;
    assert!(
        dungeon_ambient < overworld_ambient,
        "dungeon ambient ({dungeon_ambient}) should be dimmer than midday overworld ({overworld_ambient})"
    );
}

// F06: Unified Multi-Device Input (5 tests)

#[test]
fn f06_cargo_manifest_declares_leafwing_input_manager() {
    let report = assert_repo_validator_ok("check_offline_and_crates.py", &["--check", "leafwing"]);
    assert!(check_passed(&report, "cargo_toml_leafwing_input_manager"));
}

#[test]
fn f06_movement_input_responds_within_single_16ms_fixed_step() {
    let mut session = new_started_driver("vanguard");
    let pos0 = session.player_snapshot().pos;
    session.set_move_input(1.0, 0.0);
    session.step_ticks(1);
    let pos1 = session.player_snapshot().pos;
    assert!(
        pos1[0] > pos0[0],
        "movement input must displace player within 1 fixed step (16.67ms)"
    );
}

#[test]
fn f06_rebind_action_accepts_valid_combat_key_bindings() {
    let mut session = new_started_driver("vanguard");
    session
        .rebind_action("attack", "KeyJ")
        .expect("rebinding attack to KeyJ must succeed");
    session
        .rebind_action("dodge", "KeyK")
        .expect("rebinding dodge to KeyK must succeed");
    session.trigger_attack();
    session.step_ticks(3);
    session.trigger_dodge();
    session.step_ticks(3);
    assert!(session.player_snapshot().is_dodging);
}

#[test]
fn f06_rebind_action_accepts_movement_and_utility_bindings() {
    let mut session = new_started_driver("vanguard");
    for (action, key) in [
        ("move_up", "ArrowUp"),
        ("interact", "KeyF"),
        ("block", "ShiftRight"),
        ("skill_1", "Digit5"),
    ] {
        session
            .rebind_action(action, key)
            .unwrap_or_else(|err| panic!("rebinding {action} -> {key} failed: {err}"));
    }
}

#[test]
fn f06_all_primary_actions_dispatch_through_unified_input_layer() {
    let mut session = new_started_driver("vanguard");
    let p0 = session.player_snapshot();

    session.set_move_input(1.0, 0.0);
    session.set_sprint(true);
    session.step_seconds(0.2);
    let p_sprint = session.player_snapshot();
    assert!(p_sprint.pos[0] > p0.pos[0]);
    assert!(p_sprint.stamina < p0.stamina);
    session.set_sprint(false);
    session.set_move_input(0.0, 0.0);

    session.trigger_dodge();
    session.step_ticks(3);
    assert!(session.player_snapshot().is_dodging);
    session.step_seconds(1.0);

    session.set_block(true);
    session.step_seconds(0.1);
    session.set_block(false);
    session.trigger_attack();
    session.step_seconds(0.1);
    assert_eq!(session.app_state(), AppStateName::Playing);
}

// F07: Android Virtual Joystick & Responsive Multi-Touch Controls (5 tests)

#[test]
fn f07_virtual_joystick_moves_player_in_cardinal_and_diagonal_dirs() {
    let mut session = new_started_driver("vanguard");
    let p0 = session.player_snapshot().pos;

    session.set_touch_joystick(1, 1.0, 0.0);
    session.step_seconds(0.2);
    let p1 = session.player_snapshot().pos;
    assert!(p1[0] > p0[0]);

    session.set_touch_joystick(1, 0.0, 1.0);
    session.step_seconds(0.2);
    let p2 = session.player_snapshot().pos;
    assert!(p2[1] > p1[1]);

    session.set_touch_joystick(1, -0.707, -0.707);
    session.step_seconds(0.2);
    let p3 = session.player_snapshot().pos;
    assert!(p3[0] < p2[0] && p3[1] < p2[1]);

    session.release_touch(1);
    session.step_ticks(2);
    let p_stopped = session.player_snapshot().pos;
    session.step_seconds(0.2);
    assert!(distance_2d(session.player_snapshot().pos, p_stopped) < 0.05);
}

#[test]
fn f07_touch_buttons_trigger_dodge_and_attack_actions() {
    let mut session = new_started_seeded_driver("vanguard", 72);
    let stamina0 = session.player_snapshot().stamina;

    session.press_touch_button(2, "dodge");
    session.step_ticks(3);
    let mid = session.player_snapshot();
    assert!(mid.is_dodging && mid.is_invulnerable);
    assert!(mid.stamina < stamina0);
    session.release_touch(2);
    session.step_seconds(0.5);

    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("must approach goblin for touch attack verification");
    let hp0 = goblin.hp;
    let events_before = session.last_combat_events().len();
    session.press_touch_button(3, "attack");
    session.step_seconds(0.20);
    session.release_touch(3);
    let hp1 = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert!(
        hp1 < hp0 || session.last_combat_events().len() > events_before,
        "touch attack button must strike nearby goblin or emit combat event"
    );
}

#[test]
fn f07_independent_multi_touch_ids_move_while_tapping_action() {
    let mut session = new_started_driver("vanguard");
    session.set_touch_joystick(10, 1.0, 0.0);
    session.press_touch_button(20, "attack");
    session.step_ticks(4);
    session.release_touch(20);

    let pos_mid = session.player_snapshot().pos;
    session.step_ticks(15);
    let pos_end = session.player_snapshot().pos;
    session.release_touch(10);

    assert!(
        pos_end[0] > pos_mid[0],
        "releasing finger 20 must not cancel active joystick finger 10"
    );
}

#[test]
fn f07_touch_pause_button_toggles_pause_state() {
    let mut session = new_started_driver("vanguard");
    assert_eq!(session.app_state(), AppStateName::Playing);
    session.press_touch_button(30, "pause");
    session.step_ticks(2);
    session.release_touch(30);
    assert_eq!(session.app_state(), AppStateName::Paused);
}

#[test]
fn f07_touch_controls_meet_48dp_minimum_tap_target_and_safe_area() {
    let report =
        assert_repo_validator_ok("check_antislop_contrast.py", &["--check", "touch-targets"]);
    assert!(check_passed(&report, "touch_targets_48dp_and_safe_area"));
}

// F08: 4 Playable Starting Archetypes (Classes) (5 tests)

#[test]
fn f08_classes_ron_defines_all_four_prd_archetypes() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "classes"]);
    assert!(check_passed(&report, "ron_classes_4_archetypes"));
}

#[test]
fn f08_vanguard_starts_with_high_str_melee_weapon_and_shield() {
    let session = new_started_driver("vanguard");
    let p = session.player_snapshot();
    let eq = session.equipped_items();
    assert_eq!(p.class_id, "vanguard");
    assert!(p.attributes.str_val >= p.attributes.agi_val);
    assert!(p.attributes.str_val >= p.attributes.int_val);
    assert_eq!(p.max_hp, expect_max_hp(1, p.attributes.str_val));
    assert!(eq.weapon.is_some());
    assert!(eq.offhand.is_some());
}

#[test]
fn f08_shadowblade_starts_with_high_agi_and_rogue_kit() {
    let van = new_started_driver("vanguard").player_snapshot();
    let sb_session = new_started_driver("shadowblade");
    let sb = sb_session.player_snapshot();
    assert_eq!(sb.class_id, "shadowblade");
    assert!(sb.attributes.agi_val > van.attributes.agi_val);
    assert_approx_eq(
        sb.max_stamina,
        expect_max_stamina(1, sb.attributes.agi_val),
        0.5,
        "shadowblade L1 max_stamina",
    );
    assert!(sb_session.equipped_items().weapon.is_some());
}

#[test]
fn f08_arcanist_starts_with_high_int_and_elemental_skills() {
    let van = new_started_driver("vanguard").player_snapshot();
    let arc_session = new_started_driver("arcanist");
    let arc = arc_session.player_snapshot();
    assert_eq!(arc.class_id, "arcanist");
    assert!(arc.attributes.int_val > van.attributes.int_val);
    assert_approx_eq(
        arc.max_mana,
        expect_max_mana(1, arc.attributes.int_val),
        0.5,
        "arcanist L1 max_mana",
    );
    let skill_names: Vec<String> = arc
        .active_hotbar
        .skills
        .iter()
        .filter_map(|s| s.skill_id.clone())
        .map(|s| s.to_ascii_lowercase())
        .collect();
    assert!(
        skill_names
            .iter()
            .any(|s| s.contains("fire") || s.contains("frost") || s.contains("lightning")),
        "arcanist hotbar must contain elemental skills, got {skill_names:?}"
    );
}

#[test]
fn f08_templar_starts_with_paladin_stats_and_heal_aura_skills() {
    let session = new_started_driver("templar");
    let p = session.player_snapshot();
    assert_eq!(p.class_id, "templar");
    assert_eq!(p.max_hp, expect_max_hp(1, p.attributes.str_val));
    assert_approx_eq(
        p.max_stamina,
        expect_max_stamina(1, p.attributes.agi_val),
        0.5,
        "templar L1 max_stamina",
    );
    assert_approx_eq(
        p.max_mana,
        expect_max_mana(1, p.attributes.int_val),
        0.5,
        "templar L1 max_mana",
    );
    let skill_names: Vec<String> = p
        .active_hotbar
        .skills
        .iter()
        .filter_map(|s| s.skill_id.clone())
        .map(|s| s.to_ascii_lowercase())
        .collect();
    assert!(
        skill_names
            .iter()
            .any(|s| s.contains("heal") || s.contains("aura") || s.contains("smite")),
        "templar hotbar must include heal/aura skills, got {skill_names:?}"
    );
}

// F09: 4 Core Attributes, XP Curve & Skill Tree (5 tests)

#[test]
fn f09_level1_xp_next_and_derived_stat_formulas_match_prd() {
    let session = new_started_driver("vanguard");
    let p = session.player_snapshot();
    assert_eq!(p.level, 1);
    assert_eq!(p.xp, 0);
    assert_eq!(p.xp_next, expect_xp_next(1));
    assert_eq!(p.xp_next, 100);
    assert_eq!(p.max_hp, expect_max_hp(1, p.attributes.str_val));
    assert_approx_eq(
        p.max_stamina,
        expect_max_stamina(1, p.attributes.agi_val),
        0.5,
        "max_stamina",
    );
    assert_approx_eq(
        p.max_mana,
        expect_max_mana(1, p.attributes.int_val),
        0.5,
        "max_mana",
    );
}

#[test]
fn f09_defeating_enemy_grants_xp_toward_next_level() {
    let mut session = new_started_seeded_driver("vanguard", 21);
    let xp0 = session.player_snapshot().xp;
    session
        .defeat_enemy(Some("goblin"), 20.0)
        .expect("vanguard must defeat a goblin");
    let p = session.player_snapshot();
    assert!(
        p.xp > xp0 || p.level > 1,
        "expected XP gain after defeating goblin"
    );
}

#[test]
fn f09_level_up_advances_xp_curve_and_grants_2_attr_and_1_skill_point() {
    let mut session = new_started_seeded_driver("vanguard", 22);
    let p = session
        .level_up_to(2)
        .expect("vanguard should reach level 2 via gameplay XP");
    assert!(p.level >= 2);
    assert_eq!(p.xp_next, expect_xp_next(p.level));
    if p.level == 2 {
        assert_eq!(p.xp_next, 293);
    }
    assert!(p.unspent_attr_points >= 2);
    assert!(p.unspent_skill_points >= 1);
    assert_eq!(p.max_hp, expect_max_hp(p.level, p.attributes.str_val));
}

#[test]
fn f09_allocate_attribute_updates_core_stat_and_derived_pools() {
    let mut session = new_started_seeded_driver("vanguard", 23);
    let before = session
        .level_up_to(2)
        .expect("vanguard must level up to receive attribute points");
    assert!(before.unspent_attr_points >= 2);

    session
        .allocate_attribute("str")
        .expect("allocating STR must succeed");
    session
        .allocate_attribute("int")
        .expect("allocating INT must succeed");
    let after = session.player_snapshot();

    assert_eq!(after.attributes.str_val, before.attributes.str_val + 1);
    assert_eq!(after.max_hp, before.max_hp + 10);
    assert_eq!(after.attributes.int_val, before.attributes.int_val + 1);
    assert_approx_eq(
        after.max_mana,
        before.max_mana + 10.0,
        0.5,
        "INT +1 grants +10 mana",
    );
    assert_eq!(after.unspent_attr_points, before.unspent_attr_points - 2);
}

#[test]
fn f09_unlock_skill_consumes_skill_point_and_activates_node() {
    let skill_id = artifacts::first_unlockable_skill_id("vanguard")
        .expect("skills.ron must define an unlockable vanguard skill");
    let mut session = new_started_seeded_driver("vanguard", 24);
    let before = session
        .level_up_to(2)
        .expect("vanguard must level up to earn a skill point");
    assert!(before.unspent_skill_points >= 1);

    session
        .unlock_skill(&skill_id)
        .unwrap_or_else(|err| panic!("unlock_skill({skill_id}) failed: {err}"));
    let after = session.player_snapshot();
    assert_eq!(after.unspent_skill_points, before.unspent_skill_points - 1);
    let in_unlocked = after.unlocked_skills.contains(&skill_id);
    let in_hotbar = after
        .active_hotbar
        .skills
        .iter()
        .any(|s| s.skill_id.as_deref() == Some(skill_id.as_str()));
    assert!(
        in_unlocked || in_hotbar,
        "unlocked skill '{skill_id}' must appear on player"
    );
}

// F10: 8-Directional Movement, Sprint & Wall Collision (5 tests)

#[test]
fn f10_cardinal_four_directions_translate_expected_axes() {
    let mut session = new_started_driver("vanguard");

    let p0 = session.player_snapshot().pos;
    session.set_move_input(1.0, 0.0);
    session.step_seconds(0.2);
    let p_e = session.player_snapshot().pos;
    assert!(p_e[0] > p0[0] && (p_e[1] - p0[1]).abs() < 0.05);

    session.set_move_input(-1.0, 0.0);
    session.step_seconds(0.2);
    let p_w = session.player_snapshot().pos;
    assert!(p_w[0] < p_e[0]);

    session.set_move_input(0.0, 1.0);
    session.step_seconds(0.2);
    let p_n = session.player_snapshot().pos;
    assert!(p_n[1] > p_w[1] && (p_n[0] - p_w[0]).abs() < 0.05);

    session.set_move_input(0.0, -1.0);
    session.step_seconds(0.2);
    let p_s = session.player_snapshot().pos;
    assert!(p_s[1] < p_n[1]);
}

#[test]
fn f10_diagonal_movement_is_normalized_without_sqrt2_speed_boost() {
    let mut card = new_started_driver("vanguard");
    let c0 = card.player_snapshot().pos;
    card.set_move_input(1.0, 0.0);
    card.step_seconds(0.25);
    let d_card = distance_2d(c0, card.player_snapshot().pos);

    let mut diag = new_started_driver("vanguard");
    let g0 = diag.player_snapshot().pos;
    diag.set_move_input(1.0, 1.0);
    diag.step_seconds(0.25);
    let g1 = diag.player_snapshot().pos;
    let d_diag = distance_2d(g0, g1);

    assert!(g1[0] > g0[0] && g1[1] > g0[1]);
    assert!(d_card > 0.0 && d_diag > 0.0);
    let rel_err = (d_diag - d_card).abs() / d_card;
    assert!(
        rel_err <= 0.05,
        "diagonal speed not normalized: d_card={d_card}, d_diag={d_diag}, rel_err={rel_err}"
    );
}

#[test]
fn f10_sprint_increases_speed_and_drains_stamina() {
    let mut walk = new_started_driver("vanguard");
    let w0 = walk.player_snapshot().pos;
    walk.set_move_input(1.0, 0.0);
    walk.step_seconds(0.3);
    let d_walk = distance_2d(w0, walk.player_snapshot().pos);

    let mut sprint = new_started_driver("vanguard");
    let s0 = sprint.player_snapshot();
    sprint.set_move_input(1.0, 0.0);
    sprint.set_sprint(true);
    sprint.step_seconds(0.3);
    let s1 = sprint.player_snapshot();
    let d_sprint = distance_2d(s0.pos, s1.pos);

    assert!(
        d_sprint > d_walk * 1.30,
        "expected sprint ({d_sprint}) > 1.30x walk ({d_walk})"
    );
    assert!(
        s1.stamina < s0.stamina,
        "sprinting must drain stamina ({} -> {})",
        s0.stamina,
        s1.stamina
    );
}

#[test]
fn f10_wall_collision_blocks_penetration_without_tunneling() {
    let mut session = new_started_driver("vanguard");
    let dirs = [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
    let mut wall_hit: Option<([f32; 2], (f32, f32))> = None;
    for dir in dirs {
        if let Ok(pos) = session.walk_until_wall(dir.0, dir.1, 8.0) {
            wall_hit = Some((pos, dir));
            break;
        }
    }
    let (wall_pos, (dx, dy)) = wall_hit.expect("must reach a solid LDtk wall on overworld");

    session.set_move_input(dx, dy);
    session.set_sprint(true);
    session.step_seconds(1.0);
    let after = session.player_snapshot().pos;
    let blocked_delta = if dx.abs() > 0.5 {
        (after[0] - wall_pos[0]).abs()
    } else {
        (after[1] - wall_pos[1]).abs()
    };
    assert!(
        blocked_delta < 0.5,
        "sprint into wall penetrated {blocked_delta} px (wall={wall_pos:?}, after={after:?})"
    );
}

#[test]
fn f10_diagonal_input_against_wall_slides_along_free_axis() {
    let mut session = new_started_driver("vanguard");
    let mut found = None;
    for dir in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        if let Ok(pos) = session.walk_until_wall(dir.0, dir.1, 8.0) {
            found = Some((pos, dir));
            break;
        }
    }
    let (wall_pos, (wx, wy)) = found.expect("must reach a solid wall to test sliding");

    let (ix, iy) = if wx.abs() > 0.5 { (wx, 1.0) } else { (1.0, wy) };
    session.set_move_input(ix, iy);
    session.step_seconds(0.3);
    let after = session.player_snapshot().pos;
    let (blocked_move, slide_move) = if wx.abs() > 0.5 {
        (
            (after[0] - wall_pos[0]).abs(),
            (after[1] - wall_pos[1]).abs(),
        )
    } else {
        (
            (after[1] - wall_pos[1]).abs(),
            (after[0] - wall_pos[0]).abs(),
        )
    };
    assert!(blocked_move < 0.5, "blocked axis moved {blocked_move} px");
    assert!(
        slide_move > 2.0,
        "free axis failed to slide ({slide_move} px)"
    );
}

// F11: Dodge Roll (0.25s i-frames) & Stamina Regen (5 tests)

#[test]
fn f11_dodge_roll_consumes_22_stamina_and_dashes_player() {
    let mut walk = new_started_driver("vanguard");
    let w0 = walk.player_snapshot().pos;
    walk.set_move_input(1.0, 0.0);
    walk.step_seconds(0.28);
    let walk_dist = distance_2d(w0, walk.player_snapshot().pos);

    let mut dodge = new_started_driver("vanguard");
    let p0 = dodge.player_snapshot();
    dodge.set_move_input(1.0, 0.0);
    dodge.step_ticks(1);
    dodge.trigger_dodge();
    dodge.step_seconds(0.28);
    let p1 = dodge.player_snapshot();

    let spent = p0.stamina - p1.stamina;
    assert_in_range_f32(spent, 20.0, 24.0, "dodge roll stamina cost");
    let dodge_dist = distance_2d(p0.pos, p1.pos);
    assert!(
        dodge_dist > walk_dist,
        "dodge roll distance ({dodge_dist}) must exceed normal walk ({walk_dist})"
    );
}

#[test]
fn f11_dodge_roll_grants_invulnerability_during_0_25s_window() {
    let mut session = new_started_driver("vanguard");
    session.set_move_input(1.0, 0.0);
    session.trigger_dodge();

    session.step_seconds(0.05);
    let early = session.player_snapshot();
    assert!(early.is_dodging && early.is_invulnerable);

    session.step_seconds(0.15);
    let late = session.player_snapshot();
    assert!(late.is_dodging && late.is_invulnerable);
}

#[test]
fn f11_dodge_invulnerability_clears_after_0_25s_window() {
    let mut session = new_started_driver("vanguard");
    session.trigger_dodge();
    session.step_seconds(0.32);
    let after = session.player_snapshot();
    assert!(!after.is_invulnerable);
    assert!(!after.is_dodging);
}

#[test]
fn f11_dodge_iframes_negate_incoming_enemy_hit_damage() {
    let mut session = new_started_seeded_driver("vanguard", 31);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("must approach goblin");
    session
        .wait_for_enemy_telegraph(&goblin.id, 6.0)
        .expect("goblin must telegraph an attack");
    let hp0 = session.player_snapshot().hp;
    session.step_seconds(0.35);
    session.trigger_dodge();
    session.step_seconds(0.20);
    assert_eq!(
        session.player_snapshot().hp,
        hp0,
        "dodge roll i-frames must negate incoming enemy damage"
    );
}

#[test]
fn f11_stamina_regenerates_automatically_after_idle_delay() {
    let mut session = new_started_driver("vanguard");
    session.trigger_dodge();
    session.step_seconds(0.30);
    let low = session.player_snapshot();
    assert!(low.stamina < low.max_stamina);

    session.step_seconds(1.6);
    let recovered = session.player_snapshot();
    assert!(recovered.stamina > low.stamina);
    assert!(
        recovered.stamina >= recovered.max_stamina - 1.0,
        "stamina {} did not recover near max {}",
        recovered.stamina,
        recovered.max_stamina
    );
}

// F12: Real-Time Combat Mechanics & Hitbox/Hurtbox (6 tests)

#[test]
fn f12_three_hit_melee_combo_escalates_damage() {
    let mut session = new_started_seeded_driver("vanguard", 42);
    let _enemy = session
        .walk_to_nearest_enemy(None, 20.0, 12.0)
        .expect("must approach an enemy for 3-hit combo");

    let mut combo_hits = Vec::new();
    for _ in 0..3 {
        let before = session.recent_damage_numbers().len();
        session.trigger_attack();
        session.step_seconds(0.22);
        let after = session.recent_damage_numbers();
        if let Some(&dmg) = after.get(before) {
            combo_hits.push(dmg);
        }
    }
    assert!(
        combo_hits.len() >= 3,
        "expected 3 combo hits to register, got {combo_hits:?}"
    );
    assert!(
        combo_hits[2] > combo_hits[0],
        "3rd combo hit ({}) must exceed 1st hit ({})",
        combo_hits[2],
        combo_hits[0]
    );
}

#[test]
fn f12_single_swing_deduplicates_hits_per_target() {
    let mut session = new_started_seeded_driver("vanguard", 43);
    let enemy = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("must approach goblin");
    let hp0 = enemy.hp;
    let dmg_len0 = session.recent_damage_numbers().len();

    session.trigger_attack();
    session.step_seconds(0.35);

    let nums = session.recent_damage_numbers();
    assert_eq!(
        nums.len(),
        dmg_len0 + 1,
        "single weapon swing must register exactly 1 hit per target"
    );
    let hp1 = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == enemy.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert_eq!(hp0.saturating_sub(hp1), nums[dmg_len0]);
}

#[test]
fn f12_shield_block_mitigates_incoming_physical_damage() {
    let mut raw_run = new_started_seeded_driver("vanguard", 44);
    let g_raw = raw_run
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("raw run must approach goblin");
    raw_run
        .wait_for_enemy_telegraph(&g_raw.id, 6.0)
        .expect("goblin must telegraph in raw run");
    let hp_raw0 = raw_run.player_snapshot().hp;
    raw_run.step_seconds(0.85);
    let dmg_raw = hp_raw0.saturating_sub(raw_run.player_snapshot().hp);
    assert!(dmg_raw > 0, "unblocked goblin hit must deal damage");

    let mut blk_run = new_started_seeded_driver("vanguard", 44);
    let g_blk = blk_run
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("block run must approach goblin");
    blk_run
        .wait_for_enemy_telegraph(&g_blk.id, 6.0)
        .expect("goblin must telegraph in block run");
    let p_blk0 = blk_run.player_snapshot();
    blk_run.set_block(true);
    blk_run.step_seconds(0.85);
    let p_blk1 = blk_run.player_snapshot();
    let dmg_blk = p_blk0.hp.saturating_sub(p_blk1.hp);

    let max_expected = ((dmg_raw as f32) * 0.50).ceil() as u32;
    assert!(
        dmg_blk < dmg_raw && dmg_blk <= max_expected,
        "shield block should mitigate ~65% damage: raw={dmg_raw}, blocked={dmg_blk}"
    );
    assert!(
        p_blk1.stamina < p_blk0.stamina,
        "blocking a hit must spend stamina"
    );
}

#[test]
fn f12_timed_parry_negates_damage_and_staggers_attacker() {
    let mut session = new_started_seeded_driver("vanguard", 45);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("must approach goblin");
    session
        .wait_for_enemy_telegraph(&goblin.id, 6.0)
        .expect("goblin must telegraph");

    let before = session.player_snapshot();
    let wait_until_parry = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| (e.telegraph_remaining_secs - 0.08).max(0.0))
        .unwrap_or(0.45);
    session.step_seconds(wait_until_parry);
    session.set_block(true);
    session.step_seconds(0.20);
    session.set_block(false);

    let after = session.player_snapshot();
    assert_eq!(
        after.hp, before.hp,
        "timed parry must negate 100% of damage"
    );
    assert_approx_eq(
        after.stamina,
        before.stamina,
        0.5,
        "timed parry costs 0 stamina",
    );
    let staggered = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.is_staggered)
        .unwrap_or(false);
    let parry_logged = session.last_combat_events().iter().any(|ev| {
        ev.to_ascii_lowercase().contains("parry") || ev.to_ascii_lowercase().contains("stagger")
    });
    assert!(
        staggered || parry_logged,
        "timed parry must stagger attacker"
    );
}

#[test]
fn f12_shadowblade_ranged_and_backstab_attacks_deal_damage() {
    let mut session = new_started_seeded_driver("shadowblade", 46);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 64.0, 12.0)
        .expect("shadowblade must locate a goblin");
    let p = session.player_snapshot();
    assert!(distance_2d(p.pos, goblin.pos) > 35.0);

    let dx = goblin.pos[0] - p.pos[0];
    let dy = goblin.pos[1] - p.pos[1];
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    session.set_move_input(dx / len, dy / len);
    session.step_ticks(1);
    session.set_move_input(0.0, 0.0);

    let ranged_slot = session
        .find_skill_slot("dagger")
        .or_else(|| session.find_skill_slot("arrow"))
        .or_else(|| session.find_skill_slot("shot"))
        .unwrap_or(0);
    session.use_hotbar_skill(ranged_slot);
    session.step_seconds(0.45);

    let after = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .expect("goblin should still be inspectable");
    assert!(
        after.hp < goblin.max_hp,
        "shadowblade ranged attack from > 35 px must damage goblin"
    );

    // Flank behind the target and execute a backstab strike.
    let rear_target = [after.pos[0] + 18.0, after.pos[1]];
    session.walk_toward(rear_target, 6.0, 3.0);
    session.set_move_input(-1.0, 0.0);
    session.step_ticks(1);
    session.set_move_input(0.0, 0.0);
    let nums_before = session.recent_damage_numbers().len();
    session.trigger_attack();
    session.step_seconds(0.20);
    let nums_after = session.recent_damage_numbers();
    assert!(
        nums_after.len() > nums_before && nums_after[nums_before] > 0,
        "shadowblade rear melee strike must register damage"
    );
}

#[test]
fn f12_arcanist_elemental_magic_and_templar_heal_work() {
    let mut arc = new_started_seeded_driver("arcanist", 47);
    let goblin = arc
        .walk_to_nearest_enemy(Some("goblin"), 60.0, 12.0)
        .expect("arcanist must locate goblin");
    let mana0 = arc.player_snapshot().mana;
    arc.use_hotbar_skill(0);
    arc.step_seconds(0.4);
    assert!(arc.player_snapshot().mana < mana0);
    let g_after = arc
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert!(g_after < goblin.hp, "arcanist spell must damage goblin");

    let mut templar = new_started_seeded_driver("templar", 48);
    let foe = templar
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("templar must approach goblin to take damage");
    templar
        .wait_for_enemy_telegraph(&foe.id, 6.0)
        .expect("goblin must telegraph");
    templar.step_seconds(0.85);
    let damaged = templar.player_snapshot();
    assert!(
        damaged.hp < damaged.max_hp,
        "templar must take damage before healing"
    );

    let heal_slot = templar.find_skill_slot("heal").unwrap_or(0);
    templar.use_hotbar_skill(heal_slot);
    templar.step_ticks(6);
    let healed = templar.player_snapshot();
    assert!(healed.mana < damaged.mana, "templar heal must spend mana");
    assert!(healed.hp > damaged.hp, "templar heal must restore HP");
}

// F13: Enemy Telegraph (0.4-0.7s), Hitstop (30-50ms), Knockback & Combat VFX (5 tests)

#[test]
fn f13_enemy_heavy_attack_telegraphs_for_0_4_to_0_7s_before_hit() {
    let mut session = new_started_seeded_driver("vanguard", 51);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("must reach goblin");
    session
        .wait_for_enemy_telegraph(&goblin.id, 6.0)
        .expect("goblin must begin telegraph");

    let hp0 = session.player_snapshot().hp;
    let mut telegraph_ticks = 0_u32;
    for _ in 0..90 {
        let state = session
            .nearby_enemies()
            .into_iter()
            .find(|e| e.id == goblin.id)
            .expect("goblin must remain alive during telegraph");
        if !state.is_telegraphing {
            break;
        }
        assert_eq!(
            session.player_snapshot().hp,
            hp0,
            "player must not take damage while enemy is still telegraphing"
        );
        telegraph_ticks += 1;
        session.step_ticks(1);
    }
    let secs = telegraph_ticks as f32 / 60.0;
    assert_in_range_f32(
        secs,
        0.40,
        0.70,
        "enemy heavy attack telegraph duration (s)",
    );
}

#[test]
fn f13_melee_hit_triggers_hitstop_within_30_to_50ms() {
    let mut session = new_started_seeded_driver("vanguard", 52);
    let _goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("must approach goblin");
    session.trigger_attack();

    let mut observed_hitstop = 0.0_f32;
    for _ in 0..8 {
        session.step_ticks(1);
        let hs = session.hitstop_remaining_ms();
        if hs > observed_hitstop {
            observed_hitstop = hs;
        }
    }
    assert_in_range_f32(observed_hitstop, 30.0, 50.0, "melee hitstop duration (ms)");

    session.step_seconds(0.08);
    assert_approx_eq(
        session.hitstop_remaining_ms(),
        0.0,
        0.01,
        "hitstop clears after 80ms",
    );
}

#[test]
fn f13_melee_hit_applies_knockback_away_from_attacker() {
    let mut session = new_started_seeded_driver("vanguard", 53);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("must approach goblin");
    let p_pos = session.player_snapshot().pos;
    let dist0 = distance_2d(p_pos, goblin.pos);

    session.trigger_attack();
    session.step_seconds(0.15);

    let after = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .expect("goblin must survive single starter hit");
    let dist1 = distance_2d(session.player_snapshot().pos, after.pos);
    assert!(
        dist1 > dist0,
        "knockback must push enemy away from attacker (dist0={dist0}, dist1={dist1})"
    );
}

#[test]
fn f13_confirmed_hit_emits_floating_damage_number_and_vfx_event() {
    let mut session = new_started_seeded_driver("vanguard", 54);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("must approach goblin");
    let hp0 = goblin.hp;
    let nums0 = session.recent_damage_numbers().len();
    let events0 = session.last_combat_events().len();

    session.trigger_attack();
    session.step_seconds(0.10);

    let nums1 = session.recent_damage_numbers();
    assert!(nums1.len() > nums0, "hit must emit floating damage number");
    let hp1 = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert_eq!(nums1[nums0], hp0.saturating_sub(hp1));
    assert!(
        session.last_combat_events().len() > events0,
        "confirmed hit must record combat VFX event"
    );
}

#[test]
fn f13_player_defeats_goblin_to_zero_hp_in_real_time_combat() {
    let mut session = new_started_seeded_driver("vanguard", 55);
    let defeated = session
        .defeat_enemy(Some("goblin"), 20.0)
        .expect("vanguard must defeat a goblin in real-time combat");
    let still_alive = session
        .nearby_enemies()
        .into_iter()
        .any(|e| e.id == defeated.id && e.alive && e.hp > 0);
    assert!(
        !still_alive,
        "defeated goblin '{}' must reach 0 HP",
        defeated.id
    );
}

// F14: Skill & Consumable Hotbar (4 + 2 Slots) (5 tests)

#[test]
fn f14_hotbar_provides_four_skill_and_two_consumable_slots() {
    for class in ["vanguard", "arcanist"] {
        let session = new_started_driver(class);
        let hotbar = session.player_snapshot().active_hotbar;
        assert_eq!(hotbar.skills.len(), 4, "{class} must have 4 skill slots");
        assert_eq!(
            hotbar.consumables.len(),
            2,
            "{class} must have 2 quick consumable slots"
        );
        assert!(
            hotbar.skills.iter().any(|s| s.skill_id.is_some()),
            "{class} must populate starting skill slot"
        );
    }
}

#[test]
fn f14_use_hotbar_skill_executes_ability_and_starts_cooldown() {
    let mut session = new_started_driver("arcanist");
    let mana0 = session.player_snapshot().mana;
    session.use_hotbar_skill(0);
    session.step_ticks(3);
    let after = session.player_snapshot();
    assert!(after.mana < mana0, "casting skill slot 0 must consume mana");
    assert!(
        after.active_hotbar.skills[0].cooldown_remaining > 0.0,
        "skill slot 0 must enter cooldown after execution"
    );
}

#[test]
fn f14_health_potion_quick_slot_restores_hp_and_decrements_qty() {
    let mut session = new_started_seeded_driver("vanguard", 61);
    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("must approach goblin");
    session
        .wait_for_enemy_telegraph(&goblin.id, 6.0)
        .expect("goblin must telegraph");
    session.step_seconds(0.85);
    let damaged = session.player_snapshot();
    assert!(damaged.hp < damaged.max_hp);

    let slot = session
        .find_consumable_slot("health_potion")
        .expect("vanguard quick hotbar must include a health potion slot");
    let item_id = damaged.active_hotbar.consumables[slot]
        .clone()
        .expect("health potion slot must hold an item_id");
    let qty0 = session.item_quantity(&item_id);
    assert!(qty0 >= 1);

    session.use_hotbar_consumable(slot);
    session.step_ticks(2);
    let healed = session.player_snapshot();
    assert!(healed.hp > damaged.hp && healed.hp <= healed.max_hp);
    assert_eq!(session.item_quantity(&item_id), qty0 - 1);
}

#[test]
fn f14_mana_potion_quick_slot_restores_mana() {
    let mut session = new_started_driver("arcanist");
    session.use_hotbar_skill(0);
    session.step_ticks(3);
    let low = session.player_snapshot();
    assert!(low.mana < low.max_mana);

    let slot = session
        .find_consumable_slot("mana_potion")
        .expect("arcanist quick hotbar must include a mana potion slot");
    let item_id = low.active_hotbar.consumables[slot]
        .clone()
        .expect("mana potion slot must hold an item_id");
    let qty0 = session.item_quantity(&item_id);
    assert!(qty0 >= 1);

    session.use_hotbar_consumable(slot);
    session.step_ticks(2);
    assert!(session.player_snapshot().mana > low.mana);
    assert_eq!(session.item_quantity(&item_id), qty0 - 1);
}

#[test]
fn f14_torch_quick_slot_toggles_light_source() {
    let mut session = new_started_driver("vanguard");
    let slot = session
        .find_consumable_slot("torch")
        .expect("torch must be accessible in quick hotbar");
    assert!(!session.player_snapshot().torch_lit);

    session.use_hotbar_consumable(slot);
    session.step_ticks(2);
    assert!(session.player_snapshot().torch_lit);

    session.use_hotbar_consumable(slot);
    session.step_ticks(2);
    assert!(!session.player_snapshot().torch_lit);
}

// F15: Chunk-Based Open World (32x32 Tiles/Chunk) & LDtk Loading (5 tests)

#[test]
fn f15_overworld_ldtk_is_valid_multi_chunk_32x32_tile_map() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "overworld"]);
    assert!(check_passed(&report, "ldtk_overworld_32x32"));
    let overworld_path = paths::maps_dir().join("overworld.ldtk");
    let ldtk = artifacts::read_ldtk_json(&overworld_path).expect("overworld.ldtk must parse");
    let levels = ldtk
        .get("levels")
        .and_then(|v| v.as_array())
        .expect("overworld.ldtk must have levels array");
    let total_chunks: u64 = levels
        .iter()
        .map(|lvl| {
            let w = lvl.get("pxWid").and_then(|v| v.as_u64()).unwrap_or(0) / 512;
            let h = lvl.get("pxHei").and_then(|v| v.as_u64()).unwrap_or(0) / 512;
            w * h
        })
        .sum();
    assert!(
        total_chunks >= 4,
        "overworld.ldtk must span >= 4 chunks (512x512 px each), found {total_chunks}"
    );
}

#[test]
fn f15_initial_spawn_loads_bounded_3x3_chunk_neighborhood() {
    let mut session = new_started_driver("vanguard");
    session.step_ticks(10);
    let count = session.active_chunk_count();
    let coords = session.loaded_chunk_coords();
    let player_cell = chunk_coords_for_pos(session.player_snapshot().pos);

    assert!(
        (1..=9).contains(&count),
        "active_chunk_count {count} out of 1..=9"
    );
    assert_eq!(coords.len(), count);
    for coord in coords {
        assert!(
            chebyshev_distance(coord, player_cell) <= 1,
            "loaded chunk {coord:?} exceeds Chebyshev radius 1 from {player_cell:?}"
        );
    }
}

#[test]
fn f15_crossing_512px_chunk_boundary_streams_new_chunks() {
    let mut session = new_started_driver("vanguard");
    session.step_ticks(6);
    let mut chunks0 = session.loaded_chunk_coords();
    chunks0.sort();

    let start_pos = session.player_snapshot().pos;
    session.set_move_input(1.0, 0.0);
    session.set_sprint(true);
    for _ in 0..80 {
        session.step_seconds(0.15);
        if distance_2d(start_pos, session.player_snapshot().pos) > 540.0 {
            break;
        }
    }
    session.set_sprint(false);
    session.set_move_input(0.0, 0.0);
    session.step_ticks(4);

    let mut chunks1 = session.loaded_chunk_coords();
    chunks1.sort();
    assert!(session.active_chunk_count() <= 9);
    assert_ne!(
        chunks1, chunks0,
        "crossing 512px boundary must stream new chunks"
    );
}

#[test]
fn f15_walking_two_chunks_away_deactivates_origin_chunk() {
    let mut session = new_started_driver("vanguard");
    session.step_ticks(6);
    let origin_cell = chunk_coords_for_pos(session.player_snapshot().pos);

    session.set_move_input(1.0, 0.0);
    session.set_sprint(true);
    for _ in 0..160 {
        session.step_seconds(0.15);
        let cur_cell = chunk_coords_for_pos(session.player_snapshot().pos);
        if chebyshev_distance(origin_cell, cur_cell) >= 2 {
            break;
        }
    }
    session.set_sprint(false);
    session.set_move_input(0.0, 0.0);
    session.step_ticks(6);

    let final_cell = chunk_coords_for_pos(session.player_snapshot().pos);
    assert!(
        chebyshev_distance(origin_cell, final_cell) >= 2,
        "player must travel >= 2 chunks from {origin_cell:?}, ended at {final_cell:?}"
    );
    let loaded = session.loaded_chunk_coords();
    assert!(
        !loaded.contains(&origin_cell),
        "origin chunk {origin_cell:?} must deactivate once >= 2 chunks away (loaded={loaded:?})"
    );
}

#[test]
fn f15_cli_headless_smoke_reports_active_chunks_from_overworld() {
    let (out, smoke) =
        cli::run_headless_smoke(30).expect("exiled-forge --headless-smoke --ticks 30 must run");
    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
    assert!(smoke.ok);
    assert!(
        (1..=9).contains(&smoke.active_chunks),
        "expected active_chunks in 1..=9, got {}",
        smoke.active_chunks
    );
}
