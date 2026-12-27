---
name: exiled-forge-rpg
description: >-
  Project architecture, constraints, and milestone verification rules for Exiled Forge,
  an offline 2D Open-World Pixel RPG built with Rust and Bevy ECS. Use on every coding,
  architecture, asset-pipeline, save-system, or review task in the Exiled Forge repository.
---

# Exiled Forge — Project Rules & Architecture Skill

**Exiled Forge** is a 100% offline 2D Open-World Pixel RPG built in **Rust** with **Bevy ECS**.
Always combine this skill with the companion workspace skills installed alongside it:

- [bevy-ecs](../bevy-ecs/SKILL.md) — Bevy ECS architecture, schedules, observers, and headless `App` tests.
- [bevy-genre-open-world](../bevy-genre-open-world/SKILL.md) — Cell/region streaming (`PlayerCell`, `Resident`, `Active`) ordered in explicit chains.
- [rust-skills](../rust-skills/SKILL.md) — Idiomatic Rust (2024 edition), ownership, error handling, `serde`, and performance rules.

---

## 1. Non-Negotiable Technical Constraints

| Area | Requirement | Enforcement Rule |
|---|---|---|
| **Engine & Architecture** | **Rust + Bevy ECS** | Model gameplay as modular Bevy `Plugin`s, pure-data `Component`s, `Resource`s, and explicitly ordered `SystemSet`s / `.chain()` where order matters. Always check the pinned `bevy` version in `Cargo.toml`. |
| **Offline-First** | **100% Offline** | Zero network calls, zero online DRM, zero telemetry, zero remote asset fetching at runtime. Everything runs locally from disk. |
| **Frame Rate** | **60 FPS Target** | Run deterministic gameplay simulation on `FixedUpdate` (60 Hz) or `time.delta_secs()`. Avoid per-frame heap allocations, unbounded queries, or synchronous disk I/O inside frame update systems. |
| **Memory Budget** | **RAM <= 500 MB** | Stream open-world regions by cell/chunk, despawn or deactivate distant entities, share sprite atlases, and keep loaded asset footprints strictly bounded. |
| **Rendering** | **Pixel-Perfect `480×270`** | Render gameplay to a crisp `480×270` virtual canvas with nearest-neighbor sampling (`ImagePlugin::default_nearest()`), integer upscaling (letterboxed/pillarboxed cleanly to host window), and pixel-snapped camera/transform coordinates to prevent sub-pixel shimmer. |
| **Data-Driven Content** | **RON + LDtk** | Store RPG tables (items, crafting/forging recipes, stats, enemies, dialogue, quests, loot) as **RON** under `assets/data/`. Store overworld maps, tiles, collision layers, and entity spawn markers as **LDtk** under `assets/maps/`. Never hardcode content tables inside Rust systems. |
| **Offline Save System** | **`bincode` Serialization** | Serialize save slots offline with `serde` + `bincode`. Include an explicit save format version header, validate on load, and write atomically (write temp file → flush → rename) so crashes never corrupt player saves. |

---

## 2. Canonical Directory Layout

Keep project modules and data cleanly separated from Milestone 1 onward:

```text
exiled-forge/
├── .agents/skills/          # Workspace agent skills (bevy-ecs, bevy-genre-open-world, rust-skills, exiled-forge-rpg)
├── assets/
│   ├── data/                # RON data definitions (items.ron, recipes.ron, enemies.ron, quests.ron, ...)
│   ├── maps/                # LDtk world & region maps (.ldtk and linked tilesets)
│   ├── sprites/             # Pixel-art sprite sheets & atlases (nearest-neighbor)
│   └── audio/               # Offline SFX & chiptune/ambient music
├── src/
│   ├── main.rs              # App bootstrap (pixel-perfect 480x270 setup + plugin registration)
│   ├── core/                # AppState, fixed timestep sets, pixel-perfect camera/viewport
│   ├── world/               # LDtk loading, open-world region/cell streaming
│   ├── gameplay/            # Player movement, combat, forging/crafting, inventory, quests, AI
│   ├── data/                # RON schema structs, loaders, and validation
│   ├── save/                # Versioned bincode offline save/load persistence
│   └── ui/                  # Crisp pixel-aligned HUD, inventory, forge & dialogue UI
└── Cargo.toml
```

---

## 3. Data-Driven & Open-World Rules

1. **RON Schema Discipline (`assets/data/`):**
   - Every RON schema derives `Serialize`, `Deserialize`, and `Debug`, and uses strong newtype IDs (e.g., `ItemId`, `RecipeId`, `RegionId`) rather than raw `String` lookups in hot loops.
   - Add unit tests that parse real files in `assets/data/` and assert referential integrity (e.g., every crafting recipe references valid item IDs).
2. **LDtk World Streaming (`assets/maps/`):**
   - Follow `bevy-genre-open-world`: track `PlayerCell` as a `Resource`, tag streamable actors with region/cell membership, and run cell-update → activation/deactivation in one ordered `.chain()`.
   - Keep only active and immediate-neighbor regions resident in memory so RSS stays well under **500 MB**.
3. **Pixel-Perfect `480×270` Pipeline:**
   - Default texture sampler must be nearest-neighbor (`ImagePlugin::default_nearest()`).
   - Keep gameplay logic in floating-point world units, and snap rendered camera/sprite positions to integer pixels on the `480×270` render target.
4. **Offline `bincode` Save Safety:**
   - Wrap save payloads in a versioned envelope (`SaveFile { magic, version, payload }`) so future milestones can migrate saves cleanly.
   - Round-trip test save/load serialization (`bincode` encode → decode → equality check) in `cargo test`.

---

## 4. Mandatory Milestone Verification Gate

Before marking **any** milestone or feature task complete, run and verify **both** commands with zero errors:

```bash
cargo check --all-targets
cargo test
```

Additional checklist before committing a milestone:
- [ ] All new gameplay logic has headless Bevy `App` unit/integration tests covering ECS schedule execution (catching query conflicts like `B0001` early).
- [ ] All RON definitions under `assets/data/` parse cleanly in tests.
- [ ] Offline `bincode` save/load round-trip tests pass (once the save module exists).
- [ ] No network/online crates or runtime HTTP calls introduced.
- [ ] Memory footprint (<= 500 MB) and 60 FPS frame-time discipline preserved (no per-frame allocations or heavy unthrottled spawns in hot systems).
