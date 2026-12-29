//! Tier 1 isolated happy-path E2E tests covering features F16 through F32 (87 tests).

use std::collections::HashSet;
use std::time::Instant;

use exiled_forge_e2e::artifacts;
use exiled_forge_e2e::assertions::assert_in_range_u32;
use exiled_forge_e2e::cli;
use exiled_forge_e2e::harness::{new_started_driver, new_started_seeded_driver};
use exiled_forge_e2e::oracles::{
    distance_2d, expect_buy_price, expect_sell_price, expect_upgraded_weapon_damage,
};
use exiled_forge_e2e::paths;
use exiled_forge_e2e::save_probe;
use exiled_forge_e2e::validators::{assert_repo_validator_ok, check_passed};

// F16: WorldClock Day/Night Cycle (16-20 min Real Time) (5 tests)

#[test]
fn f16_world_clock_advances_at_18_min_per_day_pace() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(10);
    let c0 = session.world_clock();
    let total_min0 = c0.day * 1440 + u32::from(c0.hour) * 60 + u32::from(c0.minute);

    session.step_seconds(45.0);
    let c1 = session.world_clock();
    let total_min1 = c1.day * 1440 + u32::from(c1.hour) * 60 + u32::from(c1.minute);
    let elapsed_mins = total_min1.saturating_sub(total_min0);

    assert_in_range_u32(
        elapsed_mins,
        50,
        70,
        "45s real time should advance ~60 in-game minutes (18-min day)",
    );
}

#[test]
fn f16_world_clock_cycles_dawn_day_dusk_and_night_phases() {
    let mut session = new_started_driver("vanguard");
    for (hour, expected_phase) in [(6_u8, "Dawn"), (12, "Day"), (19, "Dusk"), (23, "Night")] {
        session.advance_to_hour(hour);
        assert_eq!(
            session.world_clock().phase,
            expected_phase,
            "hour {hour:02}:00 must report phase '{expected_phase}'"
        );
    }
}

#[test]
fn f16_midnight_rollover_increments_day_counter() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(23);
    session.advance_game_hours(0.5);
    session.step_ticks(2);
    let day0 = session.world_clock().day;

    session.advance_game_hours(1.0);
    session.step_ticks(4);
    let after = session.world_clock();
    assert_eq!(after.day, day0 + 1);
    assert_eq!(after.hour, 0);
}

#[test]
fn f16_nighttime_spawns_nocturnal_shadow_stalker_or_wraith() {
    let mut session = new_started_seeded_driver("vanguard", 160);
    session.advance_to_hour(23);
    session.step_ticks(60);

    let found_nocturnal = session
        .find_nearest_enemy(Some("shadow_stalker"), 6.0)
        .or_else(|_| session.find_nearest_enemy(Some("wraith"), 6.0));
    assert!(
        found_nocturnal.is_ok(),
        "expected alive shadow_stalker or wraith at 23:00 night, err={:?}",
        found_nocturnal.err()
    );
}

#[test]
fn f16_secret_night_npc_vesper_appears_only_at_night() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(12);
    session.step_ticks(10);
    let day_vesper = session.npc_snapshot("vesper_nightbroker");
    assert!(
        day_vesper.as_ref().map(|n| !n.visible).unwrap_or(true),
        "vesper_nightbroker must not appear at midday: {day_vesper:?}"
    );

    session.advance_to_hour(23);
    session.step_ticks(10);
    let night_vesper = session
        .npc_snapshot("vesper_nightbroker")
        .expect("vesper_nightbroker must appear at 23:00 night");
    assert!(night_vesper.alive && night_vesper.visible);
}

// F17: Hour-Based Daily NPC Schedules (5 tests)

#[test]
fn f17_npcs_ron_defines_town_npcs_with_four_schedule_slots() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "npcs"]);
    assert!(check_passed(&report, "ron_npcs_schedules"));
}

#[test]
fn f17_npc_wakes_and_commutes_during_06_to_08() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(7);
    session.step_ticks(30);
    let npc = session
        .npc_snapshot("merchant_tomas")
        .expect("merchant_tomas must exist at 07:00");
    assert_eq!(npc.activity, "WakeAndCommute");
    assert!(!npc.shop_open);
}

#[test]
fn f17_npc_trades_with_shop_open_during_08_to_18() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(11);
    session.step_ticks(30);
    let npc = session
        .npc_snapshot("merchant_tomas")
        .expect("merchant_tomas must exist at 11:00");
    assert_eq!(npc.activity, "WorkOrPatrol");
    assert!(npc.shop_open);
}

#[test]
fn f17_npc_relaxes_at_tavern_during_18_to_22() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(11);
    session.step_ticks(30);
    let market_pos = session
        .npc_snapshot("merchant_tomas")
        .expect("merchant_tomas at market")
        .pos;

    session.advance_to_hour(20);
    session.step_ticks(30);
    let tavern = session
        .npc_snapshot("merchant_tomas")
        .expect("merchant_tomas at tavern");
    assert_eq!(tavern.activity, "Tavern");
    assert!(!tavern.shop_open);
    assert!(
        distance_2d(market_pos, tavern.pos) > 4.0,
        "merchant should relocate from market {market_pos:?} to tavern {:?}",
        tavern.pos
    );
}

#[test]
fn f17_npc_sleeps_at_home_during_22_to_06_with_shop_closed() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(11);
    session.step_ticks(30);
    let market_pos = session
        .npc_snapshot("merchant_tomas")
        .expect("merchant_tomas at market")
        .pos;

    session.advance_to_hour(1);
    session.step_ticks(30);
    let sleeping = session
        .npc_snapshot("merchant_tomas")
        .expect("merchant_tomas sleeping");
    assert_eq!(sleeping.activity, "SleepAtHome");
    assert!(!sleeping.shop_open);
    assert!(distance_2d(market_pos, sleeping.pos) > 4.0);
}

// F18: Dynamic Weather Cycle & Living Faction Ecosystem (5 tests)

#[test]
fn f18_weather_initializes_to_valid_prd_state() {
    let session = new_started_seeded_driver("arcanist", 42);
    let weather = session.weather();
    assert!(
        ["Clear", "Cloudy", "Rain", "Fog"].contains(&weather.as_str()),
        "unexpected weather state: '{weather}'"
    );
}

#[test]
fn f18_weather_shifts_organically_over_game_hours() {
    let mut session = new_started_seeded_driver("arcanist", 42);
    let mut observed = HashSet::new();
    observed.insert(session.weather());
    for _ in 0..36 {
        session.advance_game_hours(2.0);
        session.step_ticks(6);
        let w = session.weather();
        assert!(["Clear", "Cloudy", "Rain", "Fog"].contains(&w.as_str()));
        observed.insert(w);
    }
    assert!(
        observed.len() >= 2,
        "expected >= 2 distinct organic weather states over 72h, saw {observed:?}"
    );
}

#[test]
fn f18_rain_weather_activates_rain_ambient_audio() {
    let mut session = new_started_seeded_driver("arcanist", 42);
    session
        .advance_until_weather("Rain", 120)
        .expect("weather must organically transition to Rain");
    assert_eq!(session.weather(), "Rain");
    let ambience = session
        .audio_state()
        .active_ambience
        .unwrap_or_default()
        .to_ascii_lowercase();
    assert!(
        ambience.contains("rain"),
        "expected rain ambient audio during Rain weather, got '{ambience}'"
    );
}

