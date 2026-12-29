# Project: Exiled Forge

Open-World 2D Pixel Action RPG for Android (and Desktop/Headless Linux) built in **Rust (2024 Edition) + Bevy 0.20 ECS**, 100% offline, strictly conforming to the authoritative PRD (`/home/antigravity/upload/65ecc528-6a91-4547-8899-8a5c5402775f/PRD_OpenWorld_Pixel_RPG_Rust-vf5vz4.docx`) and all installed skills (`exiled-forge-rpg`, `bevy-ecs`, `bevy-genre-open-world`, `rust-skills`, `antislop`, `ponytail`).

- **Authoritative Sources**:
  - Original Request: `/home/antigravity/exiled-forge/.agents/teamwork/ORIGINAL_REQUEST.md`
  - Verbatim Extracted PRD: `/home/antigravity/exiled-forge/.agents/teamwork/spec_miner_survey_1/prd_extracted.md`
  - PRD Spec Analysis: `/home/antigravity/exiled-forge/.agents/teamwork/spec_miner_survey_1/handoff.md`
  - Skills & Rules Reference: `/home/antigravity/exiled-forge/.agents/teamwork/spec_miner_survey_2/skills_reference.md`
  - Repo & VM Environment Survey: `/home/antigravity/exiled-forge/.agents/teamwork/explorer_survey_3/handoff.md`

---

## Architecture

### Core Engine & Platform Stack
- **Language & Toolchain**: Rust `1.100.0`, `edition = "2024"`, `rust-version = "1.97.1"`.
- **Engine**: `bevy = "0.20"` (`0.20.1`, `default-features = false` — omit unused `3d` feature to reduce compile time, RAM, and APK size; enable 2D, UI, audio, PNG/OGG/WAV, windowing/platform features + `android-game-activity` under `[target.'cfg(target_os = "android")'.dependencies]`).
- **PRD Crates**:
  - `bevy = "0.20"` (ECS, 2D rendering, native Bevy UI, audio, states, messages/observers)
  - `bevy_ecs_ldtk = "0.16"` (LDtk `.ldtk` overworld/dungeon map loading — enable `"atlas"` feature for Android GLES3 safety if supported; paired with pure-Rust `serde_json` LDtk data reader for deterministic headless tests under `MinimalPlugins`)
  - `leafwing-input-manager = "0.22"` (Keyboard+Mouse, XInput/Gamepad, key-rebinding)
  - `serde = { version = "1", features = ["derive"] }`, `ron = "0.12"`, `serde_json = "1"`
  - **`bincode = { version = "=2.0.1", features = ["serde"] }`** (**CRITICAL PIN**: `bincode 3.0.0` is an empty unmaintained tombstone crate!)
  - `thiserror = "2"`, `rand = "0.9"` (seeded deterministic RNG for procedural dungeon, weather, and loot)
  - **100% Offline Rule**: ZERO network/HTTP/WebSocket/Tokio/remote-telemetry crates.
- **UI Framework**: Native **Bevy UI** (`bevy_ui`) for pixel-art consistency, WCAG AA contrast, keyboard/gamepad focus, and responsive Android multi-touch ergonomics (`>= 48 dp` physical tap targets).
- **Android Build & Packaging**: Official Bevy `0.20` **`cargo-ndk` + Gradle `GameActivity`** pipeline (`crate-type = ["lib", "cdylib"]`, `#[bevy_main]`, `androidx.games:games-activity:4.4.0`, `prefab true`, `compileSdk 35`, `targetSdk 35`, `minSdk 24`, `abiFilters 'arm64-v8a'`, bundling `assets/`, `libexiled_forge.so`, and `libc++_shared.so`; APK `< 150 MB`).
- **Bevy 0.20 Mandatory ECS Rules** (from `bevy-ecs` & `bevy-genre-open-world`):
  - Use required components (`Camera2d`, `(Sprite { .. }, Transform::default())`), never removed `*Bundle` types.
  - Use `#[derive(Message)]` + `MessageReader`/`MessageWriter::write` + `app.add_message::<T>()` (and `Event`/`EntityEvent` + `On<Add<T>>`/`On<PointerClick>` observers), never removed `EventReader`/`add_event`.
  - Use `NextState::set_if_different(...)`, never removed `set_if_neq`.
  - Derive `#[derive(Resource)]` alone (never `Resource, Component`); filter broad `Query<Entity>`/`EntityMut` with `Without<IsResource>` or explicit markers.
  - Assign explicit distinct `Transform.translation.z` layers (`ground=0`, `decor=1`, `traps=2`, `drops=3`, `shadows=4`, `actors=5`, `projectiles=6`, `vfx=7`, `lighting=8`, `world_ui=9`) so Bevy 0.20 `Mesh2d` sprite ordering is deterministic.
  - Open-world streaming: `PlayerCell(IVec2)` Resource + `Resident { cell: IVec2 }` + `Active` marker in `(track_cell, activate, deactivate).chain()`.
  - Headless testing: `MinimalPlugins` + `bevy::state::app::StatesPlugin` + `TimeUpdateStrategy::ManualDuration` (remember first `app.update()` has `dt = 0.0`!).
