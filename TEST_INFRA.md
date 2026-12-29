# Test Infrastructure Specification — Exiled Forge (`TEST_INFRA.md`)

Requirement-driven, **opaque-box 4-tier E2E test infrastructure** for **Exiled Forge** (Open-World 2D Pixel Action RPG in Rust 2024 + Bevy 0.20 targeting Android and Desktop/Headless Linux).

- **Authoritative Requirements**:
  - Original User Request: `/home/antigravity/exiled-forge/.agents/teamwork/ORIGINAL_REQUEST.md`
  - Verbatim Extracted PRD: `/home/antigravity/exiled-forge/.agents/teamwork/spec_miner_survey_1/prd_extracted.md`
  - Project Scope & Contracts: `/home/antigravity/exiled-forge/PROJECT.md`
  - Skills & Rules Reference: `/home/antigravity/exiled-forge/.agents/teamwork/spec_miner_survey_2/skills_reference.md`
- **Track Owner**: `sub_orch_e2e` (E2E Testing Track Orchestrator)
- **Strict Ownership**: `TEST_INFRA.md`, `TEST_READY.md`, and `e2e/` ONLY. Zero coupling to internal ECS components, private modules, or `src/` implementation details.

---

## 1. Opaque-Box Testing Methodology

All tests are derived exclusively from the PRD, `ORIGINAL_REQUEST.md`, installed skill rules (`exiled-forge-rpg`, `bevy-ecs`, `bevy-genre-open-world`, `rust-skills`, `antislop`, `ponytail`), and the public contracts in `PROJECT.md § Interface Contracts`:

1. **Category-Partition Testing (Tier 1 — Isolated Feature Coverage)**:
   - Partition each of the **32 features (`F01`–`F32`)** into distinct functional equivalence classes (positive user workflows, valid inputs, state transitions, and observable outputs).
   - Every feature gets **at least 5 independent, self-contained happy-path tests** (`>= 5 × 32 = 160` tests).
   - **Progressive Testability**: Always pick the simplest genuine opaque-box verification channel per feature:
     - **Channel A (Black-Box Artifact & Static Contract Validators)**: On-disk verification of `Cargo.toml`/`Cargo.lock`, `assets/data/*.ron`, `assets/maps/**/*.ldtk`, `assets/sprites/*.png`, `assets/audio/*`, `android/` Gradle/Manifest/APK (`aapt2`, `apksigner`, `unzip`), `src/ui/` text & WCAG AA contrast (`/home/antigravity/.gemini/skills/antislop-human/contrast-check.py`).
     - **Channel B (Public CLI Modes)**: Spawning the compiled `exiled-forge` binary with `--validate-assets` and `--headless-smoke --ticks <N>` and verifying exit status, structured JSON output, cold-start wall time, and peak RSS.
     - **Channel C (Public Opaque-Box Rust Driver)**: Exercising `exiled_forge::e2e_api::GameDriver` (real Bevy `App` running `MinimalPlugins` + `StatesPlugin` + real `ExiledForgeHeadlessPlugin` against real `assets/` and isolated `tempfile::TempDir` save directories) exclusively via user-level actions and user-observable snapshots.
2. **Boundary-Value Analysis & Fault Injection (Tier 2 — Boundary & Corner Cases)**:
   - Test off-by-one limits, zero/negative/overflow values, clamping bounds (`[-100, +100]` reputation, `0..=100` loyalty, `+5` weapon upgrade cap, `0.25 s` exact i-frame expiration, `0.40..=0.70 s` telegraph window, `30–50 ms` hitstop bounds, `40%–60%` resale ratio, `0%–20%` discount cap, `100 × Level^1.55` multi-level carryover), invalid/unknown IDs, insufficient gold/stamina/mana/materials, closed-at-night shops, corrupted/truncated/wrong-magic/wrong-version `bincode` save files, out-of-bounds touch release, and chunk-boundary crossings.
   - Every feature `F01`–`F32` gets **at least 5 boundary/corner/negative tests** (`>= 5 × 32 = 160` tests).
