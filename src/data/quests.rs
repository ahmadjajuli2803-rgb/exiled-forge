use serde::{Deserialize, Serialize};

use crate::data::ids::{EnemyId, NpcId, QuestId, RegionId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestObjectiveDef {
    Kill { enemy_id: EnemyId, count: u32 },
    TalkTo { npc_id: NpcId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestRewardDef {
    pub xp: u32,
    pub gold: u32,
    #[serde(default)]
    pub reputation: Vec<(RegionId, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestDef {
    pub id: QuestId,
    pub title: String,
    pub is_main_quest: bool,
    pub region: RegionId,
    pub objectives: Vec<QuestObjectiveDef>,
    pub rewards: QuestRewardDef,
    pub description: String,
}