- **Rust 2024 Lints & Profiles** (`Cargo.toml`):
  - `[lints.rust]`: `unsafe_code = "deny"`
  - `[lints.clippy]`: `correctness = { level = "deny", priority = -1 }`, `suspicious/style/complexity/perf = { level = "warn", priority = -1 }`, `unwrap_used = "deny"`, `too_many_arguments = "allow"`, `type_complexity = "allow"`
  - `[lints.cargo]`: `unused_dependencies = "deny"`
  - `[profile.dev] opt-level = 1`, `[profile.dev.package."*"] opt-level = 3`
  - `[profile.release] opt-level = 3, lto = "thin", codegen-units = 1, panic = "abort", strip = true`
  - `.cargo/config.toml`: Linux `x86_64` links with `mold` (`-C link-arg=-fuse-ld=mold`).
- **`antislop` (Mode: `DURING` — session override) & `ponytail` (Level: `full`)**:
  - **Design Read**: Twilight 16-bit forged-iron and molten-ember action RPG inspired by PRD `banner.jpg`; crisp pixel bevels, zero glassmorphism/web-cards, zero em dashes (`—`) in any UI/dialogue/item/quest text, zero AI buzzwords, zero decorative emojis in UI strings, non-color-only status/rarity indicators, explicit Empty/Loading/Error states on every data panel, WCAG AA contrast (`>= 4.5:1` text, `>= 3:1` UI edges) verified mathematically via `/home/antigravity/.gemini/skills/antislop-human/contrast-check.py`.
  - **Dials**: `ENERGY = 2`, `RHYTHM = 2`, `MOTION = 2`.
  - **UI Core Palette**: Deep twilight slate `#141824` (panel bg), forged iron `#2A3142` (surface/bevel), parchment `#E8DFC8` (primary text, `13.2:1` on `#141824`), muted pewter `#B4BCCB` (secondary text, `8.7:1` on `#141824`), molten ember `#F08A38` (primary accent).
  - **`ponytail` discipline**: Concrete, lean, zero-bloat Rust without `Manager`/`Service`/`Factory` wrappers or unused abstractions; never cut PRD scope, trust-boundary validation, atomic save safety, or accessibility; mark any intentional simplification with `// shortcut: <ceiling>, <upgrade trigger>`.
  - **Code Comments (`antislop-code`)**: Concise 1–2 line *why*-only comments; no decorative banners, step-by-step narration, or signature echoes.

### Data Flow & Module Boundaries
```text
assets/{data/*.ron, maps/*.ldtk, sprites/*.png, audio/*.ogg}
   │
   ▼
[data] ──► ContentRegistry (validated newtype-ID tables)
   │
   ├──► [world] (LDtk + 32×32 chunks + PlayerCell streaming + WorldClock + 2D Lighting + NPC Schedules + Weather + Ecosystem + Handcrafted/Procedural Dungeons)
   ├──► [gameplay]
   │      ├── combat    (8-dir move, sprint, 0.25s dodge i-frames, combos, block/parry, hitbox/hurtbox, 0.4–0.7s telegraph, 30–50ms hitstop, knockback, AI, boss phases)
   │      ├── rpg       (4 classes, STR/AGI/INT/CHA, XP curve, skill trees, inventory, 4-tier equipment, 4+2 hotbar, merchant shop, blacksmith +1..+5)
   │      ├── companion (multi-candidate roster, max 1 active, 4 stances, 4 gear slots, XP, loyalty/quests, Knocked Out)
   │      └── narrative (branching dialogue + attribute checks, QuestStatus tracker, 1 Main + 3 Side quests, regional reputation [-100..+100])
   ├──► [save] (sans-IO versioned bincode =2.0.1 SaveFile { magic, version, payload }, atomic temp->flush->sync_all->rename, 3 manual + 1 auto-save)
   ├──► [audio] (day/night/dungeon BGM, combat SFX, rain/fog ambience, headless no-op)
   ├──► [core] (AppState, GameSet FixedUpdate/Update ordering, 480×270 nearest-neighbor viewport, leafwing input + Android multi-touch controls, lifecycle suspend)
   └──► [ui] (native Bevy UI screens, HUD, >=48dp touch controls, WCAG AA verified)
```

---

## Feature Inventory

Every feature extracted from the PRD (`spec_miner_survey_1`) and skills (`spec_miner_survey_2`, `explorer_survey_3`) is assigned to a milestone (zero unassigned).

