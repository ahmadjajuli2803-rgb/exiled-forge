use serde::{Deserialize, Serialize};

use crate::data::ids::RegionId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionDef {
    pub id: RegionId,
    pub name: String,
    pub min_reputation: i32,
    pub max_reputation: i32,
    pub hostile_threshold: i32,
    pub exclusive_quest_threshold: i32,
    pub safe_zone: bool,
}
