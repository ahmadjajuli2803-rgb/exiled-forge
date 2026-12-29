pub mod enemies;
pub mod ids;
pub mod items;

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use thiserror::Error;

use crate::data::enemies::{EnemyDef, MAX_HEAVY_TELEGRAPH_SECS, MIN_HEAVY_TELEGRAPH_SECS};
use crate::data::ids::{EnemyId, ItemId};
use crate::data::items::{ItemDef, ItemKind, WeaponBonus};

const ITEMS_FILE: &str = "items.ron";
const ENEMIES_FILE: &str = "enemies.ron";

#[derive(Debug, Error)]
pub enum DataError {
    #[error("failed to read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse {file}: {source}")]
    Parse {
        file: &'static str,
        #[source]
        source: ron::error::SpannedError,
    },
    #[error("empty id in {file}")]
    EmptyId { file: &'static str },
    #[error("empty name for {id} in {file}")]
    EmptyName { file: &'static str, id: String },
    #[error("duplicate id {id} in {file}")]
    DuplicateId { file: &'static str, id: String },
    #[error("invalid field for {id} in {file}: {detail}")]
    InvalidField {
        file: &'static str,
        id: String,
        detail: String,
    },
    #[error("broken reference in {file} for {id}: unknown {target}")]
    BrokenReference {
        file: &'static str,
        id: String,
        target: String,
    },
    #[error("android apk asset missing: {path}")]
    AndroidAssetMissing { path: &'static str },
}

#[derive(Resource, Debug, Clone)]
pub struct ContentRegistry {
    items: HashMap<ItemId, ItemDef>,
    enemies: HashMap<EnemyId, EnemyDef>,
}

impl ContentRegistry {
    pub fn from_ron_readers(
        items_reader: impl Read,
        enemies_reader: impl Read,
    ) -> Result<Self, DataError> {
        let raw_items: Vec<ItemDef> =
            ron::de::from_reader(items_reader).map_err(|source| DataError::Parse {
                file: ITEMS_FILE,
                source,
            })?;
        let raw_enemies: Vec<EnemyDef> =
            ron::de::from_reader(enemies_reader).map_err(|source| DataError::Parse {
                file: ENEMIES_FILE,
                source,
            })?;

        let mut items = HashMap::with_capacity(raw_items.len());
        for item in raw_items {
            validate_item(&item)?;
            if items.insert(item.id.clone(), item.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: ITEMS_FILE,
                    id: item.id.to_string(),
                });
            }
        }

        let mut enemies = HashMap::with_capacity(raw_enemies.len());
        for enemy in raw_enemies {
            validate_enemy(&enemy, &items)?;
            if enemies.insert(enemy.id.clone(), enemy.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: ENEMIES_FILE,
                    id: enemy.id.to_string(),
                });
            }
        }

        Ok(Self { items, enemies })
    }

    pub fn item(&self, id: &ItemId) -> Option<&ItemDef> {
        self.items.get(id)
    }

    pub fn enemy(&self, id: &EnemyId) -> Option<&EnemyDef> {
        self.enemies.get(id)
    }

    pub fn items(&self) -> impl Iterator<Item = &ItemDef> {
        self.items.values()
    }