3. **Pairwise Combinatorial Testing (Tier 3 — Cross-Feature Interactions)**:
   - Exercise **36 high-risk feature pairs and multi-system intersections** (`>= 32` required) where independently passing features can fail together (e.g., Weather × Elemental Magic; Night WorldClock × Dynamic Lighting/Torch × Nocturnal Monsters × Closed Shop; Reputation × Charisma × Shop Pricing × Save/Load; Companion `Hold Position` × Handcrafted Dungeon Traps; Quest Completion × Auto-Save × Reputation × Exclusive Quest Unlock; Shadowblade Trap Detection × Dungeon Traps; Templar Undead Bonus × Crypt Boss; Procedural Dungeon × Level Scaling × Chunk/RAM Unload; Blacksmith `+5` × Combat × Save/Load; Android Multi-Touch × Combat).
4. **Real-World End-User Workload Scenarios (Tier 4 — Application Scenarios)**:
   - Execute **18 complete end-to-end user journeys and non-functional release-gate workloads** (`>= 16` required): multi-hour simulated RPG campaigns, full 24h Living World + 3-day restock cycle, handcrafted + procedural dungeon runs, companion + branching quest arcs, Android multi-touch & lifecycle suspend/resume, 60 FPS sustained soak (`3,600` fixed ticks), cold start `< 2 s`, peak RAM `<= 500 MB`, Android APK `< 150 MB` + `libexiled_forge.so` + `libc++_shared.so` + `aapt2`/`apksigner`, 100% offline audit, and `antislop` zero-em-dash + WCAG AA contrast audit.
5. **Anti-Tautology & Zero-Silent-Skip Rule**:
   - Tests NEVER mock gameplay logic, NEVER re-implement formulas locally to test themselves, and NEVER silently pass when an implementation milestone or artifact is missing (`if !exists { return; }` is strictly forbidden).
   - Unimplemented M2–M5 features are EXPECTED to fail at runtime until those milestones land; all tests must compile cleanly against `exiled_forge::e2e_api` from M1 onward.

---

## 2. Complete 32-Feature Inventory Mapped to Tiers 1–4

