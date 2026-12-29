use serde::{Deserialize, Serialize};

use crate::data::ids::{DialogueId, NpcId, QuestId, RegionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CheckAttr {
    Strength,
    Agility,
    Intelligence,
    Charisma,
}

impl CheckAttr {
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Strength => "STR",
            Self::Agility => "AGI",
            Self::Intelligence => "INT",
            Self::Charisma => "CHA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttrCheckDef {
    pub attr: CheckAttr,
    pub min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueOptionDef {
    pub text: String,
    #[serde(default)]
    pub next_node: Option<DialogueId>,
    #[serde(default)]
    pub attr_check: Option<AttrCheckDef>,
    #[serde(default)]
    pub min_rep: Option<(RegionId, i32)>,
    #[serde(default)]
    pub accept_quest: Option<QuestId>,
    #[serde(default)]
    pub fail_quest: Option<QuestId>,
    #[serde(default)]
    pub complete_quest: Option<QuestId>,
    #[serde(default)]
    pub rep_delta: Vec<(RegionId, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueNodeDef {
    pub id: DialogueId,
    pub npc_id: NpcId,
    pub speaker: String,
    pub text: String,
    #[serde(default)]
    pub options: Vec<DialogueOptionDef>,
}