    pub fn enemies(&self) -> impl Iterator<Item = &EnemyDef> {
        self.enemies.values()
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn enemy_count(&self) -> usize {
        self.enemies.len()
    }
}

fn validate_item(item: &ItemDef) -> Result<(), DataError> {
    if item.id.as_str().trim().is_empty() {
        return Err(DataError::EmptyId { file: ITEMS_FILE });
    }
    if item.name.trim().is_empty() {
        return Err(DataError::EmptyName {
            file: ITEMS_FILE,
            id: item.id.to_string(),
        });
    }
    if item.buy_price > 0 && item.sell_price > item.buy_price {
        return Err(DataError::InvalidField {
            file: ITEMS_FILE,
            id: item.id.to_string(),
            detail: format!(
                "sell_price {} exceeds buy_price {}",
                item.sell_price, item.buy_price
            ),
        });
    }

    match &item.kind {
        ItemKind::Weapon {
            damage,
            range,
            bonus,
            ..
        } => {
            if *damage == 0 {
                return Err(DataError::InvalidField {
                    file: ITEMS_FILE,
                    id: item.id.to_string(),
                    detail: "weapon damage must be greater than 0".to_owned(),
                });
            }
            if !range.is_finite() || *range <= 0.0 {
                return Err(DataError::InvalidField {
                    file: ITEMS_FILE,
                    id: item.id.to_string(),
                    detail: format!("weapon range must be positive and finite, got {range}"),
                });
            }
            validate_weapon_bonus(&item.id, *bonus)?;
        }
        ItemKind::Shield {
            block_mitigation_pct,
            ..
        } => {
            if *block_mitigation_pct > 100 {
                return Err(DataError::InvalidField {
                    file: ITEMS_FILE,
                    id: item.id.to_string(),
                    detail: format!(
                        "block_mitigation_pct must be in 0..=100, got {block_mitigation_pct}"
                    ),
                });
            }
        }
        ItemKind::Consumable { max_stack, .. } | ItemKind::Material { max_stack } => {
            if *max_stack == 0 {
                return Err(DataError::InvalidField {
                    file: ITEMS_FILE,
                    id: item.id.to_string(),
                    detail: "max_stack must be greater than 0".to_owned(),
                });
            }
        }
        ItemKind::Armor { .. } | ItemKind::Accessory { .. } => {}
    }

    Ok(())
}

fn validate_weapon_bonus(id: &ItemId, bonus: WeaponBonus) -> Result<(), DataError> {
    match bonus {
        WeaponBonus::Bleed {
            damage_per_tick,
            ticks,
        } if damage_per_tick == 0 || ticks == 0 => Err(DataError::InvalidField {
            file: ITEMS_FILE,
            id: id.to_string(),
            detail: "bleed bonus requires positive damage_per_tick and ticks".to_owned(),
        }),
        WeaponBonus::Lifesteal { percent } if percent == 0 || percent > 100 => {
            Err(DataError::InvalidField {
                file: ITEMS_FILE,
                id: id.to_string(),
                detail: format!("lifesteal percent must be in 1..=100, got {percent}"),
            })
        }
        WeaponBonus::UndeadBonus { percent: 0 } => Err(DataError::InvalidField {
            file: ITEMS_FILE,
            id: id.to_string(),
            detail: "undead bonus percent must be greater than 0".to_owned(),
        }),
        _ => Ok(()),
    }
}

fn validate_enemy(
    enemy: &EnemyDef,
    items: &HashMap<ItemId, ItemDef>,
) -> Result<(), DataError> {
    if enemy.id.as_str().trim().is_empty() {
        return Err(DataError::EmptyId { file: ENEMIES_FILE });
    }
    if enemy.name.trim().is_empty() {
        return Err(DataError::EmptyName {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
        });
    }
    if enemy.max_hp == 0 {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: "max_hp must be greater than 0".to_owned(),
        });
    }
    if !enemy.move_speed.is_finite() || enemy.move_speed <= 0.0 {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!("move_speed must be positive and finite, got {}", enemy.move_speed),
        });
    }
    if !enemy.attack_range.is_finite() || enemy.attack_range <= 0.0 {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!(
                "attack_range must be positive and finite, got {}",
                enemy.attack_range
            ),
        });
    }
    if !enemy.aggro_radius.is_finite() || enemy.aggro_radius <= 0.0 {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!(
                "aggro_radius must be positive and finite, got {}",
                enemy.aggro_radius
            ),
        });
    }
    if !enemy.heavy_telegraph_secs.is_finite()
        || !(MIN_HEAVY_TELEGRAPH_SECS..=MAX_HEAVY_TELEGRAPH_SECS)
            .contains(&enemy.heavy_telegraph_secs)
    {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!(
                "heavy_telegraph_secs must be within {MIN_HEAVY_TELEGRAPH_SECS}..={MAX_HEAVY_TELEGRAPH_SECS}, got {}",
                enemy.heavy_telegraph_secs
            ),
        });
    }
    if !enemy.attack_cooldown_secs.is_finite() || enemy.attack_cooldown_secs <= 0.0 {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!(
                "attack_cooldown_secs must be positive and finite, got {}",
                enemy.attack_cooldown_secs
            ),
        });
    }
    if !enemy.knockback_resistance.is_finite()
        || !(0.0..=1.0).contains(&enemy.knockback_resistance)
    {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!(
                "knockback_resistance must be within 0.0..=1.0, got {}",
                enemy.knockback_resistance
            ),
        });
    }
    if enemy.gold_drop.min > enemy.gold_drop.max {
        return Err(DataError::InvalidField {
            file: ENEMIES_FILE,
            id: enemy.id.to_string(),
            detail: format!(
                "gold_drop min {} exceeds max {}",
                enemy.gold_drop.min, enemy.gold_drop.max
            ),
        });
    }

    for drop in &enemy.loot_table {
        if drop.chance_pct == 0 || drop.chance_pct > 100 {
            return Err(DataError::InvalidField {
                file: ENEMIES_FILE,
                id: enemy.id.to_string(),
                detail: format!(
                    "loot drop chance_pct for {} must be in 1..=100, got {}",
                    drop.item_id, drop.chance_pct
                ),
            });
        }
        if !items.contains_key(&drop.item_id) {
            return Err(DataError::BrokenReference {
                file: ENEMIES_FILE,
                id: enemy.id.to_string(),
                target: format!("item '{}'", drop.item_id),
            });
        }
    }

    Ok(())
}