| # | Feature | Description | Milestone | Source |
|---|---|---|---|---|
| F01 | 100% Offline Single-Player Architecture | Zero network calls, DRM, telemetry, or HTTP/Tokio crates; local assets & saves only | M1 (enforced M1–M6) | PRD §1, §6.1; `exiled-forge-rpg` |
| F02 | Cross-Platform Desktop + Android Primary Target | `src/lib.rs` (`cdylib` + `#[bevy_main]`) + `src/main.rs` + `android/` Gradle `GameActivity` (`cargo-ndk`, `arm64-v8a`, APK `< 150 MB`, app-private storage) | M1 (verified M1–M6) | `ORIGINAL_REQUEST.md`; PRD §1, §6.2; `explorer_survey_3` |
| F03 | Top-Level `AppState` Machine | `AppState::{Menu, Playing, Paused, Shop, GameOver}` + UI modal sub-states gating simulation cleanly | M1 (expanded M2–M4) | PRD §4.2; `bevy-ecs` |
| F04 | Pixel-Perfect `480×270` 16-bit Crisp Viewport | `480×270` virtual canvas, `ImagePlugin::default_nearest()`, integer upscale + letterbox/pillarbox, pixel-snapped camera/sprites, explicit `z` layers | M1 | PRD §1, §2, M1; `exiled-forge-rpg` |
| F05 | 2D Dynamic Lighting, Torches & Fog | Smooth time-of-day ambient lighting (dawn/day/dusk/night), player torch/lantern, world/dungeon wall torches, atmospheric fog | M3 (fog/weather M5) | PRD §1, §2, §3.3, M3 |
| F06 | Unified Multi-Device Input | `leafwing-input-manager` supporting KB+M, XInput/Gamepad, key-rebinding, `< 16 ms` latency | M1 | PRD §4.1, §6.1 |
| F07 | Android Virtual Joystick & Responsive Multi-Touch Controls | Left-thumb virtual joystick + right-side action/hotbar/interact/pause buttons (`>= 48 dp` physical tap targets, safe areas, independent `TouchId` tracking) | M1 (expanded M2–M4) | PRD §6.2; `ORIGINAL_REQUEST.md`; `antislop-layoutmobile` |
| F08 | 4 Playable Starting Archetypes (Classes) | Vanguard (Warrior), Shadowblade (Rogue), Arcanist (Mage), Templar (Cleric/Paladin) with distinct starting stats, gear, passives, and 4 active skills each | M2 | PRD §3.1 |
| F09 | 4 Core Attributes, XP Curve & Skill Tree | `STR`, `AGI`, `INT`, `CHA` + derived formulas; `XP_Next = 100 × (Level ^ 1.55)` with multi-level carryover; attribute point allocation & skill tree unlocks | M2 | PRD §3.1, §3.5, §3.6, M2 |
| F10 | 8-Directional Movement, Sprint & Wall Collision | Normalized 8-dir/analog movement, stamina-draining sprint, LDtk wall-sliding collision without tunneling | M1 | PRD §3.2, M1 |
| F11 | Dodge Roll (`0.25 s` i-frames) & Stamina Regen | Stamina-consuming dodge roll granting strict `0.25 s` invulnerability frames + automatic stamina regeneration | M1 | PRD §2, §3.2, M1 |
| F12 | Real-Time Combat Mechanics & Hitbox/Hurtbox | 3-hit weapon combos, shield block & timed parry, per-swing hit deduplication, backstab, bow/throwing daggers, Fire/Frost/Lightning magic, heal/aura, undead bonus, `Bleed`/`Lifesteal` | M1 (melee/combo/block/parry/hitbox), M2 (class skills/ranged/magic/backstab/passives) | PRD §2, §3.1, §3.6, §4.2, §4.3 |
| F13 | Enemy Telegraph, Hitstop, Knockback & Combat VFX | `0.4–0.7 s` heavy enemy attack telegraph before hitbox; `30–50 ms` hitstop; wall-safe knockback; floating damage numbers; hit particle VFX; Goblin enemy AI | M1 | PRD §2, §3.2, M1 |
| F14 | Skill & Consumable Hotbar (`4 + 2` Slots) | 4 active skill slots + 2 quick slots for Health/Mana Potions or Torch with cooldown/resource/empty-slot feedback | M2 (torch wired M3) | PRD §3.2 |
| F15 | Chunk-Based Open World (`32×32` Tiles/Chunk) & LDtk Loading | `assets/maps/overworld.ldtk` (`16×16` px tiles, `32×32` chunks), `bevy_ecs_ldtk` + headless LDtk parser, `(track_cell, activate, deactivate).chain()` via `PlayerCell(IVec2)`/`Resident`/`Active` | M1 | PRD §1, §4.1, §4.2, §6.1; `bevy-genre-open-world` |
| F16 | `WorldClock` Day/Night Cycle (`16–20 min` Real Time) | 18-min real-time 24h day (`45 s`/hr), phase transitions, night monsters (`Shadow Stalker`, `Wraith`), secret night-only NPC, persisted day/time | M3 | PRD §2, §3.3, §3.6, M3 |
| F17 | Hour-Based Daily NPC Schedules | `06–08` wake/walk to market, `08–18` trade/patrol (shops open), `18–22` tavern, `22–06` sleep at home (shops closed at night); accurate snap on load/stream | M3 | PRD §2, §3.3, M3 |
| F18 | Dynamic Weather Cycle & Living Faction Ecosystem | `Clear`/`Cloudy`/`Rain`/`Fog` periodic shifts with VFX/ambience, Arcanist `Lightning` `+35%` in `Rain`, emergent wildlife & Bandit-vs-Guard road skirmishes | M5 | PRD §2, §3.1, §3.3, M5 |
| F19 | Regional & Faction Reputation (`[-100, +100]`) | Clamped per-region score (`Oakhaven`, etc.); high rep gives up to `20%` buy discount & exclusive quests (`>= +50`); low rep (`<= -50`) triggers hostile town guards | M3 (price hooks), M4 (quest rewards, exclusive quests, guard hostility) | PRD §2, §3.3, §3.6, §4.3 |
| F20 | Multi-Candidate Companion Recruitment & Roster | >= 2 recruitable companions (tavern + side quest); strict max `1` active in field; benched companions wait at camp/inn and swap preserving full state | M4 | PRD §2, §3.4, M4 |
| F21 | Companion State Machine AI (4 Tactical Stances) | `Follow & Assist`, `Aggressive`, `Defensive`, `Hold Position` (stationary near traps; leash recovery when far) | M4 | PRD §2, §3.4, M4 |
| F22 | Companion Progression, 4 Gear Slots, Loyalty & Knocked Out | Shared XP/leveling, 4 gear slots (Weapon, Armor, Shield/Off-hand, Accessory), loyalty (`0..=100`) unlocking dialogue & personal quest, `Knocked Out` (non-permadeath; revives post-combat or via potion) | M4 | PRD §2, §3.4, M4 |
| F23 | Branching Dialogue Runner & Quest Tracker | State/flag-driven `dialogues.ron` with attribute checks (e.g. `INT >= 4`); `QuestStatus::{NotStarted, Active, Completed, Failed}`; 1 Main Quest + 3 Side Quests (incl. PRD `sq_millers_cellar`) | M4 | PRD §3.5, §4.2, §4.3, M4 |
| F24 | Handcrafted Story Dungeon (LDtk) | `assets/maps/dungeons/sunken_crypt.ldtk`: secret doors, puzzle levers, floor & arrow traps (Shadowblade detection), lore notes, chests, multi-phase Boss, auto-save transition, persistent state | M5 | PRD §2, §3.1, §3.5, §4.2, M5 |
| F25 | Procedural Dungeon (`Endless Catacombs / Rift`) | Seeded dynamic level-scaled room/corridor generator regenerated every entry, BFS connectivity guarantee, chests/mini-boss/boss, return portal, clean memory unload | M5 | PRD §2, §3.5, M5 |
| F26 | 4-Tier Equipment Rarity & Loot System | Common (White/Gray), Uncommon (Green, +1 attr), Rare (Blue, +2 attr + 1 passive `Bleed`/`Lifesteal`), Epic/Relic (Purple/Gold, unique effect + lore); non-color-only badges; `sunforged_blade` exact schema | M2 | PRD §3.6, §4.3; `antislop R-39` |
| F27 | Dynamic Merchant Trading & 3-Day Restock | `AppState::Shop` buy/sell UI, closed at night, stock refreshes every `3` in-game days (persisted), buy discount `0%..=20%`, resale `40%..=60%` (reputation + `CHA`) | M3 | PRD §2, §3.3, §3.6, M3 |
| F28 | Blacksmith (`Pandai Besi`) Upgrades (`+1..+5`) & Crafting | Upgrade weapons `+1` through `+5` (`+15%` dmg/tier) & craft items via `recipes.ron` using grinding materials + gold; persisted upgrade level | M3 | PRD §2, §3.6 |
| F29 | Data-Driven RON Schemas & Validation | `assets/data/{items,enemies,quests,npcs,dialogues,recipes,classes,skills,companions,regions}.ron` with `#[serde(deny_unknown_fields)]`, newtype IDs, and referential integrity tests | M1–M4 | PRD §4; `exiled-forge-rpg`; `rust-skills` |
| F30 | Offline Atomic `bincode` Save/Load (3 Manual + 1 Auto-Save) | `bincode = "=2.0.1"`, `SaveFile { magic, version, payload }`, sans-IO encode/decode, atomic `temp -> BufWriter::flush()? -> sync_all()? -> rename`, auto-save on area transition & quest completion | M2 (extended M3–M5) | PRD §1, §4.1, §4.2, §6.1, M2; `exiled-forge-rpg` |
| F31 | Offline Audio (BGM, Combat SFX, Weather Ambience) | `assets/audio/`: Day/Night/Dungeon BGM, combat SFX, rain/fog ambience; graceful headless no-op & Android suspend pause | M5 | PRD §3.3, §4.2, M5 |
| F32 | Performance, Memory, Cold-Start, APK & UI Craftsmanship Budgets | `60 FPS`, RAM `<= 500 MB`, cold start `< 2 s`, APK `< 150 MB`, input `< 16 ms`, `antislop` WCAG AA + zero em dashes + clean comments + `ponytail` discipline | M1–M6 | PRD §1, §6.1; `antislop`; `ponytail` |

