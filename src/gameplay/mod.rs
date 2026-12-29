pub mod combat;
pub mod companion;
pub mod narrative;
pub mod rpg;

use bevy::prelude::*;

use crate::core::GameSet;
use crate::gameplay::combat::{CombatFeedback, combat_movement_system, combat_resolution_system};
use crate::gameplay::companion::CompanionRoster;
use crate::gameplay::narrative::{QuestTracker, ReputationState};
use crate::gameplay::rpg::{MerchantRegistry, PlayerRpg};

pub struct GameplayPlugin;

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerRpg>()
            .init_resource::<MerchantRegistry>()
            .init_resource::<ReputationState>()
            .init_resource::<QuestTracker>()
            .init_resource::<CompanionRoster>()
            .init_resource::<CombatFeedback>()
            .add_systems(
                FixedUpdate,
                combat_movement_system.in_set(GameSet::Movement),
            )
            .add_systems(
                FixedUpdate,
                combat_resolution_system.in_set(GameSet::Combat),
            );
    }
}