| ID | Feature | Primary Channel(s) | Tier 1 (Happy Path, >=5) | Tier 2 (Boundary/Negative, >=5) | Tier 3 Pairs | Tier 4 Scenarios |
|---|---|---|---|---|---|---|
| F01 | 100% Offline Single-Player Architecture | A (Manifest/Source/Lock) + C | `tier1_core_combat::f01_*` (5) | `tier2_core_combat::f01_*` (5) | T3-36 | T4-14 |
| F02 | Cross-Platform Desktop + Android Primary Target | A (`Cargo.toml`, `android/`, APK) + B + C | `tier1_core_combat::f02_*` (5) | `tier2_core_combat::f02_*` (5) | T3-14, T3-34 | T4-10, T4-15 |
| F03 | Top-Level `AppState` Machine | C (`GameDriver`) | `tier1_core_combat::f03_*` (5) | `tier2_core_combat::f03_*` (5) | T3-13, T3-14, T3-30 | T4-01, T4-10 |
| F04 | Pixel-Perfect `480×270` 16-bit Crisp Viewport | A (`assets/sprites/`, config) + C | `tier1_core_combat::f04_*` (5) | `tier2_core_combat::f04_*` (5) | T3-34 | T4-01, T4-15 |
| F05 | 2D Dynamic Lighting, Torches & Fog | C (`GameDriver` clock/torch/ambient) | `tier1_core_combat::f05_*` (5) | `tier2_core_combat::f05_*` (5) | T3-02, T3-25 | T4-03, T4-09 |
| F06 | Unified Multi-Device Input (`leafwing`) | C (`rebind_action`, move/action inputs) | `tier1_core_combat::f06_*` (5) | `tier2_core_combat::f06_*` (5) | T3-13, T3-31 | T4-01, T4-10 |
| F07 | Android Virtual Joystick & Responsive Multi-Touch | A (`android/` / UI tap target rules) + C (`TouchId`) | `tier1_core_combat::f07_*` (5) | `tier2_core_combat::f07_*` (5) | T3-10, T3-34 | T4-10 |
| F08 | 4 Playable Starting Archetypes (Classes) | A (`classes.ron`) + C (`start_new_game`) | `tier1_core_combat::f08_*` (5) | `tier2_core_combat::f08_*` (5) | T3-01, T3-06, T3-07, T3-11, T3-12, T3-33 | T4-17 |
| F09 | 4 Core Attributes, XP Curve (`100×L^1.55`) & Skill Tree | A (`skills.ron`) + C (`allocate_attribute`, `unlock_skill`) | `tier1_core_combat::f09_*` (5) | `tier2_core_combat::f09_*` (5) | T3-03, T3-08, T3-12, T3-20, T3-21 | T4-02, T4-17 |
| F10 | 8-Directional Movement, Sprint & Wall Collision | C (`set_move_input`, `set_sprint`, pos) | `tier1_core_combat::f10_*` (5) | `tier2_core_combat::f10_*` (5) | T3-10, T3-29 | T4-01, T4-12 |
| F11 | Dodge Roll (`0.25 s` i-frames) & Stamina Regen | C (`trigger_dodge`, `is_invulnerable`, stamina) | `tier1_core_combat::f11_*` (5) | `tier2_core_combat::f11_*` (5) | T3-10, T3-29 | T4-01 |
| F12 | Real-Time Combat Mechanics & Hitbox/Hurtbox | C (attack/combo/block/parry/backstab/magic/bleed/lifesteal) | `tier1_core_combat::f12_*` (6) | `tier2_core_combat::f12_*` (6) | T3-01, T3-07, T3-09, T3-10, T3-11, T3-12, T3-16, T3-30 | T4-01, T4-17 |
| F13 | Enemy Telegraph (`0.4–0.7s`), Hitstop (`30–50ms`), Knockback & VFX | C (`nearby_enemies`, `hitstop_remaining_ms`, `recent_damage_numbers`) | `tier1_core_combat::f13_*` (5) | `tier2_core_combat::f13_*` (5) | T3-11, T3-33 | T4-01 |
| F14 | Skill & Consumable Hotbar (`4 + 2` Slots) | C (`use_hotbar_skill`, `use_hotbar_consumable`) | `tier1_core_combat::f14_*` (5) | `tier2_core_combat::f14_*` (5) | T3-02, T3-18, T3-31 | T4-02, T4-10 |
| F15 | Chunk-Based Open World (`32×32`) & LDtk Loading | A (`overworld.ldtk`) + B + C (`active_chunk_count`, `loaded_chunk_coords`) | `tier1_core_combat::f15_*` (5) | `tier2_core_combat::f15_*` (5) | T3-08, T3-24, T3-35 | T4-01, T4-11, T4-12 |
| F16 | `WorldClock` Day/Night Cycle (`16–20 min` Real Time) | C (`world_clock`, `advance_game_hours`) | `tier1_world_rpg_dungeons::f16_*` (5) | `tier2_world_rpg_dungeons::f16_*` (5) | T3-02, T3-13, T3-15, T3-26, T3-32 | T4-03 |
| F17 | Hour-Based Daily NPC Schedules | A (`npcs.ron`) + C (`npc_snapshot`) | `tier1_world_rpg_dungeons::f17_*` (5) | `tier2_world_rpg_dungeons::f17_*` (5) | T3-02, T3-24, T3-32 | T4-03 |
| F18 | Dynamic Weather Cycle & Living Faction Ecosystem | C (`weather`, `faction_skirmish_count`) | `tier1_world_rpg_dungeons::f18_*` (5) | `tier2_world_rpg_dungeons::f18_*` (5) | T3-01, T3-16, T3-25, T3-27 | T4-09 |
| F19 | Regional & Faction Reputation (`[-100, +100]`) | A (`regions.ron`) + C (`region_reputation`) | `tier1_world_rpg_dungeons::f19_*` (5) | `tier2_world_rpg_dungeons::f19_*` (5) | T3-03, T3-05, T3-16, T3-27 | T4-05 |
| F20 | Multi-Candidate Companion Recruitment & Roster | A (`companions.ron`) + C (`recruit_companion`, `swap_active_companion`) | `tier1_world_rpg_dungeons::f20_*` (5) | `tier2_world_rpg_dungeons::f20_*` (5) | T3-17 | T4-04 |
| F21 | Companion State Machine AI (4 Tactical Stances) | C (`set_companion_stance`, `active_companion`) | `tier1_world_rpg_dungeons::f21_*` (5) | `tier2_world_rpg_dungeons::f21_*` (5) | T3-04, T3-18, T3-33 | T4-04, T4-07 |
| F22 | Companion Progression, 4 Gear Slots, Loyalty & Knocked Out | C (`equip_companion_item`, `revive_companion_with_potion`) | `tier1_world_rpg_dungeons::f22_*` (5) | `tier2_world_rpg_dungeons::f22_*` (5) | T3-07, T3-17, T3-18, T3-19, T3-21, T3-33 | T4-04 |
| F23 | Branching Dialogue Runner & Quest Tracker | A (`dialogues.ron`, `quests.ron`) + C (`start_dialogue`, `quest_status`) | `tier1_world_rpg_dungeons::f23_*` (6) | `tier2_world_rpg_dungeons::f23_*` (6) | T3-05, T3-19, T3-20, T3-32 | T4-04 |
| F24 | Handcrafted Story Dungeon (`sunken_crypt.ldtk`) | A (`dungeons/sunken_crypt.ldtk`) + C (`enter_handcrafted_dungeon`, levers, notes) | `tier1_world_rpg_dungeons::f24_*` (6) | `tier2_world_rpg_dungeons::f24_*` (6) | T3-04, T3-06, T3-07, T3-22, T3-23, T3-26 | T4-07 |
| F25 | Procedural Dungeon (`Endless Catacombs / Rift`) | C (`enter_procedural_dungeon`, `exit_dungeon`) | `tier1_world_rpg_dungeons::f25_*` (5) | `tier2_world_rpg_dungeons::f25_*` (5) | T3-08 | T4-08 |
| F26 | 4-Tier Equipment Rarity & Loot System | A (`items.ron` incl. `sunforged_blade`) + C (`inventory_items`, `equip_item`) | `tier1_world_rpg_dungeons::f26_*` (5) | `tier2_world_rpg_dungeons::f26_*` (5) | T3-12, T3-22, T3-23, T3-28 | T4-02, T4-07 |
| F27 | Dynamic Merchant Trading & 3-Day Restock | C (`interact_merchant`, `buy_item`, `sell_item`) | `tier1_world_rpg_dungeons::f27_*` (5) | `tier2_world_rpg_dungeons::f27_*` (5) | T3-02, T3-03, T3-13, T3-15, T3-32 | T4-03, T4-05, T4-06 |
| F28 | Blacksmith (`Pandai Besi`) Upgrades (`+1..+5`) & Crafting | A (`recipes.ron`) + C (`upgrade_weapon`, `craft_recipe`) | `tier1_world_rpg_dungeons::f28_*` (5) | `tier2_world_rpg_dungeons::f28_*` (5) | T3-09, T3-28 | T4-06 |
| F29 | Data-Driven RON Schemas & Referential Integrity | A (`assets/data/*.ron`) + B (`--validate-assets`) | `tier1_world_rpg_dungeons::f29_*` (5) | `tier2_world_rpg_dungeons::f29_*` (5) | T3-28, T3-35 | T4-11 |
| F30 | Offline Atomic `bincode` Save/Load (`3+1` Slots) | A (binary header `EXFG`/ver) + C (`save_game`, `load_game`, `list_saves`) | `tier1_world_rpg_dungeons::f30_*` (5) | `tier2_world_rpg_dungeons::f30_*` (6) | T3-03, T3-05, T3-09, T3-14, T3-15, T3-17, T3-22, T3-30, T3-36 | T4-02, T4-18 |
| F31 | Offline Audio (BGM, Combat SFX, Weather Ambience) | A (`assets/audio/*`) + C (`audio_state`) | `tier1_world_rpg_dungeons::f31_*` (5) | `tier2_world_rpg_dungeons::f31_*` (5) | T3-14, T3-25, T3-26 | T4-09, T4-10 |
| F32 | Performance, RAM, Cold-Start, APK & `antislop` Budgets | A (APK/contrast/copy validators) + B (`--headless-smoke`) + C | `tier1_world_rpg_dungeons::f32_*` (5) | `tier2_world_rpg_dungeons::f32_*` (5) | T3-08, T3-34 | T4-11, T4-12, T4-13, T4-15, T4-16 |

