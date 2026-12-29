use std::collections::HashMap;

use bevy::prelude::*;

use crate::data::ContentRegistry;
use crate::data::dialogues::CheckAttr;
use crate::data::ids::{DialogueId, NpcId, QuestId};
use crate::data::quests::QuestObjectiveDef;
use crate::gameplay::rpg::PlayerRpg;

#[derive(Resource, Debug, Clone)]
pub struct ReputationState {
    scores: HashMap<String, i32>,
}

impl Default for ReputationState {
    fn default() -> Self {
        let mut scores = HashMap::new();
        scores.insert("Oakhaven".to_owned(), 0);
        scores.insert("AshwoodWilds".to_owned(), 0);
        scores.insert("SunkenCrypt".to_owned(), 0);
        scores.insert("EndlessRift".to_owned(), 0);
        Self { scores }
    }
}

impl ReputationState {
    pub fn get(&self, region: &str) -> i32 {
        self.scores.get(region).copied().unwrap_or(0)
    }

    pub fn set(&mut self, region: &str, value: i32) {
        self.scores
            .insert(region.to_owned(), value.clamp(-100, 100));
    }

    pub fn adjust(&mut self, region: &str, delta: i32) -> i32 {
        let next = self.get(region).saturating_add(delta).clamp(-100, 100);
        self.scores.insert(region.to_owned(), next);
        next
    }

