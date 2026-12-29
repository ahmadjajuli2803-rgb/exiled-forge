use serde::{Deserialize, Serialize};

use crate::data::ids::{EnemyId, ItemId};

pub const MIN_HEAVY_TELEGRAPH_SECS: f32 = 0.40;
pub const MAX_HEAVY_TELEGRAPH_SECS: f32 = 0.70;

fn default_faction() -> String {
    "monster".to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropRange {
    pub min: u32,
    pub max: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LootDropDef {
    pub item_id: ItemId,
    pub chance_pct: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyDef {
    pub id: EnemyId,
    pub name: String,
    pub max_hp: u32,
    pub move_speed: f32,
    pub attack_damage: u32,
    pub attack_range: f32,
    pub aggro_radius: f32,
    pub heavy_telegraph_secs: f32,
    pub attack_cooldown_secs: f32,
    pub knockback_resistance: f32,
    pub xp_reward: u32,
    pub gold_drop: DropRange,
    #[serde(default)]
    pub loot_table: Vec<LootDropDef>,
    #[serde(default)]
    pub is_undead: bool,
    #[serde(default)]
    pub is_boss: bool,
    #[serde(default)]
    pub nocturnal_only: bool,
    #[serde(default = "default_faction")]
    pub faction: String,
}
