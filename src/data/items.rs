use serde::{Deserialize, Serialize};

use crate::data::ids::ItemId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
}

impl ItemRarity {
    pub const fn badge_code(self) -> &'static str {
        match self {
            Self::Common => "[C]",
            Self::Uncommon => "[U]",
            Self::Rare => "[R]",
            Self::Epic => "[E]",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeBonuses {
    #[serde(default)]
    pub strength: u16,
    #[serde(default)]
    pub agility: u16,
    #[serde(default)]
    pub intelligence: u16,
    #[serde(default)]
    pub charisma: u16,
}

// Default::None lets PRD RON omit or write bare bonus variants without IMPLICIT_SOME.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WeaponBonus {
    #[default]
    None,
    FireDamage(u32),
    FrostDamage(u32),
    LightningDamage(u32),
    Bleed {
        damage_per_tick: u32,
        ticks: u8,
    },
    Lifesteal {
        percent: u8,
    },
    UndeadBonus {
        percent: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsumableEffect {
    RestoreHp(u32),
    RestoreMana(u32),
    LightTorch { duration_secs: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ItemKind {
    Weapon {
        damage: u32,
        stamina_cost: u32,
        range: f32,
        #[serde(default)]
        bonus: WeaponBonus,
    },
    Armor {
        defense: u32,
        max_hp_bonus: u32,
    },
    Shield {
        defense: u32,
        block_mitigation_pct: u8,
    },
    Accessory {
        max_stamina_bonus: u32,
        max_mana_bonus: u32,
    },
    Consumable {
        effect: ConsumableEffect,
        max_stack: u16,
    },
    Material {
        max_stack: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemDef {
    pub id: ItemId,
    pub name: String,
    pub rarity: ItemRarity,
    pub kind: ItemKind,
    pub buy_price: u32,
    pub sell_price: u32,
    #[serde(default)]
    pub stat_bonuses: AttributeBonuses,
    #[serde(default)]
    pub lore: Option<String>,
}
