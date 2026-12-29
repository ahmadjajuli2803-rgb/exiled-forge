use std::collections::{HashSet, VecDeque};
use std::path::Path;

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::world::ldtk::{TILE_SIZE_PX, load_ldtk_chunks};

#[derive(Debug, Clone)]
pub struct DungeonTrap {
    pub trap_id: String,
    pub pos: Vec2,
    pub damage: u32,
    pub cooldown: f32,
}

#[derive(Debug, Clone)]
pub struct DungeonLoreNote {
    pub note_id: String,
    pub text: String,
    pub pos: Vec2,
}

#[derive(Debug, Clone)]
pub struct DungeonLever {
    pub lever_id: String,
    pub door_id: String,
    pub pos: Vec2,
}

#[derive(Debug, Clone)]
pub struct DungeonSpawn {
    pub enemy_id: String,
    pub pos: Vec2,
    pub is_boss: bool,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct DungeonProgress {
    pub pulled_levers: HashSet<String>,
    pub unlocked_secret_doors: HashSet<String>,
    pub defeated_bosses: HashSet<String>,
    pub opened_chests: HashSet<String>,
}

#[derive(Resource, Debug, Clone)]
pub struct ActiveDungeon {
    pub dungeon_id: String,
    pub is_procedural: bool,
    pub seed: Option<u64>,
    pub level_scale: u32,
    pub room_count: usize,
    pub layout_hash: u64,
    pub connected_entry_to_boss: bool,
    pub grid_w: usize,
    pub grid_h: usize,
    pub grid: Vec<i32>,
    pub spawn_pos: Vec2,
    pub return_overworld_pos: Vec2,
    pub traps: Vec<DungeonTrap>,
    pub traps_detected: usize,
    pub levers: Vec<DungeonLever>,
    pub lore_notes: Vec<DungeonLoreNote>,
    pub wall_torches: Vec<Vec2>,
    pub spawns: Vec<DungeonSpawn>,
    pub boss_defeated: bool,
}

impl ActiveDungeon {
    pub fn is_solid_at(&self, pos: Vec2) -> bool {
        let tx = (pos.x / TILE_SIZE_PX).floor() as i32;
        let ty = (pos.y / TILE_SIZE_PX).floor() as i32;
        if tx < 0 || ty < 0 {
            return true;
        }
        let (ux, uy) = (tx as usize, ty as usize);
        if ux >= self.grid_w || uy >= self.grid_h {
            return true;
        }
        self.grid
            .get(uy * self.grid_w + ux)
            .copied()
            .unwrap_or(1)
            == 1
    }

