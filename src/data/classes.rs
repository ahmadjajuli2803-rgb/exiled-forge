use serde::{Deserialize, Serialize};

use crate::data::ids::{ClassId, ItemId, SkillId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingSkillRef {
    pub skill_id: SkillId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassDef {
    pub id: ClassId,
    pub name: String,
    pub strength: u32,
    pub agility: u32,
    pub intelligence: u32,
    pub charisma: u32,
    pub starting_weapon: ItemId,
    #[serde(default)]
    pub starting_offhand: Option<ItemId>,
    #[serde(default)]
    pub starting_armor: Option<ItemId>,
    #[serde(default)]
    pub starting_accessory: Option<ItemId>,
    #[serde(default)]
    pub starting_consumables: Vec<ItemId>,
    #[serde(default)]
    pub skills: Vec<StartingSkillRef>,
    pub passive_id: String,
    pub description: String,
}
