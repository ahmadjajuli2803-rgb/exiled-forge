use std::collections::HashMap;
use std::fs;
use std::path::Path;

use bevy::prelude::*;
use serde_json::Value;

pub const TILE_SIZE_PX: f32 = 16.0;
pub const CHUNK_TILES: usize = 32;
pub const CHUNK_SIZE_PX: f32 = 512.0;

#[derive(Debug, Clone)]
pub struct MapEntity {
    pub identifier: String,
    pub local_px: Vec2,
    pub world_px: Vec2,
    pub fields: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct LoadedChunk {
    pub cell: IVec2,
    pub region: String,
    pub grid_w: usize,
    pub grid_h: usize,
    pub grid: Vec<i32>,
    pub entities: Vec<MapEntity>,
}

impl LoadedChunk {
    pub fn is_solid_tile(&self, tx: i32, ty: i32) -> bool {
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
}

#[derive(Resource, Debug, Clone)]
pub struct OverworldMap {
    pub chunks: HashMap<IVec2, LoadedChunk>,
    pub spawn_pos: Vec2,
}

impl OverworldMap {
    pub fn from_chunks(map: HashMap<IVec2, LoadedChunk>) -> Self {
        let spawn_pos = map
            .values()
            .flat_map(|c| c.entities.iter())
            .find(|e| e.identifier == "PlayerSpawn")
            .map(|e| e.world_px)
            .unwrap_or(Vec2::new(256.0, 256.0));
        Self {
            chunks: map,
            spawn_pos,
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let map = load_ldtk_chunks(path)?;
        Ok(Self::from_chunks(map))
    }

    #[cfg(target_os = "android")]
    pub fn load_from_android_apk() -> Result<Self, String> {
        let map = load_ldtk_chunks_from_android_apk(c"maps/overworld.ldtk", "maps/overworld.ldtk")?;
        Ok(Self::from_chunks(map))
    }

    pub fn is_solid_at(&self, pos: Vec2) -> bool {
        let cell = chunk_cell_for_pos(pos);
        let Some(chunk) = self.chunks.get(&cell) else {
            return true;
        };
        let local_x = pos.x - (cell.x as f32) * CHUNK_SIZE_PX;
        let local_y = pos.y - (cell.y as f32) * CHUNK_SIZE_PX;
        let tx = (local_x / TILE_SIZE_PX).floor() as i32;
        let ty = (local_y / TILE_SIZE_PX).floor() as i32;
        chunk.is_solid_tile(tx, ty)
    }

    pub fn region_at(&self, pos: Vec2) -> &str {
        let cell = chunk_cell_for_pos(pos);
        self.chunks
            .get(&cell)
            .map(|c| c.region.as_str())
            .unwrap_or("Oakhaven")
    }
}

pub fn chunk_cell_for_pos(pos: Vec2) -> IVec2 {
    IVec2::new(
        (pos.x / CHUNK_SIZE_PX).floor() as i32,
        (pos.y / CHUNK_SIZE_PX).floor() as i32,
    )
}

pub fn load_ldtk_chunks(path: &Path) -> Result<HashMap<IVec2, LoadedChunk>, String> {
    let raw = fs::read_to_string(path)
        .map_err(|err| format!("failed to read LDtk map {}: {err}", path.display()))?;
    parse_ldtk_chunks_str(&raw, &path.display().to_string())
}

#[cfg(target_os = "android")]
pub fn load_ldtk_chunks_from_android_apk(
    rel: &std::ffi::CStr,
    label: &str,
) -> Result<HashMap<IVec2, LoadedChunk>, String> {
    use std::io::Read;

    let app = bevy::android::ANDROID_APP
        .get()
        .ok_or_else(|| "android_app unavailable for LDtk load".to_owned())?;
    let mut asset = app
        .asset_manager()
        .open(rel)
        .ok_or_else(|| format!("android apk map missing: {label}"))?;
    let mut raw = String::new();
    asset
        .read_to_string(&mut raw)
        .map_err(|err| format!("failed reading android LDtk map {label}: {err}"))?;
    parse_ldtk_chunks_str(&raw, label)
}

pub fn parse_ldtk_chunks_str(raw: &str, label: &str) -> Result<HashMap<IVec2, LoadedChunk>, String> {
    let json: Value = serde_json::from_str(raw)
        .map_err(|err| format!("failed to parse LDtk JSON {label}: {err}"))?;
    let levels = json
        .get("levels")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("LDtk map {label} missing levels array"))?;