pub fn load_registry_from_dir(assets_dir: &Path) -> Result<ContentRegistry, DataError> {
    let items_path = assets_dir.join("data").join(ITEMS_FILE);
    let enemies_path = assets_dir.join("data").join(ENEMIES_FILE);

    let items_file = File::open(&items_path).map_err(|source| DataError::Io {
        path: items_path,
        source,
    })?;
    let enemies_file = File::open(&enemies_path).map_err(|source| DataError::Io {
        path: enemies_path,
        source,
    })?;

    ContentRegistry::from_ron_readers(BufReader::new(items_file), BufReader::new(enemies_file))
}

#[cfg(target_os = "android")]
pub fn load_registry_from_android_apk() -> Result<ContentRegistry, DataError> {
    let app = bevy::android::ANDROID_APP
        .get()
        .ok_or(DataError::AndroidAssetMissing {
            path: "android_app",
        })?;
    let asset_manager = app.asset_manager();
    let items_asset = asset_manager
        .open(c"data/items.ron")
        .ok_or(DataError::AndroidAssetMissing {
            path: "data/items.ron",
        })?;
    let enemies_asset = asset_manager
        .open(c"data/enemies.ron")
        .ok_or(DataError::AndroidAssetMissing {
            path: "data/enemies.ron",
        })?;

    ContentRegistry::from_ron_readers(items_asset, enemies_asset)
}

#[derive(Debug, Clone)]
pub struct DataPlugin {
    pub assets_dir: PathBuf,
}

impl Default for DataPlugin {
    fn default() -> Self {
        Self {
            assets_dir: PathBuf::from("assets"),
        }
    }
}

impl Plugin for DataPlugin {
    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<ContentRegistry>() {
            return;
        }

        #[cfg(target_os = "android")]
        let loaded = load_registry_from_android_apk();
        #[cfg(not(target_os = "android"))]
        let loaded = load_registry_from_dir(&self.assets_dir);

        match loaded {
            Ok(registry) => {
                info!(
                    "Loaded content registry ({} items, {} enemies)",
                    registry.item_count(),
                    registry.enemy_count()
                );
                app.insert_resource(registry);
            }
            Err(err) => {
                error!("Failed to load content registry: {err}");
            }
        }
    }
}