#[test]
fn f18_arcanist_lightning_deals_boosted_damage_in_rain() {
    let mut clear_run = new_started_seeded_driver("arcanist", 42);
    clear_run
        .advance_until_weather("Clear", 120)
        .expect("must reach Clear weather");
    let g_clear = clear_run
        .walk_to_nearest_enemy(Some("goblin"), 64.0, 12.0)
        .expect("clear run must locate goblin");
    let lightning_slot = clear_run.find_skill_slot("lightning").unwrap_or(2);
    let c_nums0 = clear_run.recent_damage_numbers().len();
    clear_run.use_hotbar_skill(lightning_slot);
    clear_run.step_seconds(0.4);
    let dmg_clear = clear_run
        .recent_damage_numbers()
        .get(c_nums0)
        .copied()
        .unwrap_or_else(|| {
            g_clear.hp.saturating_sub(
                clear_run
                    .nearby_enemies()
                    .into_iter()
                    .find(|e| e.id == g_clear.id)
                    .map(|e| e.hp)
                    .unwrap_or(g_clear.hp),
            )
        });
    assert!(dmg_clear > 0, "Clear Lightning spell must deal damage");

    let mut rain_run = new_started_seeded_driver("arcanist", 42);
    rain_run
        .advance_until_weather("Rain", 120)
        .expect("must reach Rain weather");
    let g_rain = rain_run
        .walk_to_nearest_enemy(Some("goblin"), 64.0, 12.0)
        .expect("rain run must locate goblin");
    let r_nums0 = rain_run.recent_damage_numbers().len();
    rain_run.use_hotbar_skill(lightning_slot);
    rain_run.step_seconds(0.4);
    let dmg_rain = rain_run
        .recent_damage_numbers()
        .get(r_nums0)
        .copied()
        .unwrap_or_else(|| {
            g_rain.hp.saturating_sub(
                rain_run
                    .nearby_enemies()
                    .into_iter()
                    .find(|e| e.id == g_rain.id)
                    .map(|e| e.hp)
                    .unwrap_or(g_rain.hp),
            )
        });

    let min_expected = ((dmg_clear as f32) * 1.25).floor() as u32;
    assert!(
        dmg_rain > dmg_clear && dmg_rain >= min_expected,
        "Lightning in Rain ({dmg_rain}) must receive +35% boost over Clear ({dmg_clear})"
    );
}

#[test]
fn f18_bandits_and_guards_engage_in_autonomous_faction_skirmishes() {
    let mut session = new_started_seeded_driver("vanguard", 180);
    session.advance_to_hour(11);
    let rep0 = session.region_reputation("Oakhaven");

    for step in 0..40 {
        if session.faction_skirmish_count() >= 1 {
            break;
        }
        let dir_x = if step < 20 { 1.0 } else { -1.0 };
        session.set_move_input(dir_x, 0.0);
        session.step_seconds(0.5);
    }
    session.set_move_input(0.0, 0.0);

    assert!(
        session.faction_skirmish_count() >= 1,
        "autonomous bandit vs guard skirmish must occur along Oakhaven-Ashwood patrol road"
    );
    assert_eq!(
        session.region_reputation("Oakhaven"),
        rep0,
        "observing faction skirmish must not penalize player reputation"
    );
}

// F19: Regional & Faction Reputation ([-100, +100]) (5 tests)

#[test]
fn f19_regions_ron_defines_world_regions_and_bounds() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "regions"]);
    assert!(check_passed(&report, "ron_regions_defined"));
}

#[test]
fn f19_millers_cellar_completion_increases_oakhaven_reputation_by_10() {
    let mut session = new_started_seeded_driver("vanguard", 191);
    assert_eq!(session.region_reputation("Oakhaven"), 0);
    session
        .complete_millers_cellar()
        .expect("completing sq_millers_cellar must succeed");
    assert_eq!(session.region_reputation("Oakhaven"), 10);
}

#[test]
fn f19_positive_reputation_applies_merchant_buy_discount() {
    let mut session = new_started_seeded_driver("vanguard", 192);
    let shop0 = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("merchant_tomas must open during business hours");
    let target_item = shop0
        .items
        .iter()
        .find(|i| i.effective_buy_price >= 50)
        .expect("merchant must stock an item with buy price >= 50")
        .clone();
    let base_buy = artifacts::read_item_base_buy(&target_item.item_id)
        .unwrap_or(target_item.effective_buy_price);

    session
        .complete_millers_cellar()
        .expect("completing sq_millers_cellar increases Oakhaven rep to 10");
    let rep = session.region_reputation("Oakhaven");
    assert!(rep >= 10);

    let shop1 = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("merchant_tomas must reopen");
    let discounted = shop1
        .items
        .iter()
        .find(|i| i.item_id == target_item.item_id)
        .expect("target item must remain listed");
    assert_eq!(
        discounted.effective_buy_price,
        expect_buy_price(base_buy, rep)
    );
    assert!(discounted.effective_buy_price < target_item.effective_buy_price);
}

#[test]
fn f19_high_reputation_50_unlocks_exclusive_regional_quest() {
    let mut session = new_started_seeded_driver("vanguard", 193);
    let rep = session
        .raise_oakhaven_rep_to(50)
        .expect("Oakhaven reputation must reach >= 50 through quests/dialogue");
    assert!(rep >= 50);

    session
        .walk_to_npc("captain_aldric", 8.0)
        .expect("captain_aldric must be reachable");
    let dlg = session
        .start_dialogue("captain_aldric")
        .expect("starting exclusive quest dialogue must succeed");
    let accept = dlg
        .options
        .iter()
        .find(|o| o.available)
        .expect("high-reputation exclusive quest option must be available");
    session
        .choose_dialogue_option(accept.index)
        .expect("accepting exclusive quest must succeed");
    session.step_ticks(2);

    let exclusive = session
        .quest_status("sq_oakhaven_oath")
        .or_else(|| session.quest_status("sq_exclusive_oakhaven"))
        .or_else(|| session.quest_status("sq_oakhaven_champion"))
        .expect("exclusive high-reputation Oakhaven quest must become tracked");
    assert_eq!(exclusive.status, "Active");
}

#[test]
fn f19_severe_negative_reputation_minus_50_makes_guards_hostile() {
    let mut session = new_started_seeded_driver("vanguard", 194);
    let rep = session
        .lower_oakhaven_rep_to(-50)
        .expect("Oakhaven reputation must drop to <= -50");
    assert!(rep <= -50);

    let guard_hostile = session
        .npc_snapshot("captain_aldric")
        .map(|n| n.hostile_to_player)
        .unwrap_or(false)
        || session
            .nearby_enemies()
            .iter()
            .any(|e| e.archetype == "town_guard" && e.alive);
    assert!(
        guard_hostile,
        "regional town guards must turn hostile at Oakhaven rep {rep} <= -50"
    );
}

// F20: Multi-Candidate Companion Recruitment & Roster (5 tests)

#[test]
fn f20_companions_ron_defines_multiple_recruitable_candidates() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "companions"]);
    assert!(check_passed(&report, "ron_companions_min_2"));
}

#[test]
fn f20_recruit_first_companion_sets_active_field_companion() {
    let mut session = new_started_driver("vanguard");
    assert!(session.active_companion().is_none());
    session
        .recruit_companion("ser_kaelen")
        .expect("recruiting ser_kaelen must succeed");
    session.step_ticks(2);
    let active = session
        .active_companion()
        .expect("ser_kaelen must become active companion");
    assert_eq!(active.companion_id, "ser_kaelen");
    assert!(session.benched_companions().is_empty());
}

#[test]
fn f20_recruiting_second_companion_caps_active_at_1_and_benches_first() {
    let mut session = new_started_driver("vanguard");
    session
        .recruit_companion("ser_kaelen")
        .expect("recruiting ser_kaelen must succeed");
    session
        .recruit_companion("lyra_ashvale")
        .expect("recruiting lyra_ashvale must succeed");
    session.step_ticks(2);

    let active = session
        .active_companion()
        .expect("exactly 1 companion must be active");
    assert_eq!(active.companion_id, "lyra_ashvale");
    let benched = session.benched_companions();
    assert_eq!(benched.len(), 1);
    assert_eq!(benched[0].companion_id, "ser_kaelen");
}

#[test]
fn f20_swap_active_companion_exchanges_field_and_camp_roster() {
    let mut session = new_started_driver("vanguard");
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .recruit_companion("lyra_ashvale")
        .expect("recruit lyra_ashvale");
    session
        .swap_active_companion("ser_kaelen")
        .expect("swapping ser_kaelen to active must succeed");
    session.step_ticks(2);

    let active = session
        .active_companion()
        .expect("ser_kaelen must now be active");
    assert_eq!(active.companion_id, "ser_kaelen");
    let benched = session.benched_companions();
    assert_eq!(benched.len(), 1);
    assert_eq!(benched[0].companion_id, "lyra_ashvale");
}

