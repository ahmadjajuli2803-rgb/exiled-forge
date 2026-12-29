use serde::{Deserialize, Serialize};

use crate::data::ids::{CompanionId, QuestId};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionDef {
    pub id: CompanionId,
    pub name: String,
    pub max_hp: u32,
    pub attack_damage: u32,
    pub move_speed: f32,
    pub heals_player: bool,
    pub personal_quest_id: QuestId,
    pub starting_loyalty: u8,
    pub description: String,
}