    pub fn unlock_secret_door_tiles(&mut self) {
        if self.dungeon_id == "sunken_crypt" {
            for tx in [20usize, 21] {
                let idx = 7 * self.grid_w + tx;
                if let Some(cell) = self.grid.get_mut(idx) {
                    *cell = 0;
                }
            }
        }
    }
}

fn fnv1a_grid(grid: &[i32]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &cell in grid {
        hash ^= (cell & 0xff) as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn bfs_connected(grid: &[i32], w: usize, h: usize, start: (usize, usize), goal: (usize, usize)) -> bool {
    let mut visited = vec![false; w * h];
    let mut q = VecDeque::new();
    let s_idx = start.1 * w + start.0;
    if grid.get(s_idx).copied().unwrap_or(1) == 1 {
        return false;
    }
    visited[s_idx] = true;
    q.push_back(start);
    while let Some((x, y)) = q.pop_front() {
        if (x, y) == goal {
            return true;
        }
        for (dx, dy) in [(1i32, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let (ux, uy) = (nx as usize, ny as usize);
            let idx = uy * w + ux;
            if !visited[idx] && grid[idx] == 0 {
                visited[idx] = true;
                q.push_back((ux, uy));
            }
        }
    }
    false
}

pub fn load_handcrafted_dungeon(
    assets_dir: &Path,
    dungeon_id: &str,
    return_overworld_pos: Vec2,
    progress: &DungeonProgress,
    is_shadowblade: bool,
) -> Result<ActiveDungeon, String> {
    #[cfg(target_os = "android")]
    let chunks = {
        let _ = assets_dir;
        if dungeon_id == "sunken_crypt" {
            crate::world::ldtk::load_ldtk_chunks_from_android_apk(
                c"maps/dungeons/sunken_crypt.ldtk",
                "maps/dungeons/sunken_crypt.ldtk",
            )?
        } else {
            return Err(format!("unknown android dungeon '{dungeon_id}'"));
        }
    };
    #[cfg(not(target_os = "android"))]
    let chunks = {
        let path = assets_dir
            .join("maps")
            .join("dungeons")
            .join(format!("{dungeon_id}.ldtk"));
        load_ldtk_chunks(&path)?
    };
    let chunk = chunks
        .values()
        .next()
        .ok_or_else(|| format!("dungeon '{dungeon_id}' has no levels"))?;

    let mut spawn_pos = Vec2::new(80.0, 240.0);
    let mut traps = Vec::new();
    let mut levers = Vec::new();
    let mut lore_notes = Vec::new();
    let mut wall_torches = Vec::new();
    let mut spawns = Vec::new();

    for ent in &chunk.entities {
        match ent.identifier.as_str() {
            "PlayerSpawn" => spawn_pos = ent.world_px,
            "WallTorch" => wall_torches.push(ent.world_px),
            "FloorTrap" | "ArrowTrap" => {
                let trap_id = ent
                    .fields
                    .get("trap_id")
                    .cloned()
                    .unwrap_or_else(|| format!("trap_{}", traps.len()));
                let damage = ent
                    .fields
                    .get("damage")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(14);
                traps.push(DungeonTrap {
                    trap_id,
                    pos: ent.world_px,
                    damage,
                    cooldown: 0.0,
                });
            }
            "PuzzleLever" => {
                let lever_id = ent
                    .fields
                    .get("lever_id")
                    .cloned()
                    .unwrap_or_else(|| format!("lever_{}", levers.len()));
                let door_id = ent
                    .fields
                    .get("unlocks")
                    .cloned()
                    .unwrap_or_else(|| "secret_vault_door".to_owned());
                levers.push(DungeonLever {
                    lever_id,
                    door_id,
                    pos: ent.world_px,
                });
            }
            "LoreNote" => {
                let note_id = ent
                    .fields
                    .get("note_id")
                    .cloned()
                    .unwrap_or_else(|| format!("note_{}", lore_notes.len()));
                let text = ent
                    .fields
                    .get("text")
                    .cloned()
                    .unwrap_or_else(|| "Weathered ink marks the stones of the lower vault.".to_owned());
                lore_notes.push(DungeonLoreNote {
                    note_id,
                    text,
                    pos: ent.world_px,
                });
            }
            "EnemySpawn" => {
                let enemy_id = ent
                    .fields
                    .get("enemy_id")
                    .cloned()
                    .unwrap_or_else(|| "skeleton_knight".to_owned());
                spawns.push(DungeonSpawn {
                    enemy_id,
                    pos: ent.world_px,
                    is_boss: false,
                });
            }
            "BossSpawn" => {
                let enemy_id = ent
                    .fields
                    .get("enemy_id")
                    .cloned()
                    .unwrap_or_else(|| "crypt_warden_boss".to_owned());
                spawns.push(DungeonSpawn {
                    enemy_id,
                    pos: ent.world_px,
                    is_boss: true,
                });
            }
            _ => {}
        }
    }

    let boss_defeated = progress.defeated_bosses.contains(dungeon_id);
    let mut dungeon = ActiveDungeon {
        dungeon_id: dungeon_id.to_owned(),
        is_procedural: false,
        seed: None,
        level_scale: 1,
        room_count: 4,
        layout_hash: fnv1a_grid(&chunk.grid),
        connected_entry_to_boss: true,
        grid_w: chunk.grid_w,
        grid_h: chunk.grid_h,
        grid: chunk.grid.clone(),
        spawn_pos,
        return_overworld_pos,
        traps_detected: if is_shadowblade { traps.len() } else { 0 },
        traps,
        levers,
        lore_notes,
        wall_torches,
        spawns,
        boss_defeated,
    };

    if !progress.unlocked_secret_doors.is_empty() {
        dungeon.unlock_secret_door_tiles();
    }
    Ok(dungeon)
}

pub fn generate_procedural_dungeon(
    seed: u64,
    player_level: u32,
    return_overworld_pos: Vec2,
    is_shadowblade: bool,
) -> ActiveDungeon {
    let mut rng = StdRng::seed_from_u64(seed);
    let w = 64usize;
    let h = 48usize;
    let mut grid = vec![1i32; w * h];
    let room_count = rng.random_range(5usize..=8);

    let mut centers = Vec::with_capacity(room_count);
    for i in 0..room_count {
        let rw = if i == 0 {
            rng.random_range(8usize..=10)
        } else {
            rng.random_range(6usize..=9)
        };
        let rh = if i == 0 {
            rng.random_range(6usize..=8)
        } else {
            rng.random_range(5usize..=8)
        };
        let base_x = 4 + (i * ((w - 16) / room_count.max(1)));
        let cx = base_x.min(w - rw - 2);
        let cy = rng.random_range(6usize..=(h - rh - 6));
        for y in cy..(cy + rh) {
            for x in cx..(cx + rw) {
                grid[y * w + x] = 0;
            }
        }
        let center = if i == 0 {
            (cx + 2, cy + rh / 2)
        } else {
            (cx + rw / 2, cy + rh / 2)
        };
        centers.push(center);
    }

    for pair in centers.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        let (min_x, max_x) = (x0.min(x1), x0.max(x1));
        for x in min_x..=max_x {
            grid[y0 * w + x] = 0;
            grid[(y0 + 1).min(h - 2) * w + x] = 0;
        }
        let (min_y, max_y) = (y0.min(y1), y0.max(y1));
        for y in min_y..=max_y {
            grid[y * w + x1] = 0;
            grid[y * w + (x1 + 1).min(w - 2)] = 0;
        }
    }

    let entry = centers[0];
    let boss = centers[centers.len() - 1];
    let connected = bfs_connected(&grid, w, h, entry, boss);
    let spawn_pos = Vec2::new(
        entry.0 as f32 * TILE_SIZE_PX + 8.0,
        entry.1 as f32 * TILE_SIZE_PX + 8.0,
    );

    let mut spawns = Vec::new();
    let entry_enemy = if rng.random_bool(0.5) {
        "skeleton_knight"
    } else {
        "goblin"
    };
    spawns.push(DungeonSpawn {
        enemy_id: entry_enemy.to_owned(),
        pos: spawn_pos + Vec2::new(48.0, 0.0),
        is_boss: false,
    });
    for &(cx, cy) in &centers[1..centers.len() - 1] {
        let pos = Vec2::new(cx as f32 * TILE_SIZE_PX, cy as f32 * TILE_SIZE_PX);
        let enemy_id = if rng.random_bool(0.5) {
            "skeleton_knight"
        } else {
            "goblin"
        };
        spawns.push(DungeonSpawn {
            enemy_id: enemy_id.to_owned(),
            pos,
            is_boss: false,
        });
    }
    spawns.push(DungeonSpawn {
        enemy_id: "rift_lord".to_owned(),
        pos: Vec2::new(boss.0 as f32 * TILE_SIZE_PX, boss.1 as f32 * TILE_SIZE_PX),
        is_boss: true,
    });

    let traps = vec![DungeonTrap {
        trap_id: format!("rift_trap_{seed}"),
        pos: spawn_pos + Vec2::new(0.0, 32.0),
        damage: 10 + player_level * 2,
        cooldown: 0.0,
    }];

    ActiveDungeon {
        dungeon_id: format!("endless_rift_{seed}"),
        is_procedural: true,
        seed: Some(seed),
        level_scale: player_level.max(1),
        room_count,
        layout_hash: fnv1a_grid(&grid),
        connected_entry_to_boss: connected,
        grid_w: w,
        grid_h: h,
        grid,
        spawn_pos,
        return_overworld_pos,
        traps_detected: if is_shadowblade { traps.len() } else { 0 },
        traps,
        levers: Vec::new(),
        lore_notes: Vec::new(),
        wall_torches: vec![spawn_pos + Vec2::new(0.0, -32.0)],
        spawns,
        boss_defeated: false,
    }
}