#[test]
fn f20_swapping_companion_preserves_xp_level_loyalty_and_gear() {
    let mut session = new_started_seeded_driver("vanguard", 205);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    let _ = session.defeat_enemy(Some("goblin"), 15.0);
    if let Some(weapon) = session
        .inventory_items()
        .into_iter()
        .find(|i| i.kind.eq_ignore_ascii_case("weapon"))
    {
        let _ = session.equip_companion_item("weapon", &weapon.item_id);
    }
    let before = session
        .active_companion()
        .expect("ser_kaelen snapshot before swap");

    session
        .recruit_companion("lyra_ashvale")
        .expect("recruit lyra_ashvale benches ser_kaelen");
    session
        .swap_active_companion("ser_kaelen")
        .expect("swap ser_kaelen back");
    let after = session
        .active_companion()
        .expect("ser_kaelen snapshot after swap");

    assert_eq!(after.level, before.level);
    assert_eq!(after.xp, before.xp);
    assert_eq!(after.loyalty, before.loyalty);
    assert_eq!(after.equipment, before.equipment);
}

// F21: Companion State Machine AI (4 Tactical Stances) (5 tests)

#[test]
fn f21_follow_and_assist_follows_player_and_assists_target() {
    let mut session = new_started_seeded_driver("vanguard", 211);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .set_companion_stance("follow_assist")
        .expect("set follow_assist stance");

    session.set_move_input(1.0, 0.0);
    session.step_seconds(1.5);
    session.set_move_input(0.0, 0.0);
    session.step_seconds(1.5);
    let comp_followed = session
        .active_companion()
        .expect("active companion must follow");
    assert!(
        distance_2d(session.player_snapshot().pos, comp_followed.pos) < 120.0,
        "companion failed to follow player within leash"
    );

    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("must approach goblin");
    session.trigger_attack();
    session.step_seconds(0.15);
    let hp_after_player = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert!(
        hp_after_player > 0 && hp_after_player < goblin.hp,
        "initial player strike should wound goblin ({} -> {}) so companion can assist",
        goblin.hp,
        hp_after_player
    );
    session.step_seconds(2.5);
    let hp_after_assist = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert!(
        hp_after_assist < hp_after_player,
        "companion in follow_assist must damage engaged target ({hp_after_player} -> {hp_after_assist})"
    );
}

#[test]
fn f21_aggressive_stance_autonomously_engages_nearest_enemy() {
    let mut session = new_started_seeded_driver("vanguard", 212);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .set_companion_stance("aggressive")
        .expect("set aggressive stance");

    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 72.0, 12.0)
        .expect("move within detection radius of goblin");
    session.step_seconds(3.5);
    let hp_after = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == goblin.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    assert!(
        hp_after < goblin.max_hp,
        "aggressive companion must autonomously engage enemy without player attacking"
    );
}

#[test]
fn f21_defensive_stance_protects_and_heals_wounded_player() {
    let mut session = new_started_seeded_driver("vanguard", 213);
    session
        .recruit_companion("lyra_ashvale")
        .expect("recruit lyra_ashvale");
    session
        .set_companion_stance("defensive")
        .expect("set defensive stance");

    let goblin = session
        .walk_to_nearest_enemy(Some("goblin"), 18.0, 12.0)
        .expect("approach goblin to take damage");
    session
        .wait_for_enemy_telegraph(&goblin.id, 6.0)
        .expect("goblin must telegraph");
    session.step_seconds(0.85);
    let damaged_hp = session.player_snapshot().hp;
    assert!(damaged_hp < session.player_snapshot().max_hp);

    session.step_seconds(3.0);
    assert!(
        session.player_snapshot().hp > damaged_hp,
        "defensive lyra_ashvale must heal wounded player"
    );
}

#[test]
fn f21_hold_position_keeps_companion_stationary() {
    let mut session = new_started_driver("vanguard");
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .set_companion_stance("hold_position")
        .expect("set hold_position stance");
    session.step_ticks(4);
    let pos0 = session.active_companion().expect("companion present").pos;

    session.set_move_input(1.0, 0.0);
    session.step_seconds(2.0);
    session.set_move_input(0.0, 0.0);
    let pos1 = session.active_companion().expect("companion present").pos;
    assert!(
        distance_2d(pos0, pos1) < 2.0,
        "hold_position companion moved from {pos0:?} to {pos1:?}"
    );
}

#[test]
fn f21_cycling_all_four_tactical_stances_updates_companion_state() {
    let mut session = new_started_driver("vanguard");
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    for stance in ["follow_assist", "aggressive", "defensive", "hold_position"] {
        session
            .set_companion_stance(stance)
            .unwrap_or_else(|err| panic!("set_companion_stance({stance}) failed: {err}"));
        session.step_ticks(2);
        let active = session.active_companion().expect("companion active");
        assert!(
            active
                .stance
                .to_ascii_lowercase()
                .replace('_', "")
                .contains(&stance.replace('_', "")),
            "expected stance '{stance}', got '{}'",
            active.stance
        );
    }
}

// F22: Companion Progression, 4 Gear Slots, Loyalty & Knocked Out (5 tests)

#[test]
fn f22_companion_shares_xp_and_levels_up() {
    let mut session = new_started_seeded_driver("vanguard", 221);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    let before = session.active_companion().expect("ser_kaelen active");
    session
        .defeat_enemy(Some("goblin"), 20.0)
        .expect("defeat goblin with active companion");
    let after = session.active_companion().expect("ser_kaelen active");
    assert!(
        after.xp > before.xp || after.level > before.level,
        "companion must share XP on enemy defeat"
    );
}

#[test]
fn f22_companion_equips_all_four_gear_slots() {
    let mut session = new_started_seeded_driver("vanguard", 222);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .acquire_gold_and_materials_for_upgrade(400)
        .expect("earn gold to acquire companion gear");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant_tomas");
    for item in &shop.items {
        if session.player_snapshot().gold >= item.effective_buy_price {
            let _ = session.buy_item("merchant_tomas", &item.item_id);
        }
    }

    let inv = session.inventory_items();
    for (slot, kind_match) in [
        ("weapon", "weapon"),
        ("armor", "armor"),
        ("offhand", "shield"),
        ("accessory", "accessory"),
    ] {
        let candidate = inv
            .iter()
            .find(|i| {
                let k = i.kind.to_ascii_lowercase();
                k.contains(kind_match) || (slot == "offhand" && k.contains("offhand"))
            })
            .unwrap_or_else(|| panic!("expected a '{slot}' item in inventory for companion"));
        session
            .equip_companion_item(slot, &candidate.item_id)
            .unwrap_or_else(|err| panic!("equip_companion_item({slot}) failed: {err}"));
    }

    let eq = session.active_companion().expect("companion").equipment;
    assert!(eq.weapon.is_some());
    assert!(eq.armor.is_some());
    assert!(eq.offhand.is_some());
    assert!(eq.accessory.is_some());
}

#[test]
fn f22_companion_loyalty_increases_and_unlocks_personal_quest() {
    let mut session = new_started_seeded_driver("vanguard", 223);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    let loyalty0 = session.active_companion().expect("ser_kaelen").loyalty;

    let _ = session.complete_millers_cellar();
    for _ in 0..8 {
        if session
            .active_companion()
            .map(|c| c.personal_quest_unlocked)
            .unwrap_or(false)
        {
            break;
        }
        let _ = session.defeat_enemy(None, 12.0);
        if let Ok(dlg) = session.start_dialogue("ser_kaelen")
            && let Some(opt) = dlg.options.iter().find(|o| o.available)
        {
            let _ = session.choose_dialogue_option(opt.index);
        }
    }

    let after = session.active_companion().expect("ser_kaelen");
    assert!(after.loyalty > loyalty0 && after.loyalty <= 100);
    assert!(
        after.loyalty >= 50 && after.personal_quest_unlocked,
        "loyalty {} must reach >= 50 and unlock personal quest",
        after.loyalty
    );
}

#[test]
fn f22_companion_at_zero_hp_enters_knocked_out_no_permadeath() {
    let mut session = new_started_seeded_driver("vanguard", 224);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .set_companion_stance("aggressive")
        .expect("set aggressive stance");
    session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt for strong enemies");

    for _ in 0..160 {
        if let Some(c) = session.active_companion()
            && c.knocked_out
        {
            break;
        }
        session.step_seconds(0.25);
    }

    let comp = session
        .active_companion()
        .expect("knocked out companion must NOT be deleted (no permadeath)");
    assert_eq!(comp.hp, 0);
    assert!(comp.knocked_out);
}

