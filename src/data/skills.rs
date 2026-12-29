use serde::{Deserialize, Serialize};

use crate::data::ids::{ClassId, SkillId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillKind {
    MeleeAoe,
    Projectile,
    Heal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillElement {
    Physical,
    Fire,
    Frost,
    Lightning,
    Holy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillDef {
    pub id: SkillId,
    pub name: String,
    pub class_id: ClassId,
    pub starts_unlocked: bool,
    pub kind: SkillKind,
    pub base_power: u32,
    pub mana_cost: f32,
    pub stamina_cost: f32,
    pub cooldown_secs: f32,
    pub range: f32,
    pub element: SkillElement,
    pub description: String,
}