---

## Milestones

| # | Name | Scope | Dependencies | Status | Sub-Orch Conv ID |
|---|---|---|---|---|---|
| E2E | E2E Testing Track | Requirement-driven opaque-box test infra (`TEST_INFRA.md`) + Tiers 1–4 suite (`e2e/`, `>= 368` tests across all 32 features + asset/RON/LDtk/APK/budget checks) → `TEST_READY.md` | none (parallel from start) | IN_PROGRESS | b01889753f5bc98accdcef441aa08d99 |
| M1 | Foundation, Android Harness & Vertical Slice | Env bootstrap, `Cargo.toml`/lints, `android/` Gradle `GameActivity` + `build_android.sh`, `core` (`AppState`, `480×270`, `leafwing`, Android multi-touch joystick/buttons), `world` (`overworld.ldtk`, `32×32` chunks, `PlayerCell`/`Resident`/`Active`), `gameplay/combat` (8-dir move, sprint, wall collision, `0.25 s` dodge i-frames, combos, block/parry, `0.4–0.7 s` telegraph, `30–50 ms` hitstop, knockback, damage numbers, VFX, Goblin), `data` base RON, `e2e_api` M1 surface, pixel-art assets | none | IN_PROGRESS | df0dfe4a2fa850b87f8be380698c04f6 |
| M2 | Core RPG, 4 Classes, Equipment & Atomic Save | 4 classes + skill trees, 4 attributes (`STR/AGI/INT/CHA`), `XP_Next = 100 × Level^1.55`, `4+2` hotbar, class skills/ranged/magic/backstab/passives, inventory & 4-tier rarity equipment (`sunforged_blade`), `save/` (`bincode =2.0.1` versioned atomic 3 manual + 1 auto-save), Title/Class/Inventory/Skills/Save/Pause/GameOver UI | M1 | PLANNED | TBD |
| M3 | Living World, 2D Lighting, Schedules, Shop & Blacksmith | `WorldClock` (`18 min`/day), 2D dynamic lighting + torches, nocturnal `Shadow Stalker`/`Wraith` + secret night NPC, hourly NPC schedules (`06–08`/`08–18`/`18–22`/`22–06`), Merchant Shop (closed at night, 3-day restock, `<=20%` discount, `40–60%` resale), Blacksmith `+1..+5` upgrades & `recipes.ron` crafting, Shop/Forge/Clock UI | M2 | PLANNED | TBD |
| M4 | Companion System, Dialogue, Quests & Reputation | Multi-candidate companions (>=2, max 1 active + camp/inn swap), 4 tactical AI stances, 4 gear slots, shared XP, loyalty & personal quest, `Knocked Out` (non-permadeath), branching dialogue with attribute checks (`INT >= 4`), `QuestStatus` tracker (1 Main + 3 Side quests incl. `sq_millers_cellar`), regional reputation `[-100..+100]` + hostile guards at `<= -50`, Dialogue/Quest/Companion UI | M3 | PLANNED | TBD |
| M5 | Dungeons, Boss, Weather, Ecosystem, Audio & Polish | Handcrafted LDtk dungeon (`sunken_crypt.ldtk`: secret doors, levers, traps, lore notes, multi-phase Boss, auto-save transition), Procedural `Endless Catacombs / Rift` (BFS-verified, scaled, unloaded on exit), Dynamic Weather (`Clear`/`Cloudy`/`Rain`/`Fog` + `Lightning` in `Rain`), Bandits-vs-Guards ecosystem, Offline BGM/SFX/Ambience audio, full 16-bit art polish, `antislop` Delivery Gate, performance/RAM/cold-start/APK `< 150 MB` checks | M4 | PLANNED | TBD |
| M6 | Final Milestone (E2E Tiers 1–4 + Tier 5 Hardening) | Phase 1: Wait for `TEST_READY.md`, pass Tier 1 → Tier 2 → Tier 3 → Tier 4 sequentially (100% pass + whole-project Forensic Audit). Phase 2: Tier 5 white-box adversarial Challenger loop until zero gaps. Final Android APK + `cargo test` + `clippy` verification. | M5 + E2E (`TEST_READY.md`) | PLANNED | TBD |

