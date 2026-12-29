pub mod classes;
pub mod companions;
pub mod dialogues;
pub mod enemies;
pub mod ids;
pub mod items;
pub mod npcs;
pub mod quests;
pub mod recipes;
pub mod regions;
pub mod skills;

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use thiserror::Error;

use crate::data::classes::ClassDef;
use crate::data::companions::CompanionDef;
use crate::data::dialogues::DialogueNodeDef;
use crate::data::enemies::{EnemyDef, MAX_HEAVY_TELEGRAPH_SECS, MIN_HEAVY_TELEGRAPH_SECS};
use crate::data::ids::{
    ClassId, CompanionId, DialogueId, EnemyId, ItemId, NpcId, QuestId, RecipeId, RegionId, SkillId,
};
use crate::data::items::{ItemDef, ItemKind, WeaponBonus};
use crate::data::npcs::NpcDef;
use crate::data::quests::{QuestDef, QuestObjectiveDef};
use crate::data::recipes::{RecipeDef, RecipesFile, UpgradeTierDef};
use crate::data::regions::RegionDef;
use crate::data::skills::SkillDef;

const ITEMS_FILE: &str = "items.ron";
const ENEMIES_FILE: &str = "enemies.ron";
const QUESTS_FILE: &str = "quests.ron";
const NPCS_FILE: &str = "npcs.ron";
const DIALOGUES_FILE: &str = "dialogues.ron";
const RECIPES_FILE: &str = "recipes.ron";
const CLASSES_FILE: &str = "classes.ron";
const SKILLS_FILE: &str = "skills.ron";
const COMPANIONS_FILE: &str = "companions.ron";
const REGIONS_FILE: &str = "regions.ron";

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
    quests: HashMap<QuestId, QuestDef>,
    quest_order: Vec<QuestId>,
    npcs: HashMap<NpcId, NpcDef>,
    npc_order: Vec<NpcId>,
    dialogues: HashMap<DialogueId, DialogueNodeDef>,
    dialogue_order: Vec<DialogueId>,
    recipes: HashMap<RecipeId, RecipeDef>,
    recipe_order: Vec<RecipeId>,
    upgrade_tiers: Vec<UpgradeTierDef>,
    classes: HashMap<ClassId, ClassDef>,
    skills: HashMap<SkillId, SkillDef>,
    skill_order: Vec<SkillId>,
    companions: HashMap<CompanionId, CompanionDef>,
    regions: HashMap<RegionId, RegionDef>,
}

fn parse_ron<T: serde::de::DeserializeOwned>(
    file: &'static str,
    reader: impl Read,
) -> Result<T, DataError> {
    ron::de::from_reader(reader).map_err(|source| DataError::Parse { file, source })
}

impl ContentRegistry {
    /// Kept compatible with M1a foundation tests that pass only items and enemies readers.
    pub fn from_ron_readers(
        items_reader: impl Read,
        enemies_reader: impl Read,
    ) -> Result<Self, DataError> {
        Self::from_all_ron_readers(
            items_reader,
            enemies_reader,
            Cursor::new("[]"),
            Cursor::new("[]"),
            Cursor::new("[]"),
            Cursor::new("(recipes: [], upgrade_tiers: [])"),
            Cursor::new("[]"),
            Cursor::new("[]"),
            Cursor::new("[]"),
            Cursor::new("[]"),
        )
    }

