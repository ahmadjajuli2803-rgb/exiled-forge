use bevy::prelude::*;

use crate::data::npcs::{NpcActivity, NpcDef};

#[derive(Component, Debug, Clone)]
pub struct NpcRuntime {
    pub npc_id: String,
    pub region: String,
    pub pos: Vec2,
    pub activity: NpcActivity,
    pub shop_open: bool,
    pub alive: bool,
    pub visible: bool,
    pub hostile_to_player: bool,
}

pub fn evaluate_schedule(def: &NpcDef, hour: u8, is_night_phase: bool) -> (NpcActivity, Vec2, bool, bool) {
    if def.night_only {
        let visible = is_night_phase;
        return (NpcActivity::WorkOrPatrol, Vec2::new(def.work_pos.0, def.work_pos.1), false, visible);
    }

    let activity = if (6..8).contains(&hour) {
        NpcActivity::WakeAndCommute
    } else if (8..18).contains(&hour) {
        NpcActivity::WorkOrPatrol
    } else if (18..22).contains(&hour) {
        NpcActivity::Tavern
    } else {
        NpcActivity::SleepAtHome
    };

    let home = Vec2::new(def.home_pos.0, def.home_pos.1);
    let work = Vec2::new(def.work_pos.0, def.work_pos.1);
    let tavern = Vec2::new(def.tavern_pos.0, def.tavern_pos.1);

    let (pos, shop_open) = match activity {
        NpcActivity::WakeAndCommute => (home.lerp(work, 0.5), false),
        NpcActivity::WorkOrPatrol => (work, def.is_merchant),
        NpcActivity::Tavern => (tavern, false),
        NpcActivity::SleepAtHome => (home, false),
    };

    (activity, pos, shop_open, true)
}