---

## Interface Contracts

### 1. Locked Numeric & Domain Formulas (All 14 Design Contracts)
1. **Tile & World Geometry**: `TILE_SIZE_PX = 16.0`, `CHUNK_TILES = 32` (`512.0 × 512.0` px/chunk), virtual render target `480 × 270` px (`30 × 16.875` tiles), active streaming neighborhood: Chebyshev distance `<= 1` (`3 × 3` chunks around `PlayerCell(IVec2)`).
2. **4 Core Attributes (`STR`, `AGI`, `INT`, `CHA`) & Derived Stats**:
   - `xp_next(level: u32) -> u32 = (100.0 * (level.max(1) as f64).powf(1.55)).round() as u32`
   - `max_hp(level, str_val) = 80 + str_val * 10 + level.saturating_sub(1) * 12`
   - `max_stamina(level, agi_val) = 80 + agi_val * 8 + level.saturating_sub(1) * 4`
   - `max_mana(level, int_val) = 40 + int_val * 10 + level.saturating_sub(1) * 6`
   - `melee_bonus = str_val * 2`, `ranged_bonus = agi_val * 2`, `magic_bonus = int_val * 2`
   - `crit_chance_pct = (5.0 + agi_val as f32 * 1.5).clamp(5.0, 50.0)`, `crit_mult = 1.75`
   - `base_defense = str_val / 2`
   - Level-up grants `+2` unspent attribute points and `+1` skill point (loop `while xp >= xp_next(level)`).
3. **Economy & Reputation Pricing (`rep: i32` strictly clamped to `-100..=100`)**:
   - `buy_discount_ratio(rep) = if rep > 0 { (rep as f32 / 100.0) * 0.20 } else { 0.0 }` (`0.0..=0.20`)
   - `effective_buy_price(base_buy, rep) = ((base_buy as f32) * (1.0 - buy_discount_ratio(rep))).round().max(1.0) as u32`
   - `resale_ratio(rep, cha) = (0.40 + ((cha.min(20) as f32) / 20.0) * 0.10 + (((rep.clamp(-100, 100) + 100) as f32) / 200.0) * 0.10).clamp(0.40, 0.60)`
   - `effective_sell_price(base_buy, rep, cha) = ((base_buy as f32) * resale_ratio(rep, cha)).round().max(1.0) as u32`
   - Reputation thresholds: `rep >= 50` unlocks exclusive regional quest; `rep <= -50` makes regional town guards hostile to player.
   - Merchant restock: triggers when `clock.day.saturating_sub(merchant.last_restock_day) >= 3`.
4. **Blacksmith Upgrades (`+1..=+5`)**:
   - `MAX_UPGRADE_LEVEL: u8 = 5`.
   - Upgraded weapon damage: `base_damage + ((base_damage as f32 * 0.15 * upgrade_level as f32).round() as u32).max(2 * u32::from(upgrade_level))`.