**Target Counts**:
- **Tier 1**: `163` tests (`>= 160` required, `>= 5` per feature F01–F32)
- **Tier 2**: `164` tests (`>= 160` required, `>= 5` per feature F01–F32)
- **Tier 3**: `36` tests (`>= 32` required)
- **Tier 4**: `18` tests (`>= 16` required)
- **Grand Total**: **`381` executable opaque-box E2E tests** (`>= 368` required) + 5 standalone black-box validators.

---

## 3. Test Architecture & Directory Layout

```text
exiled-forge/
├── TEST_INFRA.md                          # This specification
├── TEST_READY.md                          # Published after E2E-4 reconciliation & gate PASS
└── e2e/
    ├── Cargo.toml                         # Standalone crate ([workspace] table), depends on exiled_forge = { path = ".." }
    ├── run_e2e.sh                         # Executable runner: --tier 1|2|3|4 | --all; exit 0 iff all selected pass
    ├── src/
    │   └── lib.rs                         # Opaque-box GameDriver harness helpers, project path locator, validator runner bridge
    ├── validators/
    │   ├── check_offline_and_crates.py    # Black-box check: Cargo.toml/Cargo.lock/src offline hygiene, bincode =2.0.1, unsafe_code deny
    │   ├── check_assets_ron_ldtk.py       # Black-box check: all 10 RON files, PRD §4.3 sunforged_blade & sq_millers_cellar, LDtk 32x32 maps, sprites/audio
    │   ├── check_android_apk.py           # Black-box check: android/ Gradle config + built APK (<150MB, arm64-v8a .so, libc++_shared.so, aapt2, apksigner)
    │   ├── check_antislop_contrast.py     # Black-box check: zero em dashes, zero AI buzzwords/emojis in RON/UI text + WCAG AA contrast via contrast-check.py
    │   └── check_perf_budget.py           # Black-box check: CLI --validate-assets & --headless-smoke startup <2s, RSS <=500MB, 60 FPS frame budget
    └── tests/
        ├── tier1_core_combat.rs           # Tier 1: F01–F15 isolated happy-path tests (>= 76 tests)
        ├── tier1_world_rpg_dungeons.rs    # Tier 1: F16–F32 isolated happy-path tests (>= 87 tests)
        ├── tier2_core_combat.rs           # Tier 2: F01–F15 boundary/corner/negative tests (>= 76 tests)
        ├── tier2_world_rpg_dungeons.rs    # Tier 2: F16–F32 boundary/corner/negative tests (>= 88 tests)
        ├── tier3_cross_feature.rs         # Tier 3: 36 cross-feature pairwise combination tests
        └── tier4_scenarios.rs             # Tier 4: 18 real-world end-user workload scenarios
```

