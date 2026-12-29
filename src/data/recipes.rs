use serde::{Deserialize, Serialize};

use crate::data::ids::{ItemId, RecipeId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeMaterialDef {
    pub item_id: ItemId,
    pub quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeDef {
    pub id: RecipeId,
    pub name: String,
    pub output_item: ItemId,
    pub gold_cost: u32,
    #[serde(default)]
    pub materials: Vec<RecipeMaterialDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeTierDef {
    pub tier: u8,
    pub gold_cost: u32,
    #[serde(default)]
    pub materials: Vec<RecipeMaterialDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipesFile {
    #[serde(default)]
    pub recipes: Vec<RecipeDef>,
    #[serde(default)]
    pub upgrade_tiers: Vec<UpgradeTierDef>,
}