    pub fn entries(&self) -> Vec<(String, i32)> {
        let mut v: Vec<(String, i32)> = self.scores.iter().map(|(k, &val)| (k.clone(), val)).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestRuntime {
    pub quest_id: String,
    pub status: String,
    pub kill_counts: HashMap<String, u32>,
    pub talked_npcs: Vec<String>,
}

#[derive(Resource, Default, Debug, Clone)]
pub struct QuestTracker {
    pub quests: HashMap<String, QuestRuntime>,
    pub pending_autosave: bool,
}

impl QuestTracker {
    pub fn init_from_content(registry: &ContentRegistry) -> Self {
        let mut quests = HashMap::new();
        for q in registry.quests() {
            quests.insert(
                q.id.as_str().to_owned(),
                QuestRuntime {
                    quest_id: q.id.as_str().to_owned(),
                    status: "NotStarted".to_owned(),
                    kill_counts: HashMap::new(),
                    talked_npcs: Vec::new(),
                },
            );
        }
        Self {
            quests,
            pending_autosave: false,
        }
    }

    pub fn accept(&mut self, quest_id: &str) {
        if let Some(q) = self.quests.get_mut(quest_id)
            && q.status == "NotStarted"
        {
            q.status = "Active".to_owned();
        }
    }

    pub fn fail(&mut self, quest_id: &str) {
        if let Some(q) = self.quests.get_mut(quest_id) {
            q.status = "Failed".to_owned();
        }
    }

    pub fn record_kill(&mut self, enemy_id: &str) {
        for q in self.quests.values_mut() {
            if q.status == "Active" {
                *q.kill_counts.entry(enemy_id.to_owned()).or_insert(0) += 1;
            }
        }
    }

    pub fn objectives_progress(&self, quest_id: &str, registry: &ContentRegistry) -> (usize, usize) {
        let Some(def) = registry.quest(&QuestId::from(quest_id)) else {
            return (0, 0);
        };
        let Some(rt) = self.quests.get(quest_id) else {
            return (0, def.objectives.len());
        };
        if rt.status == "Completed" {
            return (def.objectives.len(), def.objectives.len());
        }
        let mut done = 0usize;
        for obj in &def.objectives {
            match obj {
                QuestObjectiveDef::Kill { enemy_id, count } => {
                    let cur = rt.kill_counts.get(enemy_id.as_str()).copied().unwrap_or(0);
                    if cur >= *count {
                        done += 1;
                    }
                }
                QuestObjectiveDef::TalkTo { npc_id } => {
                    if rt.talked_npcs.iter().any(|n| n == npc_id.as_str()) {
                        done += 1;
                    }
                }
            }
        }
        (done, def.objectives.len())
    }

    pub fn kills_complete_for(&self, quest_id: &str, registry: &ContentRegistry) -> bool {
        let Some(def) = registry.quest(&QuestId::from(quest_id)) else {
            return false;
        };
        let Some(rt) = self.quests.get(quest_id) else {
            return false;
        };
        def.objectives.iter().all(|obj| match obj {
            QuestObjectiveDef::Kill { enemy_id, count } => {
                rt.kill_counts.get(enemy_id.as_str()).copied().unwrap_or(0) >= *count
            }
            QuestObjectiveDef::TalkTo { .. } => true,
        })
    }

    pub fn complete(
        &mut self,
        quest_id: &str,
        npc_id: &str,
        registry: &ContentRegistry,
        rpg: &mut PlayerRpg,
        rep: &mut ReputationState,
    ) -> bool {
        let Some(def) = registry.quest(&QuestId::from(quest_id)) else {
            return false;
        };
        let Some(rt) = self.quests.get_mut(quest_id) else {
            return false;
        };
        if rt.status != "Active" {
            return false;
        }
        if !rt.talked_npcs.iter().any(|n| n == npc_id) {
            rt.talked_npcs.push(npc_id.to_owned());
        }
        rt.status = "Completed".to_owned();
        rpg.award_xp(def.rewards.xp, registry);
        rpg.gold = rpg.gold.saturating_add(def.rewards.gold);
        for (region, delta) in &def.rewards.reputation {
            rep.adjust(region.as_str(), *delta);
        }
        self.pending_autosave = true;
        true
    }
}

#[derive(Debug, Clone)]
pub struct ActiveDialogueOption {
    pub index: usize,
    pub text: String,
    pub available: bool,
    pub requirement_hint: Option<String>,
    pub next_node: Option<String>,
    pub accept_quest: Option<String>,
    pub fail_quest: Option<String>,
    pub complete_quest: Option<String>,
    pub rep_delta: Vec<(String, i32)>,
    pub is_companion_bond: bool,
}

#[derive(Resource, Debug, Clone)]
pub struct DialogueSession {
    pub npc_id: String,
    pub node_id: String,
    pub speaker: String,
    pub text: String,
    pub options: Vec<ActiveDialogueOption>,
    pub finished: bool,
}

pub fn build_dialogue_node(
    npc_id: &str,
    node_id: &str,
    registry: &ContentRegistry,
    rpg: &PlayerRpg,
    rep: &ReputationState,
) -> Option<DialogueSession> {
    let node = registry.dialogue(&DialogueId::from(node_id))?;
    let mut options = Vec::with_capacity(node.options.len());
    for (idx, opt) in node.options.iter().enumerate() {
        let mut available = true;
        let mut hint = None;
        if let Some(check) = opt.attr_check {
            let val = match check.attr {
                CheckAttr::Strength => rpg.str_val,
                CheckAttr::Agility => rpg.agi_val,
                CheckAttr::Intelligence => rpg.int_val,
                CheckAttr::Charisma => rpg.cha_val,
            };
            hint = Some(format!("{} {}", check.attr.short_label(), check.min));
            if val < check.min {
                available = false;
            }
        }
        if let Some((region, min_score)) = &opt.min_rep {
            if hint.is_none() {
                hint = Some(format!("{} REP {}", region.as_str(), min_score));
            }
            if rep.get(region.as_str()) < *min_score {
                available = false;
            }
        }
        options.push(ActiveDialogueOption {
            index: idx,
            text: opt.text.clone(),
            available,
            requirement_hint: hint,
            next_node: opt.next_node.as_ref().map(|n| n.as_str().to_owned()),
            accept_quest: opt.accept_quest.as_ref().map(|q| q.as_str().to_owned()),
            fail_quest: opt.fail_quest.as_ref().map(|q| q.as_str().to_owned()),
            complete_quest: opt.complete_quest.as_ref().map(|q| q.as_str().to_owned()),
            rep_delta: opt
                .rep_delta
                .iter()
                .map(|(r, d)| (r.as_str().to_owned(), *d))
                .collect(),
            is_companion_bond: false,
        });
    }
    let finished = options.is_empty();
    Some(DialogueSession {
        npc_id: npc_id.to_owned(),
        node_id: node.id.as_str().to_owned(),
        speaker: node.speaker.clone(),
        text: node.text.clone(),
        options,
        finished,
    })
}

pub fn open_npc_dialogue(
    npc_id: &str,
    registry: &ContentRegistry,
    rpg: &PlayerRpg,
    rep: &ReputationState,
    quests: &QuestTracker,
) -> Result<DialogueSession, String> {
    if npc_id == "ser_kaelen" || npc_id == "lyra_ashvale" {
        let name = if npc_id == "ser_kaelen" {
            "Ser Kaelen"
        } else {
            "Lyra Ashvale"
        };
        return Ok(DialogueSession {
            npc_id: npc_id.to_owned(),
            node_id: format!("{npc_id}_bond"),
            speaker: name.to_owned(),
            text: "We hold the road together. Care to review our plan before the next fight?".to_owned(),
            options: vec![ActiveDialogueOption {
                index: 0,
                text: "Share rations and stand watch together.".to_owned(),
                available: true,
                requirement_hint: None,
                next_node: None,
                accept_quest: None,
                fail_quest: None,
                complete_quest: None,
                rep_delta: Vec::new(),
                is_companion_bond: true,
            }],
            finished: false,
        });
    }

    if npc_id == "miller_bram"
        && quests
            .quests
            .get("sq_millers_cellar")
            .is_some_and(|q| q.status == "Active")
        && quests.kills_complete_for("sq_millers_cellar", registry)
        && let Some(turn_in) = build_dialogue_node(npc_id, "miller_bram_turn_in", registry, rpg, rep)
    {
        return Ok(turn_in);
    }

    let first_node = registry
        .dialogues()
        .find(|d| d.npc_id == NpcId::from(npc_id))
        .ok_or_else(|| format!("no dialogue defined for NPC '{npc_id}'"))?;
    build_dialogue_node(npc_id, first_node.id.as_str(), registry, rpg, rep)
        .ok_or_else(|| format!("failed to build dialogue for '{npc_id}'"))
}