### Runner Interface (`e2e/run_e2e.sh`)
- `bash e2e/run_e2e.sh --tier 1` → runs `cargo test --manifest-path e2e/Cargo.toml --test tier1_core_combat --test tier1_world_rpg_dungeons`
- `bash e2e/run_e2e.sh --tier 2` → runs `cargo test --manifest-path e2e/Cargo.toml --test tier2_core_combat --test tier2_world_rpg_dungeons`
- `bash e2e/run_e2e.sh --tier 3` → runs `cargo test --manifest-path e2e/Cargo.toml --test tier3_cross_feature`
- `bash e2e/run_e2e.sh --tier 4` → runs `cargo test --manifest-path e2e/Cargo.toml --test tier4_scenarios`
- `bash e2e/run_e2e.sh --all` → runs Tiers 1, 2, 3, and 4 sequentially, printing per-tier pass/fail/total counts and an overall summary table.
- Exits `0` **if and only if** every test in every selected tier compiles and passes (`0` failures, `0` ignored/skipped).

### Public Opaque-Box Driver Boundary (`exiled_forge::e2e_api::GameDriver`)
E2E tests interact with the game ONLY through:
1. `exiled_forge::e2e_api::GameDriver` and its public snapshot/value structs as specified in `PROJECT.md § Interface Contracts § 4` (Lifecycle, Input/Multi-Touch, Combat/Entities, Inventory/Shop/Blacksmith, Living World/Clock/Weather/Reputation/Streaming, Companion/Dialogue/Quest, Dungeons/Save/Audio).
2. Public CLI flags on the compiled `exiled-forge` binary (`--validate-assets`, `--headless-smoke --ticks <N>`).
3. On-disk repository and build artifacts (`Cargo.toml`, `Cargo.lock`, `assets/`, `android/`, built `.apk`, `src/ui/`).

