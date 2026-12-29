//! Opaque-box E2E test harness for Exiled Forge.
//!
//! All runtime interactions delegate directly to `exiled_forge::e2e_api::GameDriver`
//! against real repository assets and isolated temporary save directories.

pub mod paths {
    use std::path::PathBuf;

    pub fn e2e_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    pub fn repo_root() -> PathBuf {
        let root = e2e_root();
        root.parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| panic!("CARGO_MANIFEST_DIR has no parent: {}", root.display()))
    }

    pub fn assets_dir() -> PathBuf {
        repo_root().join("assets")
    }

    pub fn data_dir() -> PathBuf {
        assets_dir().join("data")
    }

    pub fn maps_dir() -> PathBuf {
        assets_dir().join("maps")
    }

    pub fn sprites_dir() -> PathBuf {
        assets_dir().join("sprites")
    }

    pub fn audio_dir() -> PathBuf {
        assets_dir().join("audio")
    }

    pub fn android_dir() -> PathBuf {
        repo_root().join("android")
    }

    pub fn validators_dir() -> PathBuf {
        e2e_root().join("validators")
    }

    pub fn temp_save_dir() -> Result<tempfile::TempDir, String> {
        tempfile::Builder::new()
            .prefix("exiled-forge-e2e-")
            .tempdir()
            .map_err(|err| format!("failed to create temporary save directory: {err}"))
    }
}