    pub fn from_all_ron_readers(
        items_reader: impl Read,
        enemies_reader: impl Read,
        quests_reader: impl Read,
        npcs_reader: impl Read,
        dialogues_reader: impl Read,
        recipes_reader: impl Read,
        classes_reader: impl Read,
        skills_reader: impl Read,
        companions_reader: impl Read,
        regions_reader: impl Read,
    ) -> Result<Self, DataError> {
        let raw_items: Vec<ItemDef> = parse_ron(ITEMS_FILE, items_reader)?;
        let raw_enemies: Vec<EnemyDef> = parse_ron(ENEMIES_FILE, enemies_reader)?;
        let raw_quests: Vec<QuestDef> = parse_ron(QUESTS_FILE, quests_reader)?;
        let raw_npcs: Vec<NpcDef> = parse_ron(NPCS_FILE, npcs_reader)?;
        let raw_dialogues: Vec<DialogueNodeDef> = parse_ron(DIALOGUES_FILE, dialogues_reader)?;
        let raw_recipes: RecipesFile = parse_ron(RECIPES_FILE, recipes_reader)?;
        let raw_classes: Vec<ClassDef> = parse_ron(CLASSES_FILE, classes_reader)?;
        let raw_skills: Vec<SkillDef> = parse_ron(SKILLS_FILE, skills_reader)?;
        let raw_companions: Vec<CompanionDef> = parse_ron(COMPANIONS_FILE, companions_reader)?;
        let raw_regions: Vec<RegionDef> = parse_ron(REGIONS_FILE, regions_reader)?;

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

        let mut regions = HashMap::with_capacity(raw_regions.len());
        for region in raw_regions {
            if region.id.as_str().trim().is_empty() {
                return Err(DataError::EmptyId { file: REGIONS_FILE });
            }
            if regions.insert(region.id.clone(), region.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: REGIONS_FILE,
                    id: region.id.to_string(),
                });
            }
        }

        let mut skills = HashMap::with_capacity(raw_skills.len());
        let mut skill_order = Vec::with_capacity(raw_skills.len());
        for skill in raw_skills {
            if skill.id.as_str().trim().is_empty() {
                return Err(DataError::EmptyId { file: SKILLS_FILE });
            }
            skill_order.push(skill.id.clone());
            if skills.insert(skill.id.clone(), skill.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: SKILLS_FILE,
                    id: skill.id.to_string(),
                });
            }
        }

        let mut classes = HashMap::with_capacity(raw_classes.len());
        for class in raw_classes {
            if !items.contains_key(&class.starting_weapon) {
                return Err(DataError::BrokenReference {
                    file: CLASSES_FILE,
                    id: class.id.to_string(),
                    target: format!("item '{}'", class.starting_weapon),
                });
            }
            for sref in &class.skills {
                if !skills.contains_key(&sref.skill_id) {
                    return Err(DataError::BrokenReference {
                        file: CLASSES_FILE,
                        id: class.id.to_string(),
                        target: format!("skill '{}'", sref.skill_id),
                    });
                }
            }
            for cid in &class.starting_consumables {
                if !items.contains_key(cid) {
                    return Err(DataError::BrokenReference {
                        file: CLASSES_FILE,
                        id: class.id.to_string(),
                        target: format!("item '{}'", cid),
                    });
                }
            }
            if classes.insert(class.id.clone(), class.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: CLASSES_FILE,
                    id: class.id.to_string(),
                });
            }
        }

        let mut npcs = HashMap::with_capacity(raw_npcs.len());
        let mut npc_order = Vec::with_capacity(raw_npcs.len());
        for npc in raw_npcs {
            if !regions.is_empty() && !regions.contains_key(&npc.region) {
                return Err(DataError::BrokenReference {
                    file: NPCS_FILE,
                    id: npc.id.to_string(),
                    target: format!("region '{}'", npc.region),
                });
            }
            for stock in &npc.stock {
                if !items.contains_key(&stock.item_id) {
                    return Err(DataError::BrokenReference {
                        file: NPCS_FILE,
                        id: npc.id.to_string(),
                        target: format!("item '{}'", stock.item_id),
                    });
                }
            }
            npc_order.push(npc.id.clone());
            if npcs.insert(npc.id.clone(), npc.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: NPCS_FILE,
                    id: npc.id.to_string(),
                });
            }
        }

        let mut quests = HashMap::with_capacity(raw_quests.len());
        let mut quest_order = Vec::with_capacity(raw_quests.len());
        for quest in raw_quests {
            if !regions.is_empty() && !regions.contains_key(&quest.region) {
                return Err(DataError::BrokenReference {
                    file: QUESTS_FILE,
                    id: quest.id.to_string(),
                    target: format!("region '{}'", quest.region),
                });
            }
            for obj in &quest.objectives {
                match obj {
                    QuestObjectiveDef::Kill { enemy_id, .. } => {
                        if !enemies.contains_key(enemy_id) {
                            return Err(DataError::BrokenReference {
                                file: QUESTS_FILE,
                                id: quest.id.to_string(),
                                target: format!("enemy '{enemy_id}'"),
                            });
                        }
                    }
                    QuestObjectiveDef::TalkTo { npc_id } => {
                        if !npcs.contains_key(npc_id) {
                            return Err(DataError::BrokenReference {
                                file: QUESTS_FILE,
                                id: quest.id.to_string(),
                                target: format!("npc '{npc_id}'"),
                            });
                        }
                    }
                }
            }
            quest_order.push(quest.id.clone());
            if quests.insert(quest.id.clone(), quest.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: QUESTS_FILE,
                    id: quest.id.to_string(),
                });
            }
        }

        let mut dialogues = HashMap::with_capacity(raw_dialogues.len());
        let mut dialogue_order = Vec::with_capacity(raw_dialogues.len());
        for node in raw_dialogues {
            if !npcs.contains_key(&node.npc_id) {
                return Err(DataError::BrokenReference {
                    file: DIALOGUES_FILE,
                    id: node.id.to_string(),
                    target: format!("npc '{}'", node.npc_id),
                });
            }
            for opt in &node.options {
                if let Some(qid) = &opt.accept_quest
                    && !quests.contains_key(qid)
                {
                    return Err(DataError::BrokenReference {
                        file: DIALOGUES_FILE,
                        id: node.id.to_string(),
                        target: format!("quest '{qid}'"),
                    });
                }
                if let Some(qid) = &opt.fail_quest
                    && !quests.contains_key(qid)
                {
                    return Err(DataError::BrokenReference {
                        file: DIALOGUES_FILE,
                        id: node.id.to_string(),
                        target: format!("quest '{qid}'"),
                    });
                }
                if let Some(qid) = &opt.complete_quest
                    && !quests.contains_key(qid)
                {
                    return Err(DataError::BrokenReference {
                        file: DIALOGUES_FILE,
                        id: node.id.to_string(),
                        target: format!("quest '{qid}'"),
                    });
                }
            }
            dialogue_order.push(node.id.clone());
            if dialogues.insert(node.id.clone(), node.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: DIALOGUES_FILE,
                    id: node.id.to_string(),
                });
            }
        }

        let mut recipes = HashMap::with_capacity(raw_recipes.recipes.len());
        let mut recipe_order = Vec::with_capacity(raw_recipes.recipes.len());
        for recipe in raw_recipes.recipes {
            if !items.contains_key(&recipe.output_item) {
                return Err(DataError::BrokenReference {
                    file: RECIPES_FILE,
                    id: recipe.id.to_string(),
                    target: format!("item '{}'", recipe.output_item),
                });
            }
            for mat in &recipe.materials {
                if !items.contains_key(&mat.item_id) {
                    return Err(DataError::BrokenReference {
                        file: RECIPES_FILE,
                        id: recipe.id.to_string(),
                        target: format!("material '{}'", mat.item_id),
                    });
                }
            }
            recipe_order.push(recipe.id.clone());
            if recipes.insert(recipe.id.clone(), recipe.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: RECIPES_FILE,
                    id: recipe.id.to_string(),
                });
            }
        }

        let mut companions = HashMap::with_capacity(raw_companions.len());
        for comp in raw_companions {
            if !quests.contains_key(&comp.personal_quest_id) {
                return Err(DataError::BrokenReference {
                    file: COMPANIONS_FILE,
                    id: comp.id.to_string(),
                    target: format!("quest '{}'", comp.personal_quest_id),
                });
            }
            if companions.insert(comp.id.clone(), comp.clone()).is_some() {
                return Err(DataError::DuplicateId {
                    file: COMPANIONS_FILE,
                    id: comp.id.to_string(),
                });
            }
        }

        Ok(Self {
            items,
            enemies,
            quests,
            quest_order,
            npcs,
            npc_order,
            dialogues,
            dialogue_order,
            recipes,
            recipe_order,
            upgrade_tiers: raw_recipes.upgrade_tiers,
            classes,
            skills,
            skill_order,
            companions,
            regions,
        })
    }

    pub fn item(&self, id: &ItemId) -> Option<&ItemDef> {
        self.items.get(id)
    }

    pub fn enemy(&self, id: &EnemyId) -> Option<&EnemyDef> {
        self.enemies.get(id)
    }

    pub fn quest(&self, id: &QuestId) -> Option<&QuestDef> {
        self.quests.get(id)
    }

    pub fn npc(&self, id: &NpcId) -> Option<&NpcDef> {
        self.npcs.get(id)
    }

    pub fn dialogue(&self, id: &DialogueId) -> Option<&DialogueNodeDef> {
        self.dialogues.get(id)
    }

    pub fn recipe(&self, id: &RecipeId) -> Option<&RecipeDef> {
        self.recipes.get(id)
    }

    pub fn upgrade_tier(&self, tier: u8) -> Option<&UpgradeTierDef> {
        self.upgrade_tiers.iter().find(|t| t.tier == tier)
    }

    pub fn class(&self, id: &ClassId) -> Option<&ClassDef> {
        self.classes.get(id)
    }

    pub fn skill(&self, id: &SkillId) -> Option<&SkillDef> {
        self.skills.get(id)
    }

    pub fn companion(&self, id: &CompanionId) -> Option<&CompanionDef> {
        self.companions.get(id)
    }

    pub fn region(&self, id: &RegionId) -> Option<&RegionDef> {
        self.regions.get(id)
    }

    pub fn items(&self) -> impl Iterator<Item = &ItemDef> {
        self.items.values()
    }

    pub fn enemies(&self) -> impl Iterator<Item = &EnemyDef> {
        self.enemies.values()
    }

    pub fn quests(&self) -> impl Iterator<Item = &QuestDef> {
        self.quest_order.iter().filter_map(|id| self.quests.get(id))
    }

    pub fn npcs(&self) -> impl Iterator<Item = &NpcDef> {
        self.npc_order.iter().filter_map(|id| self.npcs.get(id))
    }

    pub fn dialogues(&self) -> impl Iterator<Item = &DialogueNodeDef> {
        self.dialogue_order
            .iter()
            .filter_map(|id| self.dialogues.get(id))
    }

    pub fn recipes(&self) -> impl Iterator<Item = &RecipeDef> {
        self.recipe_order
            .iter()
            .filter_map(|id| self.recipes.get(id))
    }

    pub fn skills(&self) -> impl Iterator<Item = &SkillDef> {
        self.skill_order.iter().filter_map(|id| self.skills.get(id))
    }

    pub fn regions(&self) -> impl Iterator<Item = &RegionDef> {
        self.regions.values()
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn enemy_count(&self) -> usize {
        self.enemies.len()
    }

    pub fn quest_count(&self) -> usize {
        self.quests.len()
    }

    pub fn npc_count(&self) -> usize {
        self.npcs.len()
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    pub fn skill_count(&self) -> usize {
        self.skills.len()
    }

    pub fn companion_count(&self) -> usize {
        self.companions.len()
    }

    pub fn region_count(&self) -> usize {
        self.regions.len()
    }

    pub fn recipe_count(&self) -> usize {
        self.recipes.len()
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

fn open_data_file(assets_dir: &Path, name: &str) -> Result<BufReader<File>, DataError> {
    let path = assets_dir.join("data").join(name);
    let file = File::open(&path).map_err(|source| DataError::Io { path, source })?;
    Ok(BufReader::new(file))
}

pub fn load_registry_from_dir(assets_dir: &Path) -> Result<ContentRegistry, DataError> {
    ContentRegistry::from_all_ron_readers(
        open_data_file(assets_dir, ITEMS_FILE)?,
        open_data_file(assets_dir, ENEMIES_FILE)?,
        open_data_file(assets_dir, QUESTS_FILE)?,
        open_data_file(assets_dir, NPCS_FILE)?,
        open_data_file(assets_dir, DIALOGUES_FILE)?,
        open_data_file(assets_dir, RECIPES_FILE)?,
        open_data_file(assets_dir, CLASSES_FILE)?,
        open_data_file(assets_dir, SKILLS_FILE)?,
        open_data_file(assets_dir, COMPANIONS_FILE)?,
        open_data_file(assets_dir, REGIONS_FILE)?,
    )
}

#[cfg(target_os = "android")]
pub fn load_registry_from_android_apk() -> Result<ContentRegistry, DataError> {
    let app = bevy::android::ANDROID_APP
        .get()
        .ok_or(DataError::AndroidAssetMissing {
            path: "android_app",
        })?;
    let am = app.asset_manager();
    let open = |rel: &'static std::ffi::CStr, label: &'static str| {
        am.open(rel)
            .ok_or(DataError::AndroidAssetMissing { path: label })
    };

    ContentRegistry::from_all_ron_readers(
        open(c"data/items.ron", "data/items.ron")?,
        open(c"data/enemies.ron", "data/enemies.ron")?,
        open(c"data/quests.ron", "data/quests.ron")?,
        open(c"data/npcs.ron", "data/npcs.ron")?,
        open(c"data/dialogues.ron", "data/dialogues.ron")?,
        open(c"data/recipes.ron", "data/recipes.ron")?,
        open(c"data/classes.ron", "data/classes.ron")?,
        open(c"data/skills.ron", "data/skills.ron")?,
        open(c"data/companions.ron", "data/companions.ron")?,
        open(c"data/regions.ron", "data/regions.ron")?,
    )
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
                    "Loaded content registry ({} items, {} enemies, {} quests, {} npcs, {} classes, {} skills)",
                    registry.item_count(),
                    registry.enemy_count(),
                    registry.quest_count(),
                    registry.npc_count(),
                    registry.class_count(),
                    registry.skill_count(),
                );
                app.insert_resource(registry);
            }
            Err(err) => {
                error!("Failed to load content registry: {err}");
            }
        }
    }
}