#[test]
fn f22_knocked_out_companion_revives_via_potion_or_combat_end() {
    let mut session = new_started_seeded_driver("vanguard", 225);
    session
        .recruit_companion("ser_kaelen")
        .expect("recruit ser_kaelen");
    session
        .set_companion_stance("aggressive")
        .expect("set aggressive stance");
    session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt");

    for _ in 0..160 {
        if session
            .active_companion()
            .map(|c| c.knocked_out)
            .unwrap_or(false)
        {
            break;
        }
        session.step_seconds(0.25);
    }
    assert!(
        session.active_companion().expect("companion").knocked_out,
        "companion must reach knocked_out before revival test"
    );

    session
        .revive_companion_with_potion()
        .expect("revive_companion_with_potion must revive knocked out companion");
    session.step_ticks(2);
    let revived = session.active_companion().expect("companion");
    assert!(!revived.knocked_out);
    assert!(revived.hp > 0);
}

// F23: Branching Dialogue Runner & Quest Tracker (6 tests)

#[test]
fn f23_quests_ron_matches_prd_millers_cellar_and_main_plus_3_side() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "quests"]);
    assert!(check_passed(&report, "quests_sq_millers_cellar_prd_4_3"));
    assert!(check_passed(&report, "quests_main_and_side_counts"));
}

#[test]
fn f23_dialogues_ron_defines_branching_and_int_ge_4_check() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "dialogues"]);
    assert!(check_passed(
        &report,
        "ron_dialogues_branching_and_int_check"
    ));
}

#[test]
fn f23_dialogue_accepts_quest_from_not_started_to_active() {
    let mut session = new_started_driver("vanguard");
    let before = session
        .quest_status("sq_millers_cellar")
        .expect("sq_millers_cellar must exist in quest tracker");
    assert_eq!(before.status, "NotStarted");

    session.advance_to_hour(10);
    session
        .walk_to_npc("miller_bram", 8.0)
        .expect("miller_bram must be reachable");
    let dlg = session
        .start_dialogue("miller_bram")
        .expect("dialogue with miller_bram must open");
    let accept = dlg
        .options
        .iter()
        .find(|o| o.available)
        .expect("accept option must be available");
    session
        .choose_dialogue_option(accept.index)
        .expect("choosing accept option must succeed");
    session.step_ticks(2);

    let after = session
        .quest_status("sq_millers_cellar")
        .expect("quest tracked");
    assert_eq!(after.status, "Active");
}

#[test]
fn f23_millers_cellar_tracks_6_kills_and_awards_prd_rewards() {
    let mut session = new_started_seeded_driver("vanguard", 234);
    let p0 = session.player_snapshot();
    let rep0 = session.region_reputation("Oakhaven");

    session
        .complete_millers_cellar()
        .expect("sq_millers_cellar full flow must succeed");
    let quest = session
        .quest_status("sq_millers_cellar")
        .expect("sq_millers_cellar snapshot");
    assert_eq!(quest.status, "Completed");
    assert_eq!(quest.objectives_completed, quest.objectives_total);

    let p1 = session.player_snapshot();
    assert!(p1.gold >= p0.gold + 95, "must award 95 gold");
    assert_eq!(session.region_reputation("Oakhaven"), rep0 + 10);
    assert!(
        p1.level > p0.level || p1.xp >= p0.xp + 180,
        "must award >= 180 XP"
    );
}

#[test]
fn f23_int_ge_4_dialogue_check_succeeds_peaceful_negotiation() {
    let mut session = new_started_driver("arcanist");
    assert!(
        session.player_snapshot().attributes.int_val >= 4,
        "arcanist must start with INT >= 4 for peaceful negotiation"
    );
    session.advance_to_hour(10);

    let mut resolved_peacefully = false;
    for npc_id in [
        "captain_aldric",
        "miller_bram",
        "vesper_nightbroker",
        "innkeeper_mara",
    ] {
        if npc_id == "vesper_nightbroker" {
            session.advance_to_hour(23);
        }
        let Ok(dlg) = session.start_dialogue(npc_id) else {
            continue;
        };
        if let Some(int_opt) = dlg.options.iter().find(|o| {
            o.available
                && o.requirement_hint
                    .as_deref()
                    .map(|h| h.to_ascii_lowercase().contains("int"))
                    .unwrap_or(false)
        }) {
            let next = session
                .choose_dialogue_option(int_opt.index)
                .expect("INT >= 4 dialogue branch must succeed");
            assert!(!next.text.is_empty());
            resolved_peacefully = true;
            break;
        }
    }
    assert!(
        resolved_peacefully,
        "expected an enabled Intelligence >= 4 negotiation dialogue branch for arcanist"
    );
}

#[test]
fn f23_quest_transitions_to_failed_status_on_failure_branch() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(10);
    session
        .walk_to_npc("miller_bram", 8.0)
        .expect("miller_bram reachable");
    let dlg = session
        .start_dialogue("miller_bram")
        .expect("start dialogue");
    let fail_opt = dlg
        .options
        .iter()
        .find(|o| {
            let t = o.text.to_ascii_lowercase();
            o.available && (t.contains("refuse") || t.contains("betray") || t.contains("abandon"))
        })
        .expect("expected a failure/refusal dialogue branch");
    session
        .choose_dialogue_option(fail_opt.index)
        .expect("choosing failure branch must succeed");
    session.step_ticks(2);

    let quest = session
        .quest_status("sq_millers_cellar")
        .expect("quest status must remain inspectable");
    assert_eq!(quest.status, "Failed");
}

// F24: Handcrafted Story Dungeon (sunken_crypt.ldtk) (6 tests)

#[test]
fn f24_sunken_crypt_ldtk_has_secret_door_lever_traps_lore_and_boss() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "dungeon"]);
    assert!(check_passed(&report, "ldtk_sunken_crypt"));

    let crypt_path = paths::maps_dir().join("dungeons").join("sunken_crypt.ldtk");
    let entities: Vec<String> = artifacts::find_ldtk_entity_identifiers(&crypt_path)
        .expect("sunken_crypt.ldtk entities must parse")
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    for required_keyword in ["secret", "lever", "trap", "lore", "chest", "boss"] {
        assert!(
            entities.iter().any(|e| e.contains(required_keyword)),
            "sunken_crypt.ldtk missing entity marker matching '{required_keyword}' (found {entities:?})"
        );
    }
}

#[test]
fn f24_enter_and_exit_handcrafted_dungeon_transitions_cleanly() {
    let mut session = new_started_driver("vanguard");
    let snap = session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("entering sunken_crypt must succeed");
    assert_eq!(snap.dungeon_id, "sunken_crypt");
    assert!(!snap.is_procedural);

    session
        .exit_dungeon()
        .expect("exiting sunken_crypt must restore overworld cleanly");
    session.step_ticks(4);
    assert!((1..=9).contains(&session.active_chunk_count()));
}

#[test]
fn f24_pull_dungeon_lever_unlocks_secret_door() {
    let mut session = new_started_driver("vanguard");
    let snap = session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt");
    assert_eq!(snap.secret_doors_unlocked, 0);
    let lever_id = snap
        .lever_ids
        .first()
        .cloned()
        .unwrap_or_else(|| "crypt_lever_1".to_string());

    session
        .pull_dungeon_lever(&lever_id)
        .unwrap_or_else(|err| panic!("pull_dungeon_lever({lever_id}) failed: {err}"));
    session.step_ticks(4);

    // Re-enter to verify persistent handcrafted dungeon snapshot records unlocked secret door.
    session
        .exit_dungeon()
        .expect("exit sunken_crypt after lever pull");
    let updated = session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("re-enter sunken_crypt to inspect unlocked secret door");
    assert!(
        updated.secret_doors_unlocked >= 1,
        "pulling lever '{lever_id}' must unlock at least 1 secret door persistently"
    );
}