pub mod contract {
    pub use exiled_forge::e2e_api::GameDriver;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum AppStateName {
        Menu,
        Playing,
        Paused,
        Shop,
        GameOver,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AttributesSnapshot {
        pub str_val: u32,
        pub agi_val: u32,
        pub int_val: u32,
        pub cha_val: u32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct HotbarSkillSlot {
        pub skill_id: Option<String>,
        pub cooldown_remaining: f32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct HotbarSnapshot {
        pub skills: Vec<HotbarSkillSlot>,
        pub consumables: Vec<Option<String>>,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct PlayerSnapshot {
        pub pos: [f32; 2],
        pub hp: u32,
        pub max_hp: u32,
        pub stamina: f32,
        pub max_stamina: f32,
        pub mana: f32,
        pub max_mana: f32,
        pub level: u32,
        pub xp: u32,
        pub xp_next: u32,
        pub gold: u32,
        pub attributes: AttributesSnapshot,
        pub unspent_attr_points: u32,
        pub unspent_skill_points: u32,
        pub class_id: String,
        pub is_dodging: bool,
        pub is_invulnerable: bool,
        pub torch_lit: bool,
        pub active_hotbar: HotbarSnapshot,
        pub unlocked_skills: Vec<String>,
        pub defense: u32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct EnemySnapshot {
        pub id: String,
        pub archetype: String,
        pub pos: [f32; 2],
        pub hp: u32,
        pub max_hp: u32,
        pub alive: bool,
        pub active: bool,
        pub is_telegraphing: bool,
        pub telegraph_remaining_secs: f32,
        pub is_staggered: bool,
        pub boss_phase: u8,
        pub faction: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ItemStackSnapshot {
        pub item_id: String,
        pub name: String,
        pub rarity: String,
        pub kind: String,
        pub quantity: u32,
        pub upgrade_level: u8,
        pub buy_price: u32,
        pub sell_price: u32,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EquipmentSnapshot {
        pub weapon: Option<String>,
        pub armor: Option<String>,
        pub offhand: Option<String>,
        pub accessory: Option<String>,
        pub weapon_upgrade_level: u8,
        pub weapon_damage: u32,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShopItemSnapshot {
        pub item_id: String,
        pub quantity: u32,
        pub effective_buy_price: u32,
        pub effective_sell_price: u32,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShopSnapshot {
        pub npc_id: String,
        pub region: String,
        pub is_open: bool,
        pub last_restock_day: u32,
        pub items: Vec<ShopItemSnapshot>,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ClockSnapshot {
        pub day: u32,
        pub hour: u8,
        pub minute: u8,
        pub phase: String,
        pub ambient_light_intensity: f32,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct NpcSnapshot {
        pub npc_id: String,
        pub pos: [f32; 2],
        pub activity: String,
        pub shop_open: bool,
        pub alive: bool,
        pub visible: bool,
        pub hostile_to_player: bool,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct CompanionSnapshot {
        pub companion_id: String,
        pub name: String,
        pub pos: [f32; 2],
        pub hp: u32,
        pub max_hp: u32,
        pub level: u32,
        pub xp: u32,
        pub loyalty: u8,
        pub stance: String,
        pub knocked_out: bool,
        pub personal_quest_unlocked: bool,
        pub equipment: EquipmentSnapshot,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DialogueOptionSnapshot {
        pub index: usize,
        pub text: String,
        pub available: bool,
        pub requirement_hint: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DialogueSnapshot {
        pub npc_id: String,
        pub node_id: String,
        pub speaker: String,
        pub text: String,
        pub options: Vec<DialogueOptionSnapshot>,
        pub finished: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct QuestSnapshot {
        pub quest_id: String,
        pub title: String,
        pub is_main_quest: bool,
        pub region: String,
        pub status: String,
        pub objectives_completed: usize,
        pub objectives_total: usize,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct DungeonSnapshot {
        pub dungeon_id: String,
        pub is_procedural: bool,
        pub seed: Option<u64>,
        pub level_scale: u32,
        pub room_count: usize,
        pub layout_hash: u64,
        pub connected_entry_to_boss: bool,
        pub enemy_count: usize,
        pub secret_doors_unlocked: usize,
        pub traps_detected: usize,
        pub boss_defeated: bool,
        pub lever_ids: Vec<String>,
        pub lore_note_ids: Vec<String>,
        pub trap_positions: Vec<[f32; 2]>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SaveSlotInfo {
        pub slot: String,
        pub exists: bool,
        pub version: Option<u32>,
        pub class_id: Option<String>,
        pub player_level: Option<u32>,
        pub day: Option<u32>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AudioSnapshot {
        pub current_bgm: Option<String>,
        pub active_ambience: Option<String>,
        pub recent_sfx_count: usize,
        pub paused: bool,
    }

    // Adapters isolate E2E tests from minor struct field naming differences in exiled_forge::e2e_api.
    pub(crate) fn adapt_app_state(raw: exiled_forge::e2e_api::AppStateName) -> AppStateName {
        match raw {
            exiled_forge::e2e_api::AppStateName::Menu => AppStateName::Menu,
            exiled_forge::e2e_api::AppStateName::Playing => AppStateName::Playing,
            exiled_forge::e2e_api::AppStateName::Paused => AppStateName::Paused,
            exiled_forge::e2e_api::AppStateName::Shop => AppStateName::Shop,
            exiled_forge::e2e_api::AppStateName::GameOver => AppStateName::GameOver,
        }
    }

    pub(crate) fn adapt_player(raw: exiled_forge::e2e_api::PlayerSnapshot) -> PlayerSnapshot {
        PlayerSnapshot {
            pos: raw.pos,
            hp: raw.hp,
            max_hp: raw.max_hp,
            stamina: raw.stamina,
            max_stamina: raw.max_stamina,
            mana: raw.mana,
            max_mana: raw.max_mana,
            level: raw.level,
            xp: raw.xp,
            xp_next: raw.xp_next,
            gold: raw.gold,
            attributes: AttributesSnapshot {
                str_val: raw.attributes.str_val,
                agi_val: raw.attributes.agi_val,
                int_val: raw.attributes.int_val,
                cha_val: raw.attributes.cha_val,
            },
            unspent_attr_points: raw.unspent_attr_points,
            unspent_skill_points: raw.unspent_skill_points,
            class_id: raw.class_id,
            is_dodging: raw.is_dodging,
            is_invulnerable: raw.is_invulnerable,
            torch_lit: raw.torch_lit,
            active_hotbar: HotbarSnapshot {
                skills: raw
                    .active_hotbar
                    .skills
                    .into_iter()
                    .map(|s| HotbarSkillSlot {
                        skill_id: s.skill_id,
                        cooldown_remaining: s.cooldown_remaining,
                    })
                    .collect(),
                consumables: raw.active_hotbar.consumables,
            },
            unlocked_skills: raw.unlocked_skills,
            defense: raw.defense,
        }
    }

    pub(crate) fn adapt_enemy(raw: exiled_forge::e2e_api::EnemySnapshot) -> EnemySnapshot {
        EnemySnapshot {
            id: raw.id,
            archetype: raw.archetype,
            pos: raw.pos,
            hp: raw.hp,
            max_hp: raw.max_hp,
            alive: raw.alive,
            active: raw.active,
            is_telegraphing: raw.is_telegraphing,
            telegraph_remaining_secs: raw.telegraph_remaining_secs,
            is_staggered: raw.is_staggered,
            boss_phase: raw.boss_phase,
            faction: raw.faction,
        }
    }

    pub(crate) fn adapt_item_stack(
        raw: exiled_forge::e2e_api::ItemStackSnapshot,
    ) -> ItemStackSnapshot {
        ItemStackSnapshot {
            item_id: raw.item_id,
            name: raw.name,
            rarity: raw.rarity,
            kind: raw.kind,
            quantity: raw.quantity,
            upgrade_level: raw.upgrade_level,
            buy_price: raw.buy_price,
            sell_price: raw.sell_price,
        }
    }

    pub(crate) fn adapt_equipment(
        raw: exiled_forge::e2e_api::EquipmentSnapshot,
    ) -> EquipmentSnapshot {
        EquipmentSnapshot {
            weapon: raw.weapon,
            armor: raw.armor,
            offhand: raw.offhand,
            accessory: raw.accessory,
            weapon_upgrade_level: raw.weapon_upgrade_level,
            weapon_damage: raw.weapon_damage,
        }
    }

    pub(crate) fn adapt_shop(raw: exiled_forge::e2e_api::ShopSnapshot) -> ShopSnapshot {
        ShopSnapshot {
            npc_id: raw.npc_id,
            region: raw.region,
            is_open: raw.is_open,
            last_restock_day: raw.last_restock_day,
            items: raw
                .items
                .into_iter()
                .map(|i| ShopItemSnapshot {
                    item_id: i.item_id,
                    quantity: i.quantity,
                    effective_buy_price: i.effective_buy_price,
                    effective_sell_price: i.effective_sell_price,
                })
                .collect(),
        }
    }

    pub(crate) fn adapt_clock(raw: exiled_forge::e2e_api::ClockSnapshot) -> ClockSnapshot {
        ClockSnapshot {
            day: raw.day,
            hour: raw.hour,
            minute: raw.minute,
            phase: raw.phase,
            ambient_light_intensity: raw.ambient_light_intensity,
        }
    }

    pub(crate) fn adapt_npc(raw: exiled_forge::e2e_api::NpcSnapshot) -> NpcSnapshot {
        NpcSnapshot {
            npc_id: raw.npc_id,
            pos: raw.pos,
            activity: raw.activity,
            shop_open: raw.shop_open,
            alive: raw.alive,
            visible: raw.visible,
            hostile_to_player: raw.hostile_to_player,
        }
    }

    pub(crate) fn adapt_companion(
        raw: exiled_forge::e2e_api::CompanionSnapshot,
    ) -> CompanionSnapshot {
        CompanionSnapshot {
            companion_id: raw.companion_id,
            name: raw.name,
            pos: raw.pos,
            hp: raw.hp,
            max_hp: raw.max_hp,
            level: raw.level,
            xp: raw.xp,
            loyalty: raw.loyalty,
            stance: raw.stance,
            knocked_out: raw.knocked_out,
            personal_quest_unlocked: raw.personal_quest_unlocked,
            equipment: adapt_equipment(raw.equipment),
        }
    }

    pub(crate) fn adapt_dialogue(raw: exiled_forge::e2e_api::DialogueSnapshot) -> DialogueSnapshot {
        DialogueSnapshot {
            npc_id: raw.npc_id,
            node_id: raw.node_id,
            speaker: raw.speaker,
            text: raw.text,
            options: raw
                .options
                .into_iter()
                .map(|o| DialogueOptionSnapshot {
                    index: o.index,
                    text: o.text,
                    available: o.available,
                    requirement_hint: o.requirement_hint,
                })
                .collect(),
            finished: raw.finished,
        }
    }

    pub(crate) fn adapt_quest(raw: exiled_forge::e2e_api::QuestSnapshot) -> QuestSnapshot {
        QuestSnapshot {
            quest_id: raw.quest_id,
            title: raw.title,
            is_main_quest: raw.is_main_quest,
            region: raw.region,
            status: raw.status,
            objectives_completed: raw.objectives_completed,
            objectives_total: raw.objectives_total,
        }
    }

    pub(crate) fn adapt_dungeon(raw: exiled_forge::e2e_api::DungeonSnapshot) -> DungeonSnapshot {
        DungeonSnapshot {
            dungeon_id: raw.dungeon_id,
            is_procedural: raw.is_procedural,
            seed: raw.seed,
            level_scale: raw.level_scale,
            room_count: raw.room_count,
            layout_hash: raw.layout_hash,
            connected_entry_to_boss: raw.connected_entry_to_boss,
            enemy_count: raw.enemy_count,
            secret_doors_unlocked: raw.secret_doors_unlocked,
            traps_detected: raw.traps_detected,
            boss_defeated: raw.boss_defeated,
            lever_ids: raw.lever_ids,
            lore_note_ids: raw.lore_note_ids,
            trap_positions: raw.trap_positions,
        }
    }

    pub(crate) fn adapt_save_slot(raw: exiled_forge::e2e_api::SaveSlotInfo) -> SaveSlotInfo {
        SaveSlotInfo {
            slot: raw.slot,
            exists: raw.exists,
            version: raw.version,
            class_id: raw.class_id,
            player_level: raw.player_level,
            day: raw.day,
        }
    }

    pub(crate) fn adapt_audio(raw: exiled_forge::e2e_api::AudioSnapshot) -> AudioSnapshot {
        AudioSnapshot {
            current_bgm: raw.current_bgm,
            active_ambience: raw.active_ambience,
            recent_sfx_count: raw.recent_sfx_count,
            paused: raw.paused,
        }
    }
}

pub mod oracles {
    pub const TILE_SIZE_PX: f32 = 16.0;
    pub const CHUNK_TILES: i32 = 32;
    pub const CHUNK_SIZE_PX: f32 = 512.0;

    pub fn expect_xp_next(level: u32) -> u32 {
        (100.0 * f64::from(level.max(1)).powf(1.55)).round() as u32
    }

    pub fn expect_max_hp(level: u32, str_val: u32) -> u32 {
        80 + str_val * 10 + level.saturating_sub(1) * 12
    }

    pub fn expect_max_stamina(level: u32, agi_val: u32) -> f32 {
        (80 + agi_val * 8 + level.saturating_sub(1) * 4) as f32
    }

    pub fn expect_max_mana(level: u32, int_val: u32) -> f32 {
        (40 + int_val * 10 + level.saturating_sub(1) * 6) as f32
    }

    pub fn expect_buy_discount_ratio(rep: i32) -> f32 {
        let clamped = rep.clamp(-100, 100);
        if clamped > 0 {
            (clamped as f32 / 100.0) * 0.20
        } else {
            0.0
        }
    }

    pub fn expect_buy_price(base_buy: u32, rep: i32) -> u32 {
        ((base_buy as f32) * (1.0 - expect_buy_discount_ratio(rep)))
            .round()
            .max(1.0) as u32
    }

    pub fn expect_resale_ratio(rep: i32, cha: u32) -> f32 {
        let cha_term = (cha.min(20) as f32 / 20.0) * 0.10;
        let rep_term = ((rep.clamp(-100, 100) + 100) as f32 / 200.0) * 0.10;
        (0.40 + cha_term + rep_term).clamp(0.40, 0.60)
    }

    pub fn expect_sell_price(base_buy: u32, rep: i32, cha: u32) -> u32 {
        ((base_buy as f32) * expect_resale_ratio(rep, cha))
            .round()
            .max(1.0) as u32
    }

    pub fn expect_upgraded_weapon_damage(base_damage: u32, upgrade_level: u8) -> u32 {
        let pct_bonus = ((base_damage as f32) * 0.15 * f32::from(upgrade_level)).round() as u32;
        let min_bonus = 2 * u32::from(upgrade_level);
        base_damage + pct_bonus.max(min_bonus)
    }

    pub fn chunk_coords_for_pos(pos: [f32; 2]) -> (i32, i32) {
        (
            (pos[0] / CHUNK_SIZE_PX).floor() as i32,
            (pos[1] / CHUNK_SIZE_PX).floor() as i32,
        )
    }

    pub fn chebyshev_distance(a: (i32, i32), b: (i32, i32)) -> i32 {
        (a.0 - b.0).abs().max((a.1 - b.1).abs())
    }

    pub fn distance_2d(a: [f32; 2], b: [f32; 2]) -> f32 {
        let dx = a[0] - b[0];
        let dy = a[1] - b[1];
        (dx * dx + dy * dy).sqrt()
    }
}

pub mod harness {
    use std::path::{Path, PathBuf};

    use crate::contract::{
        self, AppStateName, AudioSnapshot, ClockSnapshot, CompanionSnapshot, DialogueSnapshot,
        DungeonSnapshot, EnemySnapshot, EquipmentSnapshot, GameDriver, ItemStackSnapshot,
        NpcSnapshot, PlayerSnapshot, QuestSnapshot, SaveSlotInfo, ShopSnapshot,
    };
    use crate::oracles::distance_2d;
    use crate::paths;

    pub struct TestSession {
        // Drop order guarantee: driver drops before save_dir removes temporary files.
        driver: GameDriver,
        save_dir: tempfile::TempDir,
        assets_dir: PathBuf,
    }

    impl TestSession {
        pub fn new() -> Result<Self, String> {
            let assets_dir = paths::assets_dir();
            let save_dir = paths::temp_save_dir()?;
            Self::with_paths(assets_dir, save_dir)
        }

        pub fn new_with_seed(seed: u64) -> Result<Self, String> {
            let assets_dir = paths::assets_dir();
            let save_dir = paths::temp_save_dir()?;
            let driver = GameDriver::new_with_seed(&assets_dir, save_dir.path(), seed)?;
            Ok(Self {
                driver,
                save_dir,
                assets_dir,
            })
        }

        pub fn start_class(class: &str) -> Result<Self, String> {
            let mut session = Self::new()?;
            session.start_new_game(class)?;
            // Warm up past Bevy 0.20's first ManualDuration tick (dt == 0.0).
            session.step_ticks(2);
            Ok(session)
        }

        pub fn start_class_with_seed(class: &str, seed: u64) -> Result<Self, String> {
            let mut session = Self::new_with_seed(seed)?;
            session.start_new_game(class)?;
            session.step_ticks(2);
            Ok(session)
        }

        pub fn with_paths(
            assets_dir: PathBuf,
            save_dir: tempfile::TempDir,
        ) -> Result<Self, String> {
            let driver = GameDriver::new(&assets_dir, save_dir.path())?;
            Ok(Self {
                driver,
                save_dir,
                assets_dir,
            })
        }

        pub fn with_save_dir(save_dir: tempfile::TempDir) -> Result<Self, String> {
            Self::with_paths(paths::assets_dir(), save_dir)
        }

        pub fn into_save_dir(self) -> tempfile::TempDir {
            let Self {
                driver,
                save_dir,
                assets_dir: _,
            } = self;
            drop(driver);
            save_dir
        }

        pub fn reopen_same_saves(self) -> Result<Self, String> {
            let assets_dir = self.assets_dir.clone();
            let save_dir = self.into_save_dir();
            Self::with_paths(assets_dir, save_dir)
        }

        pub fn save_dir_path(&self) -> &Path {
            self.save_dir.path()
        }

        pub fn assets_dir_path(&self) -> &Path {
            &self.assets_dir
        }

        // Lifecycle
        pub fn start_new_game(&mut self, class: &str) -> Result<(), String> {
            self.driver.start_new_game(class)
        }

        pub fn step_ticks(&mut self, n: u32) {
            self.driver.step_ticks(n);
        }

        pub fn step_seconds(&mut self, secs: f32) {
            self.driver.step_seconds(secs);
        }

        pub fn app_state(&self) -> AppStateName {
            contract::adapt_app_state(self.driver.app_state())
        }

        pub fn set_pause(&mut self, paused: bool) {
            self.driver.set_pause(paused);
        }

        pub fn trigger_suspend(&mut self) {
            self.driver.trigger_suspend();
        }

        pub fn trigger_resume(&mut self) {
            self.driver.trigger_resume();
        }

        // Input and movement
        pub fn set_move_input(&mut self, dx: f32, dy: f32) {
            self.driver.set_move_input(dx, dy);
        }

        pub fn set_touch_joystick(&mut self, finger_id: u64, dx: f32, dy: f32) {
            self.driver.set_touch_joystick(finger_id, dx, dy);
        }

        pub fn press_touch_button(&mut self, finger_id: u64, button: &str) {
            self.driver.press_touch_button(finger_id, button);
        }

        pub fn release_touch(&mut self, finger_id: u64) {
            self.driver.release_touch(finger_id);
        }

        pub fn set_sprint(&mut self, active: bool) {
            self.driver.set_sprint(active);
        }

        pub fn trigger_dodge(&mut self) {
            self.driver.trigger_dodge();
        }

        pub fn trigger_attack(&mut self) {
            self.driver.trigger_attack();
        }

        pub fn set_block(&mut self, active: bool) {
            self.driver.set_block(active);
        }

        pub fn use_hotbar_skill(&mut self, slot: usize) {
            self.driver.use_hotbar_skill(slot);
        }

        pub fn use_hotbar_consumable(&mut self, slot: usize) {
            self.driver.use_hotbar_consumable(slot);
        }

        pub fn rebind_action(&mut self, action: &str, key: &str) -> Result<(), String> {
            self.driver.rebind_action(action, key)
        }

        // Combat and RPG
        pub fn player_snapshot(&self) -> PlayerSnapshot {
            contract::adapt_player(self.driver.player_snapshot())
        }

        pub fn nearby_enemies(&self) -> Vec<EnemySnapshot> {
            self.driver
                .nearby_enemies()
                .into_iter()
                .map(contract::adapt_enemy)
                .collect()
        }

        pub fn hitstop_remaining_ms(&self) -> f32 {
            self.driver.hitstop_remaining_ms()
        }

        pub fn recent_damage_numbers(&self) -> Vec<u32> {
            self.driver.recent_damage_numbers()
        }

        pub fn last_combat_events(&self) -> Vec<String> {
            self.driver.last_combat_events()
        }

        pub fn allocate_attribute(&mut self, attr: &str) -> Result<(), String> {
            self.driver.allocate_attribute(attr)
        }

        pub fn unlock_skill(&mut self, skill_id: &str) -> Result<(), String> {
            self.driver.unlock_skill(skill_id)
        }

        // Inventory, equipment, shop, and blacksmith
        pub fn inventory_items(&self) -> Vec<ItemStackSnapshot> {
            self.driver
                .inventory_items()
                .into_iter()
                .map(contract::adapt_item_stack)
                .collect()
        }

        pub fn equipped_items(&self) -> EquipmentSnapshot {
            contract::adapt_equipment(self.driver.equipped_items())
        }

        pub fn equip_item(&mut self, item_id: &str) -> Result<(), String> {
            self.driver.equip_item(item_id)
        }

        pub fn interact_merchant(&mut self, npc_id: &str) -> Result<ShopSnapshot, String> {
            self.driver
                .interact_merchant(npc_id)
                .map(contract::adapt_shop)
        }

        pub fn buy_item(&mut self, npc_id: &str, item_id: &str) -> Result<(), String> {
            self.driver.buy_item(npc_id, item_id)
        }

        pub fn sell_item(&mut self, npc_id: &str, item_id: &str) -> Result<(), String> {
            self.driver.sell_item(npc_id, item_id)
        }

        pub fn upgrade_weapon(&mut self, item_id: &str) -> Result<u8, String> {
            self.driver.upgrade_weapon(item_id)
        }

        pub fn craft_recipe(&mut self, recipe_id: &str) -> Result<(), String> {
            self.driver.craft_recipe(recipe_id)
        }

        // Living world
        pub fn world_clock(&self) -> ClockSnapshot {
            contract::adapt_clock(self.driver.world_clock())
        }

        pub fn advance_game_hours(&mut self, hours: f32) {
            self.driver.advance_game_hours(hours);
        }

        pub fn npc_snapshot(&self, npc_id: &str) -> Option<NpcSnapshot> {
            self.driver.npc_snapshot(npc_id).map(contract::adapt_npc)
        }

        pub fn weather(&self) -> String {
            self.driver.weather()
        }

        pub fn active_chunk_count(&self) -> usize {
            self.driver.active_chunk_count()
        }

        pub fn loaded_chunk_coords(&self) -> Vec<(i32, i32)> {
            self.driver.loaded_chunk_coords()
        }

        pub fn region_reputation(&self, region: &str) -> i32 {
            self.driver.region_reputation(region)
        }

        pub fn faction_skirmish_count(&self) -> u32 {
            self.driver.faction_skirmish_count()
        }

        // Companion and narrative
        pub fn recruit_companion(&mut self, companion_id: &str) -> Result<(), String> {
            self.driver.recruit_companion(companion_id)
        }

        pub fn swap_active_companion(&mut self, companion_id: &str) -> Result<(), String> {
            self.driver.swap_active_companion(companion_id)
        }

        pub fn active_companion(&self) -> Option<CompanionSnapshot> {
            self.driver
                .active_companion()
                .map(contract::adapt_companion)
        }

        pub fn benched_companions(&self) -> Vec<CompanionSnapshot> {
            self.driver
                .benched_companions()
                .into_iter()
                .map(contract::adapt_companion)
                .collect()
        }

        pub fn set_companion_stance(&mut self, stance: &str) -> Result<(), String> {
            self.driver.set_companion_stance(stance)
        }

        pub fn equip_companion_item(&mut self, slot: &str, item_id: &str) -> Result<(), String> {
            self.driver.equip_companion_item(slot, item_id)
        }

        pub fn revive_companion_with_potion(&mut self) -> Result<(), String> {
            self.driver.revive_companion_with_potion()
        }

        pub fn start_dialogue(&mut self, npc_id: &str) -> Result<DialogueSnapshot, String> {
            self.driver
                .start_dialogue(npc_id)
                .map(contract::adapt_dialogue)
        }

        pub fn choose_dialogue_option(&mut self, index: usize) -> Result<DialogueSnapshot, String> {
            self.driver
                .choose_dialogue_option(index)
                .map(contract::adapt_dialogue)
        }

        pub fn quest_status(&self, quest_id: &str) -> Option<QuestSnapshot> {
            self.driver
                .quest_status(quest_id)
                .map(contract::adapt_quest)
        }

        // Dungeons, save, and audio
        pub fn enter_handcrafted_dungeon(
            &mut self,
            dungeon_id: &str,
        ) -> Result<DungeonSnapshot, String> {
            self.driver
                .enter_handcrafted_dungeon(dungeon_id)
                .map(contract::adapt_dungeon)
        }

        pub fn enter_procedural_dungeon(&mut self, seed: u64) -> Result<DungeonSnapshot, String> {
            self.driver
                .enter_procedural_dungeon(seed)
                .map(contract::adapt_dungeon)
        }

        pub fn exit_dungeon(&mut self) -> Result<(), String> {
            self.driver.exit_dungeon()
        }

        pub fn pull_dungeon_lever(&mut self, lever_id: &str) -> Result<(), String> {
            self.driver.pull_dungeon_lever(lever_id)
        }

        pub fn inspect_lore_note(&mut self, note_id: &str) -> Result<String, String> {
            self.driver.inspect_lore_note(note_id)
        }

        pub fn save_game(&mut self, slot: &str) -> Result<(), String> {
            self.driver.save_game(slot)
        }

        pub fn load_game(&mut self, slot: &str) -> Result<(), String> {
            self.driver.load_game(slot)
        }

        pub fn list_saves(&self) -> Vec<SaveSlotInfo> {
            self.driver
                .list_saves()
                .into_iter()
                .map(contract::adapt_save_slot)
                .collect()
        }

        pub fn audio_state(&self) -> AudioSnapshot {
            contract::adapt_audio(self.driver.audio_state())
        }

        // High-level opaque-box workflows composed solely from public driver actions
        pub fn advance_to_hour(&mut self, target_hour: u8) {
            let clk = self.world_clock();
            let current_hours = f32::from(clk.hour) + f32::from(clk.minute) / 60.0;
            let target = f32::from(target_hour % 24);
            let mut delta = target - current_hours;
            if delta < 0.0 {
                delta += 24.0;
            }
            if delta > 0.001 {
                self.advance_game_hours(delta);
            }
            self.step_ticks(4);
        }

        pub fn advance_until_weather(
            &mut self,
            target_weather: &str,
            max_hours: u32,
        ) -> Result<u32, String> {
            if self.weather().eq_ignore_ascii_case(target_weather) {
                return Ok(0);
            }
            for elapsed in 1..=max_hours {
                self.advance_game_hours(1.0);
                self.step_ticks(4);
                if self.weather().eq_ignore_ascii_case(target_weather) {
                    return Ok(elapsed);
                }
            }
            Err(format!(
                "weather did not reach '{target_weather}' within {max_hours} game hours (current='{}')",
                self.weather()
            ))
        }

        pub fn walk_toward(&mut self, target: [f32; 2], stop_dist: f32, max_secs: f32) -> [f32; 2] {
            let step_dt = 0.05_f32;
            let max_steps = (max_secs / step_dt).ceil().max(1.0) as u32;
            for _ in 0..max_steps {
                let pos = self.player_snapshot().pos;
                let dx = target[0] - pos[0];
                let dy = target[1] - pos[1];
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= stop_dist {
                    break;
                }
                self.set_move_input(dx / dist, dy / dist);
                self.step_seconds(step_dt);
            }
            self.set_move_input(0.0, 0.0);
            self.step_ticks(1);
            self.player_snapshot().pos
        }

        pub fn walk_until_wall(
            &mut self,
            dir_x: f32,
            dir_y: f32,
            max_secs: f32,
        ) -> Result<[f32; 2], String> {
            let step_dt = 0.1_f32;
            let max_steps = (max_secs / step_dt).ceil().max(1.0) as u32;
            self.set_move_input(dir_x, dir_y);
            let mut prev = self.player_snapshot().pos;
            let mut stalled_steps = 0_u32;
            for _ in 0..max_steps {
                self.step_seconds(step_dt);
                let cur = self.player_snapshot().pos;
                if distance_2d(prev, cur) < 0.25 {
                    stalled_steps += 1;
                    if stalled_steps >= 2 {
                        self.set_move_input(0.0, 0.0);
                        return Ok(cur);
                    }
                } else {
                    stalled_steps = 0;
                }
                prev = cur;
            }
            self.set_move_input(0.0, 0.0);
            Err(format!(
                "player did not encounter a wall within {max_secs}s moving ({dir_x}, {dir_y})"
            ))
        }

        pub fn walk_to_npc(&mut self, npc_id: &str, max_secs: f32) -> Result<NpcSnapshot, String> {
            let npc = self
                .npc_snapshot(npc_id)
                .ok_or_else(|| format!("NPC '{npc_id}' not found"))?;
            self.walk_toward(npc.pos, 24.0, max_secs);
            self.npc_snapshot(npc_id)
                .ok_or_else(|| format!("NPC '{npc_id}' vanished after walking"))
        }

        pub fn find_nearest_enemy(
            &mut self,
            archetype: Option<&str>,
            max_explore_secs: f32,
        ) -> Result<EnemySnapshot, String> {
            let matches_enemy = |e: &EnemySnapshot| -> bool {
                e.alive
                    && match archetype {
                        Some(want) => {
                            e.archetype.eq_ignore_ascii_case(want)
                                || e.id
                                    .to_ascii_lowercase()
                                    .contains(&want.to_ascii_lowercase())
                        }
                        None => true,
                    }
            };

            let pick_nearest = |player_pos: [f32; 2], list: Vec<EnemySnapshot>| {
                list.into_iter().filter(matches_enemy).min_by(|a, b| {
                    distance_2d(player_pos, a.pos).total_cmp(&distance_2d(player_pos, b.pos))
                })
            };

            if let Some(found) = pick_nearest(self.player_snapshot().pos, self.nearby_enemies()) {
                return Ok(found);
            }

            let dirs = [(1.0_f32, 0.0_f32), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
            let per_dir_secs = (max_explore_secs / dirs.len() as f32).max(0.5);
            let step_dt = 0.25_f32;
            let steps_per_dir = (per_dir_secs / step_dt).ceil().max(1.0) as u32;

            for (dx, dy) in dirs {
                self.set_move_input(dx, dy);
                for _ in 0..steps_per_dir {
                    self.step_seconds(step_dt);
                    if let Some(found) =
                        pick_nearest(self.player_snapshot().pos, self.nearby_enemies())
                    {
                        self.set_move_input(0.0, 0.0);
                        return Ok(found);
                    }
                }
            }
            self.set_move_input(0.0, 0.0);
            Err(format!(
                "no live enemy matching {:?} found after exploring {max_explore_secs}s",
                archetype
            ))
        }

        pub fn walk_to_nearest_enemy(
            &mut self,
            archetype: Option<&str>,
            stop_dist: f32,
            max_secs: f32,
        ) -> Result<EnemySnapshot, String> {
            let target = self.find_nearest_enemy(archetype, max_secs * 0.5)?;
            self.walk_toward(target.pos, stop_dist, max_secs * 0.5);
            self.nearby_enemies()
                .into_iter()
                .find(|e| e.id == target.id && e.alive)
                .or_else(|| {
                    let p = self.player_snapshot().pos;
                    self.nearby_enemies()
                        .into_iter()
                        .filter(|e| e.alive)
                        .min_by(|a, b| distance_2d(p, a.pos).total_cmp(&distance_2d(p, b.pos)))
                })
                .ok_or_else(|| format!("enemy '{}' disappeared while approaching", target.id))
        }

        pub fn wait_for_enemy_telegraph(
            &mut self,
            enemy_id: &str,
            max_secs: f32,
        ) -> Result<f32, String> {
            let max_ticks = (max_secs * 60.0).ceil().max(1.0) as u32;
            for tick in 0..max_ticks {
                if let Some(enemy) = self
                    .nearby_enemies()
                    .into_iter()
                    .find(|e| e.id == enemy_id && e.alive)
                    && enemy.is_telegraphing
                {
                    return Ok(tick as f32 / 60.0);
                }
                self.step_ticks(1);
            }
            Err(format!(
                "enemy '{enemy_id}' did not begin heavy telegraph within {max_secs}s"
            ))
        }

        pub fn defeat_enemy(
            &mut self,
            archetype: Option<&str>,
            max_secs: f32,
        ) -> Result<EnemySnapshot, String> {
            let initial = self.walk_to_nearest_enemy(archetype, 22.0, max_secs * 0.4)?;
            let target_id = initial.id.clone();
            let mut elapsed = 0.0_f32;
            while elapsed < max_secs {
                let maybe = self
                    .nearby_enemies()
                    .into_iter()
                    .find(|e| e.id == target_id);
                let Some(enemy) = maybe else {
                    return Ok(initial);
                };
                if !enemy.alive || enemy.hp == 0 {
                    return Ok(enemy);
                }
                let p = self.player_snapshot();
                if p.hp == 0 {
                    return Err("player died before defeating target enemy".to_string());
                }
                if enemy.is_telegraphing && p.stamina >= 22.0 {
                    self.trigger_dodge();
                    self.step_seconds(0.30);
                    elapsed += 0.30;
                    continue;
                }
                let dist = distance_2d(p.pos, enemy.pos);
                if dist > 24.0 {
                    self.walk_toward(enemy.pos, 20.0, 0.5);
                    elapsed += 0.5;
                } else {
                    let dx = enemy.pos[0] - p.pos[0];
                    let dy = enemy.pos[1] - p.pos[1];
                    let norm = (dx * dx + dy * dy).sqrt().max(0.001);
                    self.set_move_input(dx / norm, dy / norm);
                    self.step_ticks(1);
                    self.set_move_input(0.0, 0.0);
                    self.trigger_attack();
                    self.step_seconds(0.25);
                    elapsed += 0.25;
                }
            }
            Err(format!(
                "failed to defeat enemy '{target_id}' within {max_secs}s"
            ))
        }

        pub fn open_merchant_during_business_hours(
            &mut self,
            npc_id: &str,
        ) -> Result<ShopSnapshot, String> {
            self.advance_to_hour(10);
            self.walk_to_npc(npc_id, 6.0)?;
            let shop = self.interact_merchant(npc_id)?;
            self.step_ticks(2);
            Ok(shop)
        }

        pub fn find_consumable_slot(&self, keyword: &str) -> Option<usize> {
            let needle = keyword.to_ascii_lowercase();
            self.player_snapshot()
                .active_hotbar
                .consumables
                .iter()
                .position(|slot| {
                    slot.as_deref()
                        .map(|id| id.to_ascii_lowercase().contains(&needle))
                        .unwrap_or(false)
                })
        }

        pub fn find_skill_slot(&self, keyword: &str) -> Option<usize> {
            let needle = keyword.to_ascii_lowercase();
            self.player_snapshot()
                .active_hotbar
                .skills
                .iter()
                .position(|slot| {
                    slot.skill_id
                        .as_deref()
                        .map(|id| id.to_ascii_lowercase().contains(&needle))
                        .unwrap_or(false)
                })
        }

        pub fn item_quantity(&self, item_id: &str) -> u32 {
            self.inventory_items()
                .iter()
                .filter(|s| s.item_id == item_id)
                .map(|s| s.quantity)
                .sum()
        }

        pub fn complete_millers_cellar(&mut self) -> Result<(), String> {
            self.advance_to_hour(10);
            self.walk_to_npc("miller_bram", 8.0)?;
            let dlg = self.start_dialogue("miller_bram")?;
            let accept_idx = dlg
                .options
                .iter()
                .find(|opt| opt.available)
                .map(|opt| opt.index)
                .ok_or_else(|| "no available accept option in miller_bram dialogue".to_string())?;
            self.choose_dialogue_option(accept_idx)?;
            self.step_ticks(2);

            for _ in 0..6 {
                self.defeat_enemy(Some("crypt_rat"), 15.0)?;
            }

            self.walk_to_npc("miller_bram", 8.0)?;
            let turn_in = self.start_dialogue("miller_bram")?;
            if let Some(opt) = turn_in.options.iter().find(|o| o.available) {
                self.choose_dialogue_option(opt.index)?;
            }
            self.step_ticks(4);
            Ok(())
        }

        pub fn level_up_to(&mut self, target_level: u32) -> Result<PlayerSnapshot, String> {
            if self.player_snapshot().level >= target_level {
                return Ok(self.player_snapshot());
            }
            let _ = self.complete_millers_cellar();
            let mut kills = 0_u32;
            while self.player_snapshot().level < target_level && kills < 25 {
                if self.defeat_enemy(None, 15.0).is_err() {
                    let _ = self.enter_procedural_dungeon(100 + u64::from(kills));
                    self.defeat_enemy(None, 15.0)?;
                    let _ = self.exit_dungeon();
                }
                kills += 1;
            }
            let snap = self.player_snapshot();
            if snap.level >= target_level {
                Ok(snap)
            } else {
                Err(format!(
                    "player reached level {} instead of target level {target_level}",
                    snap.level
                ))
            }
        }

        pub fn raise_oakhaven_rep_to(&mut self, target_rep: i32) -> Result<i32, String> {
            let _ = self.complete_millers_cellar();
            for npc_id in ["miller_bram", "captain_aldric", "innkeeper_mara"] {
                if self.region_reputation("Oakhaven") >= target_rep {
                    break;
                }
                if self.walk_to_npc(npc_id, 6.0).is_ok()
                    && let Ok(mut dlg) = self.start_dialogue(npc_id)
                {
                    let mut depth = 0_u32;
                    while !dlg.finished && depth < 6 {
                        let next_opt = dlg.options.iter().find(|o| {
                            o.available
                                && !o.text.to_ascii_lowercase().contains("betray")
                                && !o.text.to_ascii_lowercase().contains("refuse")
                                && !o.text.to_ascii_lowercase().contains("attack")
                        });
                        let Some(opt) = next_opt else {
                            break;
                        };
                        dlg = self.choose_dialogue_option(opt.index)?;
                        depth += 1;
                    }
                }
            }
            let rep = self.region_reputation("Oakhaven");
            if rep >= target_rep {
                Ok(rep)
            } else {
                Err(format!(
                    "Oakhaven reputation reached {rep}, below required {target_rep}"
                ))
            }
        }

        pub fn lower_oakhaven_rep_to(&mut self, target_rep: i32) -> Result<i32, String> {
            self.advance_to_hour(10);
            for _ in 0..12 {
                if self.region_reputation("Oakhaven") <= target_rep {
                    break;
                }
                if self.walk_to_npc("captain_aldric", 6.0).is_ok() {
                    self.trigger_attack();
                    self.step_seconds(0.35);
                }
            }
            let rep = self.region_reputation("Oakhaven");
            if rep <= target_rep {
                Ok(rep)
            } else {
                Err(format!(
                    "Oakhaven reputation is {rep}, above hostile threshold {target_rep}"
                ))
            }
        }

        pub fn acquire_gold_and_materials_for_upgrade(
            &mut self,
            min_gold: u32,
        ) -> Result<(), String> {
            let _ = self.complete_millers_cellar();
            let mut rounds = 0_u32;
            while self.player_snapshot().gold < min_gold && rounds < 20 {
                if self.defeat_enemy(None, 12.0).is_err() {
                    self.enter_procedural_dungeon(500 + u64::from(rounds))?;
                    let _ = self.defeat_enemy(None, 12.0);
                    let _ = self.exit_dungeon();
                }
                rounds += 1;
            }
            if self.player_snapshot().gold >= min_gold {
                Ok(())
            } else {
                Err(format!(
                    "player gold {} below required {min_gold} after farming",
                    self.player_snapshot().gold
                ))
            }
        }
    }

    pub fn new_driver() -> TestSession {
        TestSession::new().unwrap_or_else(|err| panic!("failed to boot GameDriver: {err}"))
    }

    pub fn new_seeded_driver(seed: u64) -> TestSession {
        TestSession::new_with_seed(seed)
            .unwrap_or_else(|err| panic!("failed to boot seeded GameDriver({seed}): {err}"))
    }

    pub fn new_started_driver(class: &str) -> TestSession {
        TestSession::start_class(class)
            .unwrap_or_else(|err| panic!("failed to start class '{class}': {err}"))
    }

    pub fn new_started_seeded_driver(class: &str, seed: u64) -> TestSession {
        TestSession::start_class_with_seed(class, seed)
            .unwrap_or_else(|err| panic!("failed to start class '{class}' seed={seed}: {err}"))
    }
}

pub mod cli {
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::Instant;

    use serde::Deserialize;

    use crate::paths;

    #[derive(Debug, Clone, Deserialize)]
    pub struct CliSmokeReport {
        pub ok: bool,
        pub ticks: u32,
        pub startup_ms: f64,
        pub rss_mb: f64,
        pub active_chunks: usize,
    }

    #[derive(Debug, Clone)]
    pub struct CliOutput {
        pub exit_code: i32,
        pub stdout: String,
        pub stderr: String,
        pub wall_ms: u128,
    }

    pub fn resolve_exiled_forge_binary() -> Result<PathBuf, String> {
        if let Ok(explicit) = std::env::var("EXILED_FORGE_BIN") {
            let p = PathBuf::from(explicit);
            if p.is_file() {
                return Ok(p);
            }
            return Err(format!(
                "EXILED_FORGE_BIN points to missing file: {}",
                p.display()
            ));
        }

        let root = paths::repo_root();
        let target_dir = std::env::var("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| root.join("target"));
        for profile in ["release", "debug"] {
            let cand = target_dir.join(profile).join("exiled-forge");
            if cand.is_file() {
                return Ok(cand);
            }
        }

        let cargo_toml = root.join("Cargo.toml");
        if !cargo_toml.is_file() {
            return Err(format!(
                "root Cargo.toml missing at {}; cannot build exiled-forge",
                cargo_toml.display()
            ));
        }

        let output = Command::new("cargo")
            .args([
                "build",
                "--manifest-path",
                cargo_toml.to_string_lossy().as_ref(),
                "--bin",
                "exiled-forge",
                "--message-format=json",
            ])
            .current_dir(&root)
            .output()
            .map_err(|err| format!("failed to run cargo build: {err}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "cargo build --bin exiled-forge failed (code {:?}): {stderr}",
                output.status.code()
            ));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let trimmed = line.trim();
            if !trimmed.starts_with('{') {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed)
                && val.get("reason").and_then(|v| v.as_str()) == Some("compiler-artifact")
                && val
                    .get("target")
                    .and_then(|t| t.get("name"))
                    .and_then(|n| n.as_str())
                    == Some("exiled-forge")
                && let Some(exe) = val.get("executable").and_then(|e| e.as_str())
            {
                let p = PathBuf::from(exe);
                if p.is_file() {
                    return Ok(p);
                }
            }
        }

        let fallback = target_dir.join("debug").join("exiled-forge");
        if fallback.is_file() {
            return Ok(fallback);
        }
        Err("cargo build succeeded but exiled-forge binary path was not emitted".to_string())
    }

    pub fn run_validate_assets() -> Result<CliOutput, String> {
        let bin = resolve_exiled_forge_binary()?;
        let t0 = Instant::now();
        let output = Command::new(&bin)
            .arg("--validate-assets")
            .current_dir(paths::repo_root())
            .output()
            .map_err(|err| format!("failed to execute {}: {err}", bin.display()))?;
        Ok(CliOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            wall_ms: t0.elapsed().as_millis(),
        })
    }

    pub fn run_headless_smoke(ticks: u32) -> Result<(CliOutput, CliSmokeReport), String> {
        let bin = resolve_exiled_forge_binary()?;
        let t0 = Instant::now();
        let output = Command::new(&bin)
            .args(["--headless-smoke", "--ticks", &ticks.to_string()])
            .current_dir(paths::repo_root())
            .output()
            .map_err(|err| format!("failed to execute {}: {err}", bin.display()))?;
        let cli_out = CliOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            wall_ms: t0.elapsed().as_millis(),
        };
        let json_line = cli_out
            .stdout
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| line.starts_with('{') && line.ends_with('}'))
            .ok_or_else(|| {
                format!(
                    "--headless-smoke emitted no JSON summary (exit={}, stderr={})",
                    cli_out.exit_code, cli_out.stderr
                )
            })?;
        let report: CliSmokeReport = serde_json::from_str(json_line)
            .map_err(|err| format!("malformed --headless-smoke JSON '{json_line}': {err}"))?;
        Ok((cli_out, report))
    }
}

pub mod validators {
    use std::process::Command;

    use serde::Deserialize;

    use crate::paths;

    #[derive(Debug, Clone, Deserialize)]
    pub struct ValidatorCheck {
        pub name: String,
        pub ok: bool,
        pub detail: String,
        #[serde(default)]
        pub evidence: serde_json::Value,
    }

    #[derive(Debug, Clone, Deserialize)]
    pub struct ValidatorReport {
        pub ok: bool,
        pub validator: String,
        #[serde(default)]
        pub root: String,
        #[serde(default)]
        pub check: String,
        #[serde(default)]
        pub checks: Vec<ValidatorCheck>,
        #[serde(default)]
        pub metrics: serde_json::Map<String, serde_json::Value>,
        #[serde(default)]
        pub errors: Vec<String>,
    }

    #[derive(Debug, Clone)]
    pub struct ValidatorExecution {
        pub exit_code: i32,
        pub stdout: String,
        pub stderr: String,
        pub report: ValidatorReport,
    }

    pub fn run_validator(script_name: &str, args: &[&str]) -> Result<ValidatorExecution, String> {
        let script_path = paths::validators_dir().join(script_name);
        if !script_path.is_file() {
            return Err(format!(
                "validator script not found: {}",
                script_path.display()
            ));
        }
        let output = Command::new("python3")
            .arg(&script_path)
            .args(args)
            .output()
            .map_err(|err| format!("failed to launch validator '{script_name}': {err}"))?;
        let exit_code = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let report: ValidatorReport = serde_json::from_str(&stdout).map_err(|err| {
            format!(
                "validator '{script_name}' emitted invalid JSON (exit={exit_code}, err={err}): stdout={stdout} stderr={stderr}"
            )
        })?;
        if (exit_code == 0 && !report.ok) || (exit_code != 0 && report.ok) {
            return Err(format!(
                "validator '{script_name}' protocol mismatch: exit_code={exit_code} but ok={}",
                report.ok
            ));
        }
        Ok(ValidatorExecution {
            exit_code,
            stdout,
            stderr,
            report,
        })
    }

    pub fn run_repo_validator(
        script_name: &str,
        extra_args: &[&str],
    ) -> Result<ValidatorExecution, String> {
        let root = paths::repo_root();
        let root_str = root.to_string_lossy().into_owned();
        let mut args: Vec<&str> = Vec::with_capacity(extra_args.len() + 3);
        args.push("--root");
        args.push(&root_str);
        args.push("--json");
        args.extend_from_slice(extra_args);
        run_validator(script_name, &args)
    }

    pub fn assert_repo_validator_ok(script_name: &str, extra_args: &[&str]) -> ValidatorReport {
        let exec = run_repo_validator(script_name, extra_args)
            .unwrap_or_else(|err| panic!("validator '{script_name}' execution error: {err}"));
        assert!(
            exec.exit_code == 0 && exec.report.ok,
            "validator '{script_name}' failed (exit={}): errors={:?}, checks={:?}, stderr={}",
            exec.exit_code,
            exec.report.errors,
            exec.report.checks,
            exec.stderr
        );
        exec.report
    }

    pub fn check_passed(report: &ValidatorReport, check_name: &str) -> bool {
        report.checks.iter().any(|c| c.name == check_name && c.ok)
    }
}

pub mod artifacts {
    use std::fs;
    use std::path::Path;

    use serde::de::DeserializeOwned;

    use crate::paths;

    pub fn read_text_file(path: &Path) -> Result<String, String> {
        fs::read_to_string(path).map_err(|err| format!("failed reading {}: {err}", path.display()))
    }

    pub fn parse_ron_str<T: DeserializeOwned>(raw: &str) -> Result<T, String> {
        ron::from_str(raw).map_err(|err| format!("RON parse error: {err}"))
    }

    pub fn parse_ron_file<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
        let raw = read_text_file(path)?;
        parse_ron_str(&raw).map_err(|err| format!("{}: {err}", path.display()))
    }

    pub fn read_ron_value(path: &Path) -> Result<ron::Value, String> {
        parse_ron_file(path)
    }

    pub fn read_ldtk_json(path: &Path) -> Result<serde_json::Value, String> {
        let raw = read_text_file(path)?;
        serde_json::from_str(&raw).map_err(|err| format!("{} JSON error: {err}", path.display()))
    }

    pub fn require_file_nonempty(path: &Path) -> Result<u64, String> {
        let meta =
            fs::metadata(path).map_err(|err| format!("missing file {}: {err}", path.display()))?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(format!(
                "expected non-empty file at {}, got size={}",
                path.display(),
                meta.len()
            ));
        }
        Ok(meta.len())
    }

    fn ron_map_str_field<'a>(map: &'a ron::Map, key: &str) -> Option<&'a str> {
        let k = ron::Value::String(key.to_string());
        match map.get(&k) {
            Some(ron::Value::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn ron_map_u32_field(map: &ron::Map, key: &str) -> Option<u32> {
        let k = ron::Value::String(key.to_string());
        match map.get(&k) {
            Some(ron::Value::Number(num)) => match num {
                ron::Number::U8(v) => Some(u32::from(*v)),
                ron::Number::U16(v) => Some(u32::from(*v)),
                ron::Number::U32(v) => Some(*v),
                ron::Number::U64(v) => u32::try_from(*v).ok(),
                ron::Number::I8(v) => u32::try_from(*v).ok(),
                ron::Number::I16(v) => u32::try_from(*v).ok(),
                ron::Number::I32(v) => u32::try_from(*v).ok(),
                ron::Number::I64(v) => u32::try_from(*v).ok(),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn read_item_base_buy(item_id: &str) -> Result<u32, String> {
        let val = read_ron_value(&paths::data_dir().join("items.ron"))?;
        let ron::Value::Seq(entries) = val else {
            return Err("items.ron root is not a RON sequence".to_string());
        };
        for entry in entries {
            if let ron::Value::Map(map) = entry
                && ron_map_str_field(&map, "id") == Some(item_id)
                && let Some(price) = ron_map_u32_field(&map, "buy_price")
            {
                return Ok(price);
            }
        }
        Err(format!("item '{item_id}' buy_price not found in items.ron"))
    }

    pub fn first_unlockable_skill_id(class_id: &str) -> Result<String, String> {
        let val = read_ron_value(&paths::data_dir().join("skills.ron"))?;
        let ron::Value::Seq(entries) = val else {
            return Err("skills.ron root is not a RON sequence".to_string());
        };
        for entry in &entries {
            if let ron::Value::Map(map) = entry {
                let owner = ron_map_str_field(&map, "class_id")
                    .or_else(|| ron_map_str_field(&map, "class"));
                let matches_class = owner
                    .map(|c| c.eq_ignore_ascii_case(class_id))
                    .unwrap_or(false);
                if matches_class && let Some(id) = ron_map_str_field(&map, "id") {
                    return Ok(id.to_string());
                }
            }
        }
        for entry in &entries {
            if let ron::Value::Map(map) = entry
                && let Some(id) = ron_map_str_field(&map, "id")
            {
                return Ok(id.to_string());
            }
        }
        Err(format!(
            "no unlockable skill found for class '{class_id}' in skills.ron"
        ))
    }

    pub fn first_craftable_recipe_id() -> Result<(String, String), String> {
        let val = read_ron_value(&paths::data_dir().join("recipes.ron"))?;
        let seq = match val {
            ron::Value::Seq(items) => items,
            ron::Value::Map(map) => {
                let key = ron::Value::String("recipes".to_string());
                match map.get(&key) {
                    Some(ron::Value::Seq(items)) => items.clone(),
                    _ => return Err("recipes.ron has no 'recipes' sequence".to_string()),
                }
            }
            _ => return Err("recipes.ron root is neither sequence nor struct".to_string()),
        };
        for entry in seq {
            if let ron::Value::Map(map) = entry
                && let Some(id) = ron_map_str_field(&map, "id")
                && let Some(output) = ron_map_str_field(&map, "output_item")
                    .or_else(|| ron_map_str_field(&map, "output"))
                    .or_else(|| ron_map_str_field(&map, "result_item"))
            {
                return Ok((id.to_string(), output.to_string()));
            }
        }
        Err("no craftable forging recipe found in recipes.ron".to_string())
    }

    pub fn find_ldtk_entity_identifiers(ldtk_path: &Path) -> Result<Vec<String>, String> {
        let json = read_ldtk_json(ldtk_path)?;
        let levels = json
            .get("levels")
            .and_then(|v| v.as_array())
            .ok_or_else(|| format!("{}: missing levels array", ldtk_path.display()))?;
        let mut ids = Vec::new();
        for level in levels {
            if let Some(layers) = level.get("layerInstances").and_then(|v| v.as_array()) {
                for layer in layers {
                    if let Some(entities) = layer.get("entityInstances").and_then(|v| v.as_array())
                    {
                        for entity in entities {
                            if let Some(ident) = entity.get("__identifier").and_then(|v| v.as_str())
                            {
                                ids.push(ident.to_string());
                            }
                        }
                    }
                }
            }
        }
        Ok(ids)
    }
}

pub mod save_probe {
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde::{Deserialize, Serialize};

    pub const SAVE_MAGIC: [u8; 4] = *b"EXFG";
    pub const SAVE_VERSION: u32 = 1;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct SaveHeader {
        pub magic: [u8; 4],
        pub version: u32,
    }

    pub fn read_save_header(path: &Path) -> Result<SaveHeader, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed reading {}: {err}", path.display()))?;
        let (header, _consumed): (SaveHeader, usize) =
            bincode::serde::decode_from_slice(&bytes, bincode::config::standard()).map_err(
                |err| format!("failed decoding SaveHeader from {}: {err}", path.display()),
            )?;
        Ok(header)
    }

    pub fn write_corrupt_save(
        path: &Path,
        magic: [u8; 4],
        version: u32,
        trailing_bytes: &[u8],
    ) -> Result<(), String> {
        let mut encoded = bincode::serde::encode_to_vec(
            SaveHeader { magic, version },
            bincode::config::standard(),
        )
        .map_err(|err| format!("failed encoding corrupt SaveHeader: {err}"))?;
        encoded.extend_from_slice(trailing_bytes);
        fs::write(path, encoded).map_err(|err| format!("failed writing {}: {err}", path.display()))
    }

    pub fn find_slot_file(save_dir: &Path, slot: &str) -> Result<PathBuf, String> {
        let entries = fs::read_dir(save_dir)
            .map_err(|err| format!("failed reading save dir {}: {err}", save_dir.display()))?;
        let needle = slot.to_ascii_lowercase();
        let mut matches = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|err| format!("dir entry error: {err}"))?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".tmp") {
                continue;
            }
            if name.contains(&needle) {
                matches.push(path);
            }
        }
        matches.sort();
        matches.into_iter().next().ok_or_else(|| {
            format!(
                "no persisted save file matching slot '{slot}' found in {}",
                save_dir.display()
            )
        })
    }

    pub fn list_tmp_files(save_dir: &Path) -> Result<Vec<PathBuf>, String> {
        let entries = fs::read_dir(save_dir)
            .map_err(|err| format!("failed reading save dir {}: {err}", save_dir.display()))?;
        let mut tmps = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|err| format!("dir entry error: {err}"))?;
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("tmp"))
                .unwrap_or(false)
            {
                tmps.push(path);
            }
        }
        tmps.sort();
        Ok(tmps)
    }
}

pub mod assertions {
    pub fn assert_approx_eq(actual: f32, expected: f32, eps: f32, label: &str) {
        assert!(
            (actual - expected).abs() <= eps,
            "{label}: expected {expected} +/- {eps}, got {actual}"
        );
    }

    pub fn assert_in_range_f32(actual: f32, min: f32, max: f32, label: &str) {
        assert!(
            (min..=max).contains(&actual),
            "{label}: expected value in [{min}, {max}], got {actual}"
        );
    }

    pub fn assert_in_range_u32(actual: u32, min: u32, max: u32, label: &str) {
        assert!(
            (min..=max).contains(&actual),
            "{label}: expected value in [{min}, {max}], got {actual}"
        );
    }
}
