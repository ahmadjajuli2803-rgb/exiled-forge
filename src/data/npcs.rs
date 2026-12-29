use serde::{Deserialize, Serialize};

use crate::data::ids::{ItemId, NpcId, RegionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NpcActivity {
    WakeAndCommute,
    WorkOrPatrol,
    Tavern,
    SleepAtHome,
}

impl NpcActivity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WakeAndCommute => "WakeAndCommute",
            Self::WorkOrPatrol => "WorkOrPatrol",
            Self::Tavern => "Tavern",
            Self::SleepAtHome => "SleepAtHome",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleSlotDef {
    pub start_hour: u8,
    pub end_hour: u8,
    pub activity: NpcActivity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopStockDef {
    pub item_id: ItemId,
    pub quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcDef {
    pub id: NpcId,
    pub name: String,
    pub region: RegionId,
    pub is_merchant: bool,
    pub is_blacksmith: bool,
    pub night_only: bool,
    pub home_pos: (f32, f32),
    pub work_pos: (f32, f32),
    pub tavern_pos: (f32, f32),
    #[serde(default)]
    pub schedule: Vec<ScheduleSlotDef>,
    #[serde(default)]
    pub stock: Vec<ShopStockDef>,
}