5. **Combat Constants**:
   - Dodge Roll: stamina cost `22.0`, duration `0.28 s`, strict i-frame window **`0.25 s`**.
   - Sprint: speed multiplier `1.45×`, stamina drain `16.0 / s`; stamina regen `22.0 / s` after `0.6 s` idle delay.
   - Weapon Combo: 3 hits (`1.0×`, `1.15×`, `1.35×`), combo window `0.55 s`, per-swing `hit_entities` deduplication.
   - Block / Parry: Block mitigates `65%` physical damage (`12.0` stamina on hit); timed Parry window `0.18 s` mitigates `100%`, `0` stamina, staggers attacker `0.8 s` (`1.5×` riposte bonus).
   - Enemy heavy telegraph: **`0.40..=0.70 s`** wind-up before hitbox activates; Hitstop: **`0.040 s` (`40 ms`)**; Backstab (rear `120°` arc): `+60%` damage.
   - Elemental/Class synergies: Arcanist `Lightning` in `Weather::Rain` = `+35%` damage; Templar vs `undead` = `+35%` damage; `Bleed` = `3` ticks × `4` dmg (`1 s` interval); `Lifesteal` = `15%` damage dealt healed.
6. **WorldClock & Schedules**:
   - `SECONDS_PER_GAME_DAY = 1080.0` (`18 minutes`, within `16–20 min` PRD spec; `45.0 s` per in-game hour).
   - Phases: `Dawn` (`05..08`), `Day` (`08..18`), `Dusk` (`18..21`), `Night` (`21..24` and `00..05`).
   - NPC Hourly Schedule Slots: `06..08` `WakeAndCommute`, `08..18` `WorkOrPatrol` (merchants OPEN), `18..22` `Tavern`, `22..06` `SleepAtHome` (merchants CLOSED outside `08..18`).
7. **Player Death Flow**: At `HP == 0`, enter `AppState::GameOver` offering `LoadLastSave` or `RespawnAtInn` (Oakhaven Inn, full vitals, `-10%` gold).
8. **Companion Constants**: Max `1` active field companion; >= 2 recruitable (`ser_kaelen`, `lyra_ashvale`); 4 gear slots (`Weapon`, `Armor`, `Offhand`, `Accessory`); 4 stances (`FollowAssist`, `Aggressive`, `Defensive`, `HoldPosition`); loyalty `0..=100` (personal quest unlocks at `>= 50`); at `0 HP` enters `KnockedOut` (revives when combat ends or potion used).

### 2. Data-Driven RON Schemas (`assets/data/*.ron`)
All RON structs derive `Serialize, Deserialize, Debug, Clone` with `#[serde(deny_unknown_fields)]` and strong newtype IDs (`ItemId`, `EnemyId`, `QuestId`, `NpcId`, `DialogueId`, `RecipeId`, `RegionId`, `ClassId`, `SkillId`, `CompanionId`).

Exact PRD §4.3 compatibility required in `assets/data/items.ron` and `assets/data/quests.ron`:
- `assets/data/items.ron`: RON list `[ ... ]` containing `"sunforged_blade"` matching PRD §4.3 fields (`id`, `name`, `rarity: Rare`, `kind: Weapon(damage: 24, stamina_cost: 12, range: 30.0, bonus: FireDamage(6))`, `buy_price: 450`, `sell_price: 210`) plus Armor, Shield/Offhand, Accessory, Consumable (HealthPotion, ManaPotion, Torch), and Material items across all 4 rarity tiers (`Common`, `Uncommon`, `Rare`, `Epic`).
- `assets/data/quests.ron`: RON list `[ ... ]` containing `"sq_millers_cellar"` matching PRD §4.3 fields (`id: "sq_millers_cellar"`, `title: "Bayangan di Gudang Kincir"`, `is_main_quest: false`, `region: "Oakhaven"`, `objectives: [Kill(enemy_id: "crypt_rat", count: 6), TalkTo(npc_id: "miller_bram")]`, `rewards: (xp: 180, gold: 95, reputation: [("Oakhaven", 10)])`) plus `1` Main Quest (`mq_forged_in_exile`) and at least `2` additional Side Quests (including a high-reputation exclusive quest & companion personal quest).
- Additional files: `enemies.ron` (incl. `goblin`, `crypt_rat`, `shadow_stalker`, `wraith`, `bandit`, `town_guard`, `skeleton_knight`, `crypt_warden_boss`, `rift_lord`), `npcs.ron` (incl. `miller_bram`, `merchant_tomas`, `blacksmith_doran`, `vesper_nightbroker`, `captain_aldric`, `innkeeper_mara`), `dialogues.ron` (with `AttrCheck { attr: Intelligence, min: 4 }` peaceful negotiation branch), `recipes.ron` (blacksmith `+1..+5` upgrade costs + forging recipes), `classes.ron` (4 archetypes), `skills.ron` (16 active skills + skill tree nodes), `companions.ron` (`ser_kaelen`, `lyra_ashvale`), `regions.ron` (`Oakhaven`, `AshwoodWilds`, `SunkenCrypt`, `EndlessRift`).

### 3. Versioned Atomic `bincode` Save Contract (`src/save/`)
```rust
pub const SAVE_MAGIC: [u8; 4] = *b"EXFG";
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveSlot { Manual1, Manual2, Manual3, Auto }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SaveFile {
    pub magic: [u8; 4],
    pub version: u32,
    pub payload: SavePayload,
}
```
- Sans-IO encode/decode functions: `encode_save(&SaveFile, impl Write) -> Result<(), SaveError>` and `decode_save(impl Read) -> Result<SaveFile, SaveError>` using `bincode::serde::encode_into_std_write` / `decode_from_std_read` with `bincode::config::standard()` (`bincode = "=2.0.1"`).
- Atomic file writer: write to `<slot>.tmp` inside same directory via `BufWriter`, call `writer.flush()?`, call `file.sync_all()?`, then `fs::rename(tmp, target)?`.
- Validates `magic == SAVE_MAGIC` and `version == SAVE_VERSION` (returning `SaveError::InvalidMagic` / `SaveError::UnsupportedVersion`, never panicking).