    let mut chunks = HashMap::new();
    for lvl in levels {
        let wx = lvl.get("worldX").and_then(Value::as_i64).unwrap_or(0) as f32;
        let wy = lvl.get("worldY").and_then(Value::as_i64).unwrap_or(0) as f32;
        let cell = IVec2::new(
            (wx / CHUNK_SIZE_PX).floor() as i32,
            (wy / CHUNK_SIZE_PX).floor() as i32,
        );
        let region = lvl
            .get("fieldInstances")
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter()
                    .find(|f| f.get("__identifier").and_then(Value::as_str) == Some("region"))
                    .and_then(|f| f.get("__value").and_then(Value::as_str))
            })
            .unwrap_or("Oakhaven")
            .to_owned();

        let mut grid_w = CHUNK_TILES;
        let mut grid_h = CHUNK_TILES;
        let mut grid = Vec::new();
        let mut entities = Vec::new();

        if let Some(layers) = lvl.get("layerInstances").and_then(Value::as_array) {
            for layer in layers {
                let ltype = layer.get("__type").and_then(Value::as_str).unwrap_or("");
                if ltype == "IntGrid" {
                    grid_w = layer
                        .get("__cWid")
                        .and_then(Value::as_u64)
                        .unwrap_or(CHUNK_TILES as u64) as usize;
                    grid_h = layer
                        .get("__cHei")
                        .and_then(Value::as_u64)
                        .unwrap_or(CHUNK_TILES as u64) as usize;
                    if let Some(csv) = layer.get("intGridCsv").and_then(Value::as_array) {
                        grid = csv
                            .iter()
                            .map(|v| v.as_i64().unwrap_or(0) as i32)
                            .collect();
                    }
                } else if ltype == "Entities"
                    && let Some(arr) = layer.get("entityInstances").and_then(Value::as_array)
                {
                    for ent in arr {
                        let ident = ent
                            .get("__identifier")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned();
                        let px = ent.get("px").and_then(Value::as_array);
                        let lx = px
                            .and_then(|p| p.first())
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0) as f32;
                        let ly = px
                            .and_then(|p| p.get(1))
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0) as f32;
                        let mut fields = HashMap::new();
                        if let Some(farr) = ent.get("fieldInstances").and_then(Value::as_array) {
                            for f in farr {
                                if let Some(k) = f.get("__identifier").and_then(Value::as_str)
                                    && let Some(val) = f.get("__value")
                                {
                                    let s = match val {
                                        Value::String(st) => st.clone(),
                                        Value::Bool(b) => b.to_string(),
                                        Value::Number(n) => n.to_string(),
                                        _ => String::new(),
                                    };
                                    fields.insert(k.to_owned(), s);
                                }
                            }
                        }
                        entities.push(MapEntity {
                            identifier: ident,
                            local_px: Vec2::new(lx, ly),
                            world_px: Vec2::new(wx + lx, wy + ly),
                            fields,
                        });
                    }
                }
            }
        }

        chunks.insert(
            cell,
            LoadedChunk {
                cell,
                region,
                grid_w,
                grid_h,
                grid,
                entities,
            },
        );
    }

    Ok(chunks)
}

fn circle_hits_solid(pos: Vec2, radius: f32, is_solid: &impl Fn(Vec2) -> bool) -> bool {
    let diag = radius * 0.707_106_77;
    let samples = [
        Vec2::new(pos.x + radius, pos.y),
        Vec2::new(pos.x - radius, pos.y),
        Vec2::new(pos.x, pos.y + radius),
        Vec2::new(pos.x, pos.y - radius),
        Vec2::new(pos.x + diag, pos.y + diag),
        Vec2::new(pos.x - diag, pos.y + diag),
        Vec2::new(pos.x + diag, pos.y - diag),
        Vec2::new(pos.x - diag, pos.y - diag),
    ];
    samples.iter().any(|&pt| is_solid(pt))
}

/// Sub-stepped axis-separated slide preventing high-speed tunneling across 16px LDtk walls.
pub fn resolve_circle_wall_slide(
    start: Vec2,
    delta: Vec2,
    radius: f32,
    is_solid: impl Fn(Vec2) -> bool,
) -> Vec2 {
    let dist = delta.length();
    if !dist.is_finite() || dist <= 0.0 {
        return start;
    }
    let steps = (dist / 4.0).ceil().max(1.0) as u32;
    let step = delta / steps as f32;
    let mut pos = start;
    for _ in 0..steps {
        let next_x = Vec2::new(pos.x + step.x, pos.y);
        if !circle_hits_solid(next_x, radius, &is_solid) {
            pos.x = next_x.x;
        }
        let next_y = Vec2::new(pos.x, pos.y + step.y);
        if !circle_hits_solid(next_y, radius, &is_solid) {
            pos.y = next_y.y;
        }
    }
    pos
}