#[test]
fn f24_inspect_lore_note_returns_clean_in_world_lore() {
    let mut session = new_started_driver("vanguard");
    let snap = session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt");
    let note_id = snap
        .lore_note_ids
        .first()
        .cloned()
        .unwrap_or_else(|| "crypt_note_1".to_string());
    let text = session
        .inspect_lore_note(&note_id)
        .unwrap_or_else(|err| panic!("inspect_lore_note({note_id}) failed: {err}"));
    assert!(text.len() >= 20, "lore note too short: '{text}'");
    assert!(
        !text.contains('\u{2014}'),
        "lore note must contain zero em dashes"
    );
    assert!(!text.contains("TODO") && !text.to_ascii_lowercase().contains("lorem"));
}

#[test]
fn f24_traps_damage_player_and_shadowblade_detects_them() {
    let mut sb = new_started_driver("shadowblade");
    let sb_snap = sb
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("shadowblade enters sunken_crypt");
    assert!(
        sb_snap.traps_detected >= 1,
        "shadowblade passive must detect traps in sunken_crypt"
    );

    let mut van = new_started_driver("vanguard");
    let van_snap = van
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("vanguard enters sunken_crypt");
    let trap_pos = van_snap
        .trap_positions
        .first()
        .copied()
        .expect("sunken_crypt must expose armed trap position");
    let hp0 = van.player_snapshot().hp;
    van.walk_toward(trap_pos, 4.0, 10.0);
    van.step_seconds(0.5);
    assert!(
        van.player_snapshot().hp < hp0,
        "walking onto armed dungeon trap must damage vanguard"
    );
}

#[test]
fn f24_multi_phase_boss_transitions_phase_and_drops_rare_or_epic_loot() {
    let mut session = new_started_seeded_driver("vanguard", 246);
    let _ = session.level_up_to(3);
    session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt");
    let boss = session
        .walk_to_nearest_enemy(Some("crypt_warden_boss"), 22.0, 15.0)
        .expect("must reach crypt_warden_boss");

    let mut saw_phase_2 = false;
    let inv_before = session.inventory_items();
    for _ in 0..160 {
        let maybe = session
            .nearby_enemies()
            .into_iter()
            .find(|e| e.id == boss.id);
        let Some(cur) = maybe else {
            break;
        };
        if cur.boss_phase >= 2 {
            saw_phase_2 = true;
        }
        if !cur.alive || cur.hp == 0 {
            break;
        }
        if session.player_snapshot().hp < session.player_snapshot().max_hp / 2
            && let Some(pot) = session.find_consumable_slot("health_potion")
        {
            session.use_hotbar_consumable(pot);
        }
        session.walk_toward(cur.pos, 20.0, 0.3);
        session.trigger_attack();
        session.step_seconds(0.25);
    }

    assert!(
        saw_phase_2,
        "crypt_warden_boss must transition to boss_phase >= 2"
    );
    let inv_after = session.inventory_items();
    let got_rare_or_epic = inv_after.iter().any(|item| {
        (item.rarity.eq_ignore_ascii_case("rare") || item.rarity.eq_ignore_ascii_case("epic"))
            && !inv_before
                .iter()
                .any(|b| b.item_id == item.item_id && b.quantity >= item.quantity)
    });
    assert!(
        got_rare_or_epic,
        "defeating crypt_warden_boss must award Rare or Epic loot"
    );
}

// F25: Procedural Dungeon (Endless Catacombs / Rift) (5 tests)

#[test]
fn f25_procedural_dungeon_generates_bfs_connected_rooms_and_exit() {
    let mut session = new_started_driver("vanguard");
    let snap = session
        .enter_procedural_dungeon(1001)
        .expect("enter procedural dungeon seed 1001");
    assert!(snap.is_procedural);
    assert!(snap.room_count >= 4);
    assert!(snap.connected_entry_to_boss);
    assert!(snap.enemy_count >= 1);
}

#[test]
fn f25_different_seeds_generate_distinct_dungeon_layouts() {
    let mut session = new_started_driver("vanguard");
    let snap_a = session
        .enter_procedural_dungeon(1001)
        .expect("enter seed 1001");
    session.exit_dungeon().expect("exit seed 1001");
    let snap_b = session
        .enter_procedural_dungeon(2002)
        .expect("enter seed 2002");
    assert_ne!(
        snap_a.layout_hash, snap_b.layout_hash,
        "distinct seeds must regenerate distinct procedural dungeon layouts"
    );
}

#[test]
fn f25_same_seed_produces_deterministic_procedural_layout() {
    let mut a = new_started_driver("vanguard");
    let snap_a = a.enter_procedural_dungeon(7777).expect("seed 7777 run A");

    let mut b = new_started_driver("vanguard");
    let snap_b = b.enter_procedural_dungeon(7777).expect("seed 7777 run B");

    assert_eq!(snap_a.layout_hash, snap_b.layout_hash);
    assert_eq!(snap_a.room_count, snap_b.room_count);
}

#[test]
fn f25_procedural_dungeon_scales_enemy_level_to_player_level() {
    let mut low = new_started_seeded_driver("vanguard", 254);
    let snap_l1 = low.enter_procedural_dungeon(4004).expect("L1 rift");
    let enemies_l1 = low.nearby_enemies();
    let avg_hp_l1: u32 = enemies_l1.iter().map(|e| e.max_hp).sum::<u32>()
        / u32::try_from(enemies_l1.len().max(1)).unwrap_or(1);

    let mut high = new_started_seeded_driver("vanguard", 254);
    high.level_up_to(3).expect("level player to >= 3");
    let snap_l3 = high.enter_procedural_dungeon(4004).expect("L3 rift");
    let enemies_l3 = high.nearby_enemies();
    let avg_hp_l3: u32 = enemies_l3.iter().map(|e| e.max_hp).sum::<u32>()
        / u32::try_from(enemies_l3.len().max(1)).unwrap_or(1);

    assert!(snap_l3.level_scale > snap_l1.level_scale);
    assert!(
        avg_hp_l3 > avg_hp_l1,
        "procedural enemy HP should scale with player level (L1={avg_hp_l1}, L3={avg_hp_l3})"
    );
}

#[test]
fn f25_exiting_procedural_dungeon_unloads_entities_and_returns_overworld() {
    let mut session = new_started_driver("vanguard");
    session
        .enter_procedural_dungeon(3003)
        .expect("enter procedural dungeon");
    session.exit_dungeon().expect("exit procedural dungeon");
    session.step_ticks(10);

    assert!((1..=9).contains(&session.active_chunk_count()));
    assert!(
        !session
            .nearby_enemies()
            .iter()
            .any(|e| e.archetype == "rift_lord"),
        "procedural dungeon entities must unload upon exit"
    );
}

// F26: 4-Tier Equipment Rarity & Loot System (5 tests)

#[test]
fn f26_items_ron_matches_exact_prd_sunforged_blade_schema() {
    let report =
        assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "sunforged-blade"]);
    assert!(check_passed(&report, "items_sunforged_blade_prd_4_3"));
}

#[test]
fn f26_items_ron_covers_all_four_rarity_tiers_with_spec_traits() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "rarities"]);
    assert!(check_passed(&report, "items_all_4_rarity_tiers"));
}

#[test]
fn f26_equip_stronger_weapon_updates_slot_and_increases_damage() {
    let mut session = new_started_seeded_driver("vanguard", 263);
    let _g = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("approach goblin");
    let n0 = session.recent_damage_numbers().len();
    session.trigger_attack();
    session.step_seconds(0.2);
    let dmg0 = *session
        .recent_damage_numbers()
        .get(n0)
        .expect("starter weapon must deal damage");

    session
        .acquire_gold_and_materials_for_upgrade(450)
        .expect("acquire gold for stronger weapon");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant");
    let stronger_id = shop
        .items
        .iter()
        .find(|i| i.item_id == "sunforged_blade" || i.effective_buy_price >= 150)
        .expect("merchant must carry stronger weapon")
        .item_id
        .clone();
    session
        .buy_item("merchant_tomas", &stronger_id)
        .expect("buy stronger weapon");
    session
        .equip_item(&stronger_id)
        .expect("equip stronger weapon");
    assert_eq!(
        session.equipped_items().weapon.as_deref(),
        Some(stronger_id.as_str())
    );

    let _g2 = session
        .walk_to_nearest_enemy(Some("goblin"), 20.0, 12.0)
        .expect("approach goblin with upgraded weapon");
    let n1 = session.recent_damage_numbers().len();
    session.trigger_attack();
    session.step_seconds(0.2);
    let dmg1 = *session
        .recent_damage_numbers()
        .get(n1)
        .expect("stronger weapon must deal damage");
    assert!(
        dmg1 > dmg0,
        "stronger weapon damage ({dmg1}) must exceed starter ({dmg0})"
    );
}