### 4. Stable Opaque-Box E2E Contract (`exiled_forge::e2e_api` + CLI)
So the **E2E Testing Track** (`e2e/`) and **Implementation Track** (`src/`) compile and run seamlessly against a shared opaque-box boundary without coupling E2E tests to internal ECS components:

1. **CLI Verification Modes** (`exiled-forge` binary):
   - `exiled-forge --headless-smoke --ticks <N>`: boots the full headless game (`MinimalPlugins` + `StatesPlugin` + full gameplay plugins + real `assets/`), steps `<N>` fixed ticks, prints JSON summary `{ "ok": true, "ticks": N, "startup_ms": ..., "rss_mb": ..., "active_chunks": ... }`, exits `0`.
   - `exiled-forge --validate-assets`: loads and validates all `assets/data/*.ron` (including referential integrity) and `assets/maps/**/*.ldtk` + checks required sprites/audio files exist, exits `0` on valid or non-zero on error.
2. **Rust Opaque-Box Driver (`exiled_forge::e2e_api::GameDriver`)**:
   A thin wrapper around the real Bevy `App` (`MinimalPlugins` + `StatesPlugin` + real `ExiledForgeHeadlessPlugin`, zero mocked gameplay logic!) providing user-level actions and user-observable queries:
   - Lifecycle: `GameDriver::new(assets_dir: &Path, save_dir: &Path) -> Result<Self, String>`, `start_new_game(class: &str) -> Result<(), String>`, `step_ticks(n: u32)`, `step_seconds(secs: f32)`, `app_state() -> AppStateName`, `set_pause(paused: bool)`, `trigger_suspend()`, `trigger_resume()`.
   - Input & Movement: `set_move_input(dx: f32, dy: f32)`, `set_touch_joystick(finger_id: u64, dx: f32, dy: f32)`, `press_touch_button(finger_id: u64, button: &str)`, `release_touch(finger_id: u64)`, `set_sprint(active: bool)`, `trigger_dodge()`, `trigger_attack()`, `set_block(active: bool)`, `use_hotbar_skill(slot: usize)`, `use_hotbar_consumable(slot: usize)`, `rebind_action(action: &str, key: &str) -> Result<(), String>`.
   - Combat & Entities: `player_snapshot() -> PlayerSnapshot` (pos, hp, max_hp, stamina, max_stamina, mana, max_mana, level, xp, xp_next, gold, attributes, unspent_attr_points, unspent_skill_points, class_id, is_dodging, is_invulnerable, torch_lit, active_hotbar), `nearby_enemies() -> Vec<EnemySnapshot>`, `hitstop_remaining_ms() -> f32`, `recent_damage_numbers() -> Vec<u32>`, `last_combat_events() -> Vec<String>`, `allocate_attribute(attr: &str) -> Result<(), String>`, `unlock_skill(skill_id: &str) -> Result<(), String>`.
   - Inventory, Equipment, Shop & Blacksmith: `inventory_items() -> Vec<ItemStackSnapshot>`, `equipped_items() -> EquipmentSnapshot`, `equip_item(item_id: &str) -> Result<(), String>`, `interact_merchant(npc_id: &str) -> Result<ShopSnapshot, String>`, `buy_item(npc_id: &str, item_id: &str) -> Result<(), String>`, `sell_item(npc_id: &str, item_id: &str) -> Result<(), String>`, `upgrade_weapon(item_id: &str) -> Result<u8, String>`, `craft_recipe(recipe_id: &str) -> Result<(), String>`.
   - Living World: `world_clock() -> ClockSnapshot` (day, hour, minute, phase, ambient_light_intensity), `advance_game_hours(hours: f32)`, `npc_snapshot(npc_id: &str) -> Option<NpcSnapshot>` (pos, activity, shop_open, alive), `weather() -> String`, `set_weather_for_test(weather: &str)` *(wait — opaque-box: advance weather timer or read current weather; allow `advance_game_hours` / deterministic seed `GameDriver::new_with_seed` so no cheat hooks exist!)*, `active_chunk_count() -> usize`, `loaded_chunk_coords() -> Vec<(i32, i32)>`, `region_reputation(region: &str) -> i32`, `faction_skirmish_count() -> u32`.
   - Companion & Narrative: `recruit_companion(companion_id: &str) -> Result<(), String>`, `swap_active_companion(companion_id: &str) -> Result<(), String>`, `active_companion() -> Option<CompanionSnapshot>`, `benched_companions() -> Vec<CompanionSnapshot>`, `set_companion_stance(stance: &str) -> Result<(), String>`, `equip_companion_item(slot: &str, item_id: &str) -> Result<(), String>`, `revive_companion_with_potion() -> Result<(), String>`, `start_dialogue(npc_id: &str) -> Result<DialogueSnapshot, String>`, `choose_dialogue_option(index: usize) -> Result<DialogueSnapshot, String>`, `quest_status(quest_id: &str) -> Option<QuestSnapshot>`.
   - Dungeons & Save & Audio: `enter_handcrafted_dungeon(dungeon_id: &str) -> Result<DungeonSnapshot, String>`, `enter_procedural_dungeon(seed: u64) -> Result<DungeonSnapshot, String>`, `exit_dungeon() -> Result<(), String>`, `pull_dungeon_lever(lever_id: &str) -> Result<(), String>`, `inspect_lore_note(note_id: &str) -> Result<String, String>`, `save_game(slot: &str) -> Result<(), String>`, `load_game(slot: &str) -> Result<(), String>`, `list_saves() -> Vec<SaveSlotInfo>`, `audio_state() -> AudioSnapshot` (current_bgm, active_ambience, recent_sfx_count).