---

## 4. Coverage Thresholds & Release Gate

| Tier | Scope | Minimum Count | Planned Target | M6 Pass Threshold |
|---|---|---:|---:|---|
| **Tier 1** | Isolated Feature Coverage (`F01`–`F32`, `>= 5`/feature) | `160` | `163` | **100% PASS** (`0` failures, `0` skipped) |
| **Tier 2** | Boundary, Corner, Overflow, Corruption & Limit Cases (`F01`–`F32`, `>= 5`/feature) | `160` | `164` | **100% PASS** (`0` failures, `0` skipped) |
| **Tier 3** | Cross-Feature Pairwise Combinations | `32` | `36` | **100% PASS** (`0` failures, `0` skipped) |
| **Tier 4** | Real-World End-User Workloads & NFR Release Budgets | `16` | `18` | **100% PASS** (`0` failures, `0` skipped) |
| **Total** | **All 4 Tiers Combined** | **`368`** | **`381`** | **100% PASS + CLEAN Whole-Project Forensic Audit** |

### Track Gate Criteria (Before Publishing `TEST_READY.md`)
1. Root `Cargo.toml` and `src/e2e_api.rs` exist on disk and all `e2e/` imports/calls reconcile cleanly against the live `exiled_forge::e2e_api` API.
2. `cargo check --manifest-path e2e/Cargo.toml --tests` exits `0` with 0 errors.
3. `CARGO_BUILD_WARNINGS=deny cargo clippy --manifest-path e2e/Cargo.toml --tests` exits `0` with 0 warnings.
4. `cargo test --manifest-path e2e/Cargo.toml -- --list` confirms `>= 160` Tier 1, `>= 160` Tier 2, `>= 32` Tier 3, `>= 16` Tier 4 (`>= 368` total), with all 32 features `F01`–`F32` covered by `>= 5` tests in both Tier 1 and Tier 2.
5. All 5 standalone validators in `e2e/validators/` execute cleanly and fail honestly on invalid/missing artifacts (verified via isolated temp-dir negative probes by Challengers).
6. Full 5-Verifier Intermediate Track Gate passes: Reviewer 1 APPROVE, Reviewer 2 APPROVE, Challenger 1 CONFIRMED, Challenger 2 CONFIRMED, Forensic Auditor CLEAN (**intermediate track audit** naming `TEST_INFRA.md` and `e2e/`).