#[test]
fn f26_equip_armor_and_accessory_apply_stat_bonuses() {
    let mut session = new_started_seeded_driver("vanguard", 264);
    let baseline = session.player_snapshot();
    session
        .acquire_gold_and_materials_for_upgrade(300)
        .expect("earn gold for armor/accessory");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant");
    let gear = shop
        .items
        .iter()
        .find(|i| {
            i.item_id.contains("brigandine")
                || i.item_id.contains("armor")
                || i.item_id.contains("signet")
        })
        .expect("merchant must stock armor or accessory")
        .item_id
        .clone();
    session.buy_item("merchant_tomas", &gear).expect("buy gear");
    session.equip_item(&gear).expect("equip gear");

    let after = session.player_snapshot();
    let eq = session.equipped_items();
    assert!(
        eq.armor.as_deref() == Some(gear.as_str())
            || eq.accessory.as_deref() == Some(gear.as_str())
    );
    assert!(
        after.defense > baseline.defense
            || after.max_hp > baseline.max_hp
            || after.max_stamina > baseline.max_stamina
            || after.max_mana > baseline.max_mana,
        "equipping armor/accessory must increase defense or derived stat pools"
    );
}

#[test]
fn f26_rare_weapon_passive_bleed_or_lifesteal_procs_in_combat() {
    let mut session = new_started_seeded_driver("vanguard", 265);
    session
        .acquire_gold_and_materials_for_upgrade(500)
        .expect("earn gold for rare passive weapon");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant");
    let rare_weapon = shop
        .items
        .iter()
        .find(|i| {
            let id = i.item_id.to_ascii_lowercase();
            id.contains("bleed")
                || id.contains("lifesteal")
                || id.contains("vampir")
                || id.contains("serrated")
        })
        .expect("rare weapon with Bleed or Lifesteal passive must be available")
        .item_id
        .clone();
    session
        .buy_item("merchant_tomas", &rare_weapon)
        .expect("buy rare weapon");
    session.equip_item(&rare_weapon).expect("equip rare weapon");

    let enemy = session
        .walk_to_nearest_enemy(None, 20.0, 12.0)
        .expect("approach enemy");
    let events0 = session.last_combat_events().len();
    session.trigger_attack();
    session.step_seconds(0.15);
    let hp_on_hit = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == enemy.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    session.step_seconds(3.2);
    let hp_after_dot = session
        .nearby_enemies()
        .into_iter()
        .find(|e| e.id == enemy.id)
        .map(|e| e.hp)
        .unwrap_or(0);
    let passive_logged = session.last_combat_events()[events0..].iter().any(|e| {
        e.to_ascii_lowercase().contains("bleed") || e.to_ascii_lowercase().contains("lifesteal")
    });
    assert!(
        hp_after_dot < hp_on_hit || passive_logged,
        "Rare Bleed/Lifesteal passive must proc during combat"
    );
}

// F27: Dynamic Merchant Trading & 3-Day Restock (5 tests)

#[test]
fn f27_merchant_buy_deducts_gold_and_adds_item_to_inventory() {
    let mut session = new_started_seeded_driver("vanguard", 271);
    session
        .acquire_gold_and_materials_for_upgrade(100)
        .expect("ensure gold for purchase");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant_tomas");
    let item = shop
        .items
        .iter()
        .find(|i| i.effective_buy_price <= session.player_snapshot().gold && i.quantity >= 1)
        .expect("merchant must carry an affordable stocked item")
        .clone();
    let gold0 = session.player_snapshot().gold;
    let qty0 = session.item_quantity(&item.item_id);

    session
        .buy_item("merchant_tomas", &item.item_id)
        .expect("buy_item must succeed");
    assert_eq!(
        session.player_snapshot().gold,
        gold0 - item.effective_buy_price
    );
    assert_eq!(session.item_quantity(&item.item_id), qty0 + 1);
}

#[test]
fn f27_merchant_sell_adds_gold_within_40_to_60_percent_resale() {
    let mut session = new_started_seeded_driver("vanguard", 272);
    session
        .acquire_gold_and_materials_for_upgrade(100)
        .expect("ensure gold");
    let shop = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant_tomas");
    let item = shop
        .items
        .iter()
        .find(|i| i.effective_buy_price <= session.player_snapshot().gold)
        .expect("affordable item")
        .clone();
    session
        .buy_item("merchant_tomas", &item.item_id)
        .expect("buy item");

    let base_buy = artifacts::read_item_base_buy(&item.item_id).unwrap_or(item.effective_buy_price);
    let rep = session.region_reputation("Oakhaven");
    let cha = session.player_snapshot().attributes.cha_val;
    let gold0 = session.player_snapshot().gold;
    let qty0 = session.item_quantity(&item.item_id);

    session
        .sell_item("merchant_tomas", &item.item_id)
        .expect("sell_item must succeed");
    let delta = session.player_snapshot().gold.saturating_sub(gold0);
    assert_eq!(session.item_quantity(&item.item_id), qty0 - 1);
    assert_eq!(delta, expect_sell_price(base_buy, rep, cha));
    let min_resale = ((base_buy as f32) * 0.40).floor() as u32;
    let max_resale = ((base_buy as f32) * 0.60).ceil() as u32;
    assert_in_range_u32(
        delta,
        min_resale.max(1),
        max_resale.max(1),
        "40%-60% resale band",
    );
}

#[test]
fn f27_higher_charisma_improves_merchant_resale_price() {
    let mut session = new_started_seeded_driver("vanguard", 273);
    session.level_up_to(2).expect("level up for CHA points");
    let shop_low = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant at base CHA");
    let target = shop_low
        .items
        .iter()
        .find(|i| i.effective_buy_price >= 100)
        .expect("item with base_buy >= 100")
        .clone();
    let sell_low = target.effective_sell_price;

    session.allocate_attribute("cha").expect("allocate +1 CHA");
    session.allocate_attribute("cha").expect("allocate +2 CHA");
    let shop_high = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("reopen merchant at higher CHA");
    let sell_high = shop_high
        .items
        .iter()
        .find(|i| i.item_id == target.item_id)
        .expect("item still listed")
        .effective_sell_price;

    assert!(
        sell_high > sell_low,
        "allocating +2 CHA must improve resale price ({sell_low} -> {sell_high})"
    );
}

#[test]
fn f27_merchant_stock_refreshes_after_three_in_game_days() {
    let mut session = new_started_seeded_driver("vanguard", 274);
    session
        .acquire_gold_and_materials_for_upgrade(400)
        .expect("ensure gold");
    let shop0 = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant Day 1");
    let restock_day0 = shop0.last_restock_day;
    let target = shop0
        .items
        .iter()
        .find(|i| i.quantity >= 1 && i.effective_buy_price <= session.player_snapshot().gold)
        .expect("stocked affordable item")
        .clone();
    session
        .buy_item("merchant_tomas", &target.item_id)
        .expect("buy 1 unit");
    let shop_after_buy = session
        .interact_merchant("merchant_tomas")
        .expect("check reduced stock");
    let reduced_qty = shop_after_buy
        .items
        .iter()
        .find(|i| i.item_id == target.item_id)
        .map(|i| i.quantity)
        .unwrap_or(0);
    assert!(reduced_qty < target.quantity);

    session.advance_game_hours(72.0);
    session.step_ticks(6);
    let shop_restocked = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant after 3 days");
    let replenished_qty = shop_restocked
        .items
        .iter()
        .find(|i| i.item_id == target.item_id)
        .map(|i| i.quantity)
        .unwrap_or(0);
    assert!(shop_restocked.last_restock_day >= restock_day0 + 3);
    assert!(replenished_qty >= target.quantity);
}