*(Implementation Milestones populate `e2e_api` incrementally as each milestone lands; methods for future milestones return `Err("unimplemented in current milestone")` until their milestone completes, so `e2e/` compiles against the exact contract from M1 onward while failing tests cleanly for not-yet-implemented milestones!)*

---

## Code Layout & Write Ownership

### Canonical Repository Layout
```text
exiled-forge/
├── Cargo.toml
├── .cargo/config.toml
├── .gitignore
├── PROJECT.md                       # Project Orchestrator
├── TEST_INFRA.md                    # E2E Testing Track Orchestrator
├── TEST_READY.md                    # E2E Testing Track Orchestrator
├── scripts/
│   ├── bootstrap_env.sh
│   ├── generate_assets.py
│   └── build_android.sh
├── android/                         # Gradle GameActivity project (arm64-v8a)
├── assets/
│   ├── data/                        # RON files (items, enemies, quests, npcs, dialogues, recipes, classes, skills, companions, regions)
│   ├── maps/                        # overworld.ldtk + dungeons/sunken_crypt.ldtk
│   ├── sprites/                     # 16-bit pixel art sheets/atlases/icons/UI
│   └── audio/                       # Offline OGG/WAV BGM, SFX, ambience
├── src/
│   ├── main.rs                      # Thin desktop/CLI entry
│   ├── lib.rs                       # Crate root, #[bevy_main] Android entry, plugins
│   ├── e2e_api.rs                   # Thin opaque-box GameDriver facade over real Bevy App
│   ├── core/                        # AppState, GameSet, 480x270 viewport, input + multi-touch, lifecycle
│   ├── data/                        # RON schemas, newtype IDs, loader, referential integrity
│   ├── world/                       # LDtk + 32x32 streaming, WorldClock, 2D lighting, NPC schedules, weather, ecosystem, dungeons
│   ├── gameplay/                    # combat/, rpg/, companion/, narrative/
│   ├── save/                        # Versioned atomic bincode =2.0.1 persistence
│   ├── audio/                       # BGM, SFX, weather ambience
│   └── ui/                          # Native Bevy UI screens, HUD, >=48dp touch controls
├── tests/                           # Implementation Track unit/milestone integration tests
└── e2e/                             # E2E Testing Track standalone suite (excluded from root Cargo workspace)
    ├── Cargo.toml                   # Standalone crate depending on `exiled_forge = { path = ".." }`
    ├── run_e2e.sh                   # Supports --tier 1|2|3|4|all and exits 0 iff all selected tests pass
    └── tests/                       # tier1_features.rs, tier2_boundaries.rs, tier3_cross_feature.rs, tier4_scenarios.rs
```

### Strict Write Ownership (Zero Parallel Conflict)
- **Implementation Track (`M1`–`M5`)**: Owns `Cargo.toml`, `.cargo/`, `.gitignore`, `scripts/`, `android/`, `assets/`, `src/`, `tests/`. MUST NOT edit `e2e/`, `TEST_INFRA.md`, or `TEST_READY.md`.
- **E2E Testing Track (`E2E`)**: Owns `TEST_INFRA.md`, `TEST_READY.md`, `e2e/`. MUST NOT edit `src/`, `assets/`, `android/`, root `Cargo.toml`, or `tests/`.
- **Final Milestone (`M6`)**: Phase 1 fixes `src/`/`assets/`/`android/` to pass `e2e/run_e2e.sh` (without weakening E2E tests!); Phase 2 (Tier 5) adds adversarial tests to `e2e/tests/tier5_adversarial.rs` (or `tests/`) and fixes discovered bugs in `src/`.
- **Metadata only**: `.agents/teamwork/<agent_folder>/` holds ONLY `.md` coordination artifacts (never source/tests/data).

---

## Canonical Build, Test & Verification Commands

1. **One-Time Environment Bootstrap (M1)**:
   ```bash
   bash scripts/bootstrap_env.sh
   ```
2. **Milestone Fast Gate (Every Milestone M1–M6)**:
   ```bash
   cargo check --all-targets
   CARGO_BUILD_WARNINGS=deny cargo clippy --all-targets
   cargo test
   ```
3. **Asset & Visual Smoke Check**:
   ```bash
   cargo run -- --validate-assets
   cargo run -- --headless-smoke --ticks 120
   DISPLAY=:99 cargo run -- --render-smoke /tmp/exiled_forge_smoke.png   # software Vulkan (lavapipe) on Xvfb :99
   python3 /home/antigravity/.gemini/skills/antislop-human/contrast-check.py ...
   ```
4. **Android Cross-Compile & APK Verification (M1, M5, M6)**:
   ```bash
   bash scripts/build_android.sh
   # Builds arm64-v8a libexiled_forge.so via cargo-ndk, bundles libc++_shared.so + assets/,
   # builds APK via Gradle, verifies via aapt2 dump badging + apksigner verify + APK size < 150 MB
   ```
5. **E2E Test Suite (once `TEST_READY.md` published)**:
   ```bash
   bash e2e/run_e2e.sh --tier 1
   bash e2e/run_e2e.sh --tier 2
   bash e2e/run_e2e.sh --tier 3
   bash e2e/run_e2e.sh --tier 4
   bash e2e/run_e2e.sh --all
   ```
