use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SAVE_MAGIC: [u8; 4] = *b"EXFG";
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveSlot {
    Manual1,
    Manual2,
    Manual3,
    Auto,
}

impl SaveSlot {
    pub const ALL: [Self; 4] = [Self::Manual1, Self::Manual2, Self::Manual3, Self::Auto];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Manual1 => "manual_1",
            Self::Manual2 => "manual_2",
            Self::Manual3 => "manual_3",
            Self::Auto => "auto",
        }
    }

    pub const fn filename(self) -> &'static str {
        match self {
            Self::Manual1 => "manual_1.sav",
            Self::Manual2 => "manual_2.sav",
            Self::Manual3 => "manual_3.sav",
            Self::Auto => "auto.sav",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, SaveError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "manual_1" | "slot1" | "1" => Ok(Self::Manual1),
            "manual_2" | "slot2" | "2" => Ok(Self::Manual2),
            "manual_3" | "slot3" | "3" => Ok(Self::Manual3),
            "auto" | "autosave" => Ok(Self::Auto),
            other => Err(SaveError::InvalidSlot(other.to_owned())),
        }
    }
}

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("invalid save slot '{0}'")]
    InvalidSlot(String),
    #[error("io error for {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("bincode encode error: {0}")]
    Encode(String),
    #[error("bincode decode error: {0}")]
    Decode(String),
    #[error("invalid save magic header")]
    InvalidMagic,
    #[error("unsupported save version {0} (expected {SAVE_VERSION})")]
    UnsupportedVersion(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedItemStack {
    pub item_id: String,
    pub quantity: u32,
    pub upgrade_level: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedEquipment {
    pub weapon: Option<String>,
    pub armor: Option<String>,
    pub offhand: Option<String>,
    pub accessory: Option<String>,
    pub weapon_upgrade_level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedMerchantState {
    pub npc_id: String,
    pub last_restock_day: u32,
    pub stock: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedQuestState {
    pub quest_id: String,
    pub status: String,
    pub kill_counts: Vec<(String, u32)>,
    pub talked_npcs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedCompanion {
    pub companion_id: String,
    pub pos: [f32; 2],
    pub hp: u32,
    pub max_hp: u32,
    pub level: u32,
    pub xp: u32,
    pub loyalty: u8,
    pub stance: String,
    pub knocked_out: bool,
    pub personal_quest_unlocked: bool,
    pub equipment: SavedEquipment,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavePayload {
    pub class_id: String,
    pub player_pos: [f32; 2],
    pub hp: u32,
    pub stamina: f32,
    pub mana: f32,
    pub level: u32,
    pub xp: u32,
    pub gold: u32,
    pub str_val: u32,
    pub agi_val: u32,
    pub int_val: u32,
    pub cha_val: u32,
    pub unspent_attr_points: u32,
    pub unspent_skill_points: u32,
    pub unlocked_skills: Vec<String>,
    pub hotbar_skills: [Option<String>; 4],
    pub hotbar_consumables: [Option<String>; 2],
    pub torch_lit: bool,
    pub inventory: Vec<SavedItemStack>,
    pub equipment: SavedEquipment,
    pub clock_day: u32,
    pub clock_hour_f32: f32,
    pub weather: String,
    pub reputations: Vec<(String, i32)>,
    pub merchant_states: Vec<SavedMerchantState>,
    pub quests: Vec<SavedQuestState>,
    pub active_companion: Option<SavedCompanion>,
    pub benched_companions: Vec<SavedCompanion>,
    pub pulled_levers: Vec<String>,
    pub unlocked_secret_doors: Vec<String>,
    pub defeated_bosses: Vec<String>,
    pub opened_chests: Vec<String>,
    pub rng_seed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SaveFile {
    pub magic: [u8; 4],
    pub version: u32,
    pub payload: SavePayload,
}

impl SaveFile {
    pub fn new(payload: SavePayload) -> Self {
        Self {
            magic: SAVE_MAGIC,
            version: SAVE_VERSION,
            payload,
        }
    }
}

pub fn encode_save(save: &SaveFile, mut writer: impl Write) -> Result<(), SaveError> {
    bincode::serde::encode_into_std_write(save, &mut writer, bincode::config::standard())
        .map(|_| ())
        .map_err(|err| SaveError::Encode(err.to_string()))
}

pub fn decode_save(mut reader: impl Read) -> Result<SaveFile, SaveError> {
    let save: SaveFile =
        bincode::serde::decode_from_std_read(&mut reader, bincode::config::standard())
            .map_err(|err| SaveError::Decode(err.to_string()))?;
    if save.magic != SAVE_MAGIC {
        return Err(SaveError::InvalidMagic);
    }
    if save.version != SAVE_VERSION {
        return Err(SaveError::UnsupportedVersion(save.version));
    }
    Ok(save)
}

pub fn write_save_atomic(save_dir: &Path, slot: SaveSlot, save: &SaveFile) -> Result<PathBuf, SaveError> {
    fs::create_dir_all(save_dir).map_err(|source| SaveError::Io {
        path: save_dir.to_path_buf(),
        source,
    })?;
    let target = save_dir.join(slot.filename());
    let tmp = save_dir.join(format!("{}.tmp", slot.filename()));

    let file = File::create(&tmp).map_err(|source| SaveError::Io {
        path: tmp.clone(),
        source,
    })?;
    let mut writer = BufWriter::new(file);
    encode_save(save, &mut writer)?;
    writer.flush().map_err(|source| SaveError::Io {
        path: tmp.clone(),
        source,
    })?;
    let file = writer.into_inner().map_err(|err| SaveError::Io {
        path: tmp.clone(),
        source: err.into_error(),
    })?;
    // Sync file contents before atomic rename so power loss never leaves half-written saves.
    file.sync_all().map_err(|source| SaveError::Io {
        path: tmp.clone(),
        source,
    })?;
    fs::rename(&tmp, &target).map_err(|source| SaveError::Io {
        path: target.clone(),
        source,
    })?;
    Ok(target)
}

pub fn read_save_file(save_dir: &Path, slot: SaveSlot) -> Result<SaveFile, SaveError> {
    let path = save_dir.join(slot.filename());
    let file = File::open(&path).map_err(|source| SaveError::Io {
        path: path.clone(),
        source,
    })?;
    decode_save(BufReader::new(file))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSlotMetadata {
    pub slot: String,
    pub exists: bool,
    pub version: Option<u32>,
    pub class_id: Option<String>,
    pub player_level: Option<u32>,
    pub day: Option<u32>,
}

pub fn list_save_slots(save_dir: &Path) -> Vec<SaveSlotMetadata> {
    SaveSlot::ALL
        .iter()
        .map(|&slot| match read_save_file(save_dir, slot) {
            Ok(save) => SaveSlotMetadata {
                slot: slot.as_str().to_owned(),
                exists: true,
                version: Some(save.version),
                class_id: Some(save.payload.class_id),
                player_level: Some(save.payload.level),
                day: Some(save.payload.clock_day),
            },
            Err(_) => SaveSlotMetadata {
                slot: slot.as_str().to_owned(),
                exists: false,
                version: None,
                class_id: None,
                player_level: None,
                day: None,
            },
        })
        .collect()
}