#[test]
fn f27_merchant_transaction_and_stock_persist_across_save_load() {
    let mut session = new_started_seeded_driver("vanguard", 275);
    session
        .acquire_gold_and_materials_for_upgrade(200)
        .expect("ensure gold");
    let shop0 = session
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("open merchant");
    let target = shop0
        .items
        .iter()
        .find(|i| i.quantity >= 1 && i.effective_buy_price <= session.player_snapshot().gold)
        .expect("affordable item")
        .clone();
    session
        .buy_item("merchant_tomas", &target.item_id)
        .expect("buy item");
    let gold_saved = session.player_snapshot().gold;
    let qty_saved = session.item_quantity(&target.item_id);
    let shop_saved = session
        .interact_merchant("merchant_tomas")
        .expect("read shop");
    let stock_saved = shop_saved
        .items
        .iter()
        .find(|i| i.item_id == target.item_id)
        .map(|i| i.quantity)
        .unwrap_or(0);

    session.save_game("manual_1").expect("save manual_1");
    let mut reloaded = session.reopen_same_saves().expect("reopen");
    reloaded.load_game("manual_1").expect("load manual_1");
    assert_eq!(reloaded.player_snapshot().gold, gold_saved);
    assert_eq!(reloaded.item_quantity(&target.item_id), qty_saved);
    let shop_loaded = reloaded
        .open_merchant_during_business_hours("merchant_tomas")
        .expect("reopen merchant");
    let stock_loaded = shop_loaded
        .items
        .iter()
        .find(|i| i.item_id == target.item_id)
        .map(|i| i.quantity)
        .unwrap_or(0);
    assert_eq!(stock_loaded, stock_saved);
    assert_eq!(shop_loaded.last_restock_day, shop_saved.last_restock_day);
}

// F28: Blacksmith (Pandai Besi) Upgrades (+1..+5) & Crafting (5 tests)

#[test]
fn f28_recipes_ron_defines_upgrade_tiers_and_forging_recipes() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "recipes"]);
    assert!(check_passed(&report, "ron_recipes_upgrades_and_forging"));
}

#[test]
fn f28_blacksmith_upgrade_weapon_to_plus_1_boosts_damage() {
    let mut session = new_started_seeded_driver("vanguard", 282);
    session
        .acquire_gold_and_materials_for_upgrade(200)
        .expect("gather gold and materials");
    session.advance_to_hour(10);
    session
        .walk_to_npc("blacksmith_doran", 8.0)
        .expect("walk to blacksmith_doran");
    let eq0 = session.equipped_items();
    let weapon_id = eq0.weapon.clone().expect("vanguard has starter weapon");
    let base_dmg = eq0.weapon_damage;

    let tier = session
        .upgrade_weapon(&weapon_id)
        .expect("upgrade_weapon to +1 must succeed");
    assert_eq!(tier, 1);
    let eq1 = session.equipped_items();
    assert_eq!(eq1.weapon_upgrade_level, 1);
    assert_eq!(
        eq1.weapon_damage,
        expect_upgraded_weapon_damage(base_dmg, 1)
    );
}

#[test]
fn f28_blacksmith_upgrades_weapon_sequentially_to_plus_5() {
    let mut session = new_started_seeded_driver("vanguard", 283);
    session
        .acquire_gold_and_materials_for_upgrade(1500)
        .expect("gather resources for +1..+5 upgrades");
    session.advance_to_hour(10);
    session
        .walk_to_npc("blacksmith_doran", 8.0)
        .expect("walk to blacksmith_doran");
    let eq0 = session.equipped_items();
    let weapon_id = eq0.weapon.clone().expect("starter weapon");
    let base_dmg = eq0.weapon_damage;
    let mut prev_dmg = base_dmg;

    for expected_tier in 1_u8..=5 {
        let tier = session
            .upgrade_weapon(&weapon_id)
            .unwrap_or_else(|err| panic!("upgrade to +{expected_tier} failed: {err}"));
        assert_eq!(tier, expected_tier);
        let cur_dmg = session.equipped_items().weapon_damage;
        assert!(cur_dmg > prev_dmg);
        assert_eq!(
            cur_dmg,
            expect_upgraded_weapon_damage(base_dmg, expected_tier)
        );
        prev_dmg = cur_dmg;
    }
}

#[test]
fn f28_blacksmith_craft_recipe_consumes_materials_and_grants_item() {
    let (recipe_id, output_item) = artifacts::first_craftable_recipe_id()
        .expect("recipes.ron must define at least 1 craftable forging recipe");
    let mut session = new_started_seeded_driver("vanguard", 284);
    session
        .acquire_gold_and_materials_for_upgrade(300)
        .expect("gather crafting gold & materials");
    session.advance_to_hour(10);
    session
        .walk_to_npc("blacksmith_doran", 8.0)
        .expect("walk to blacksmith_doran");
    let qty0 = session.item_quantity(&output_item);

    session
        .craft_recipe(&recipe_id)
        .unwrap_or_else(|err| panic!("craft_recipe({recipe_id}) failed: {err}"));
    assert_eq!(session.item_quantity(&output_item), qty0 + 1);
}

#[test]
fn f28_upgraded_weapon_level_persists_across_save_and_load() {
    let mut session = new_started_seeded_driver("vanguard", 285);
    session
        .acquire_gold_and_materials_for_upgrade(500)
        .expect("gather upgrade resources");
    session.advance_to_hour(10);
    session
        .walk_to_npc("blacksmith_doran", 8.0)
        .expect("walk to blacksmith_doran");
    let weapon_id = session.equipped_items().weapon.expect("starter weapon");
    assert_eq!(session.upgrade_weapon(&weapon_id).expect("upgrade +1"), 1);
    assert_eq!(session.upgrade_weapon(&weapon_id).expect("upgrade +2"), 2);
    let dmg_plus_2 = session.equipped_items().weapon_damage;

    session.save_game("manual_2").expect("save manual_2");
    let mut reloaded = session.reopen_same_saves().expect("reopen");
    reloaded.load_game("manual_2").expect("load manual_2");
    let eq_loaded = reloaded.equipped_items();
    assert_eq!(eq_loaded.weapon_upgrade_level, 2);
    assert_eq!(eq_loaded.weapon_damage, dmg_plus_2);
}

// F29: Data-Driven RON Schemas & Referential Integrity (5 tests)

#[test]
fn f29_all_ten_ron_data_files_exist_and_parse_cleanly() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "ron-parse"]);
    assert!(check_passed(&report, "ron_all_10_files_exist_and_balanced"));
}

#[test]
fn f29_narrative_ron_cross_references_resolve_cleanly() {
    let report =
        assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "refs-narrative"]);
    assert!(check_passed(&report, "ron_refs_narrative"));
}

#[test]
fn f29_rpg_ron_cross_references_resolve_cleanly() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "refs-rpg"]);
    assert!(check_passed(&report, "ron_refs_rpg"));
}

#[test]
fn f29_ron_schema_structs_enforce_deny_unknown_fields() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "deny-unknown"]);
    assert!(check_passed(&report, "src_data_deny_unknown_fields"));
}

#[test]
fn f29_cli_validate_assets_succeeds_across_all_assets() {
    let out = cli::run_validate_assets().expect("exiled-forge --validate-assets must execute");
    assert_eq!(out.exit_code, 0, "stderr: {}", out.stderr);
}

// F30: Offline Atomic bincode Save/Load (3 + 1 Slots) (5 tests)

#[test]
fn f30_cargo_pins_bincode_exact_2_0_1() {
    let report = assert_repo_validator_ok("check_offline_and_crates.py", &["--check", "bincode"]);
    assert!(check_passed(&report, "cargo_toml_bincode_pin"));
    assert!(check_passed(&report, "cargo_lock_bincode_version"));
}

#[test]
fn f30_three_manual_slots_round_trip_independently() {
    let mut session = new_started_driver("vanguard");
    session.set_move_input(1.0, 0.0);
    session.step_seconds(0.3);
    session.set_move_input(0.0, 0.0);
    let pos_1 = session.player_snapshot().pos;
    session.save_game("manual_1").expect("save manual_1");

    session
        .start_new_game("shadowblade")
        .expect("start shadowblade");
    session.step_ticks(2);
    session.set_move_input(0.0, 1.0);
    session.step_seconds(0.3);
    session.set_move_input(0.0, 0.0);
    let pos_2 = session.player_snapshot().pos;
    session.save_game("manual_2").expect("save manual_2");

    session.start_new_game("arcanist").expect("start arcanist");
    session.step_ticks(2);
    session.set_move_input(-1.0, 0.0);
    session.step_seconds(0.3);
    session.set_move_input(0.0, 0.0);
    let pos_3 = session.player_snapshot().pos;
    session.save_game("manual_3").expect("save manual_3");

    let mut reloaded = session.reopen_same_saves().expect("reopen save dir");
    for (slot, expected_class, expected_pos) in [
        ("manual_1", "vanguard", pos_1),
        ("manual_2", "shadowblade", pos_2),
        ("manual_3", "arcanist", pos_3),
    ] {
        reloaded
            .load_game(slot)
            .unwrap_or_else(|err| panic!("load_game({slot}) failed: {err}"));
        let p = reloaded.player_snapshot();
        assert_eq!(p.class_id, expected_class);
        assert!(distance_2d(p.pos, expected_pos) <= 0.1);
    }
}

#[test]
fn f30_save_binary_has_exfg_magic_version_1_and_no_stray_tmp() {
    let mut session = new_started_driver("vanguard");
    session.save_game("manual_1").expect("save manual_1");

    let slot_file = save_probe::find_slot_file(session.save_dir_path(), "manual_1")
        .expect("manual_1 save file must exist");
    let header = save_probe::read_save_header(&slot_file)
        .expect("SaveHeader must decode via bincode =2.0.1");
    assert_eq!(header.magic, save_probe::SAVE_MAGIC);
    assert_eq!(header.version, save_probe::SAVE_VERSION);

    let tmps =
        save_probe::list_tmp_files(session.save_dir_path()).expect("list_tmp_files must succeed");
    assert!(
        tmps.is_empty(),
        "atomic save left stray .tmp files: {tmps:?}"
    );
}

#[test]
fn f30_auto_save_triggers_on_dungeon_transition_and_quest_completion() {
    let mut session = new_started_seeded_driver("vanguard", 304);
    assert!(
        !session
            .list_saves()
            .iter()
            .any(|s| s.slot == "auto" && s.exists),
        "auto save should not exist before triggers"
    );

    session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt triggers auto-save");
    assert!(
        session
            .list_saves()
            .iter()
            .any(|s| s.slot == "auto" && s.exists),
        "entering dungeon must create auto-save"
    );
    session.exit_dungeon().expect("exit sunken_crypt");

    session
        .complete_millers_cellar()
        .expect("quest completion triggers auto-save");
    let mut reloaded = session.reopen_same_saves().expect("reopen");
    reloaded.load_game("auto").expect("load auto-save");
    assert_eq!(
        reloaded
            .quest_status("sq_millers_cellar")
            .expect("quest")
            .status,
        "Completed"
    );
}

#[test]
fn f30_list_saves_reports_accurate_slot_metadata() {
    let mut session = new_started_driver("vanguard");
    session.save_game("manual_1").expect("save manual_1");
    session.start_new_game("arcanist").expect("start arcanist");
    session.step_ticks(2);
    session.save_game("manual_3").expect("save manual_3");

    let saves = session.list_saves();
    let s1 = saves
        .iter()
        .find(|s| s.slot == "manual_1")
        .expect("manual_1 listed");
    let s3 = saves
        .iter()
        .find(|s| s.slot == "manual_3")
        .expect("manual_3 listed");
    assert!(s1.exists && s1.class_id.as_deref() == Some("vanguard"));
    assert!(s3.exists && s3.class_id.as_deref() == Some("arcanist"));
    assert!(
        !saves.iter().any(|s| s.slot == "manual_2" && s.exists),
        "unused manual_2 must not report as populated"
    );
}

// F31: Offline Audio (BGM, Combat SFX, Weather Ambience) (5 tests)

#[test]
fn f31_audio_assets_exist_for_bgm_sfx_and_ambience() {
    let report = assert_repo_validator_ok("check_assets_ron_ldtk.py", &["--check", "audio"]);
    assert!(check_passed(&report, "audio_valid_ogg_wav"));
}

#[test]
fn f31_bgm_switches_between_day_and_night() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(12);
    session.step_ticks(6);
    let bgm_day = session
        .audio_state()
        .current_bgm
        .expect("daytime BGM must be active");

    session.advance_to_hour(23);
    session.step_ticks(6);
    let bgm_night = session
        .audio_state()
        .current_bgm
        .expect("nighttime BGM must be active");

    assert!(!bgm_day.is_empty() && !bgm_night.is_empty());
    assert_ne!(bgm_day, bgm_night, "day and night BGM tracks must differ");
}

#[test]
fn f31_bgm_switches_to_dungeon_track_and_restores_on_exit() {
    let mut session = new_started_driver("vanguard");
    session.advance_to_hour(12);
    let bgm_ow = session
        .audio_state()
        .current_bgm
        .expect("overworld BGM active");

    session
        .enter_handcrafted_dungeon("sunken_crypt")
        .expect("enter sunken_crypt");
    session.step_ticks(4);
    let bgm_dg = session
        .audio_state()
        .current_bgm
        .expect("dungeon BGM active");
    assert!(!bgm_dg.is_empty() && bgm_dg != bgm_ow);

    session.exit_dungeon().expect("exit sunken_crypt");
    session.step_ticks(4);
    let bgm_back = session
        .audio_state()
        .current_bgm
        .expect("overworld BGM restored");
    assert_eq!(bgm_back, bgm_ow);
}

#[test]
fn f31_combat_actions_emit_sfx_events_in_headless_mode() {
    let mut session = new_started_driver("vanguard");
    let sfx0 = session.audio_state().recent_sfx_count;
    session.trigger_dodge();
    session.step_ticks(3);
    session.trigger_attack();
    session.step_ticks(4);
    assert!(
        session.audio_state().recent_sfx_count > sfx0,
        "combat actions must increment SFX event counter safely in headless mode"
    );
}

#[test]
fn f31_android_suspend_pauses_audio_and_resume_restores_it() {
    let mut session = new_started_driver("vanguard");
    let before = session.audio_state();
    assert!(!before.paused);

    session.trigger_suspend();
    session.step_ticks(4);
    assert!(session.audio_state().paused);

    session.trigger_resume();
    session.step_ticks(4);
    let after = session.audio_state();
    assert!(!after.paused);
    assert_eq!(after.current_bgm, before.current_bgm);
}

// F32: Performance, Memory, Cold-Start, APK & antislop Budgets (5 tests)

#[test]
fn f32_cli_headless_smoke_meets_cold_start_under_2s_and_ram_under_500mb() {
    let report = assert_repo_validator_ok("check_perf_budget.py", &["--check", "smoke"]);
    assert!(check_passed(&report, "cli_headless_smoke_run"));
    assert!(check_passed(&report, "headless_smoke_budget_assertions"));
}

#[test]
fn f32_sustained_60hz_headless_ticks_meet_frame_time_budget() {
    let mut session = new_started_driver("vanguard");
    session.set_move_input(1.0, 0.0);
    let t0 = Instant::now();
    session.step_ticks(600);
    let elapsed = t0.elapsed();
    assert!(
        elapsed.as_secs_f64() < 10.0,
        "600 fixed ticks (10s sim) took {:.3}s, violating 60 Hz frame budget (< 16.67 ms/tick)",
        elapsed.as_secs_f64()
    );
}

#[test]
fn f32_ui_palette_passes_wcag_aa_contrast_via_official_script() {
    let report = assert_repo_validator_ok("check_antislop_contrast.py", &["--check", "contrast"]);
    assert!(check_passed(&report, "contrast_script_available"));
    assert!(check_passed(&report, "contrast_wcag_aa_pairings"));
}

#[test]
fn f32_user_facing_copy_has_zero_em_dashes_emojis_and_ai_slop() {
    let report = assert_repo_validator_ok("check_antislop_contrast.py", &["--check", "copy"]);
    assert!(check_passed(&report, "copy_zero_em_dashes"));
    assert!(check_passed(&report, "copy_zero_decorative_emojis"));
    assert!(check_passed(&report, "copy_zero_ai_buzzwords"));
}

#[test]
fn f32_cargo_enforces_rust_2024_lints_and_release_optimization_profile() {
    let report = assert_repo_validator_ok(
        "check_offline_and_crates.py",
        &["--check", "lints-and-profiles"],
    );
    assert!(check_passed(&report, "cargo_toml_rust_2024_and_lints"));
    assert!(check_passed(&report, "cargo_toml_release_profile"));
}
