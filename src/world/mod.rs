pub mod clock;
pub mod dungeons;
pub mod ldtk;
pub mod schedules;
pub mod streaming;
pub mod weather;

use bevy::prelude::*;

use crate::core::GameSet;
use crate::world::clock::WorldClock;
use crate::world::dungeons::DungeonProgress;
use crate::world::streaming::{
    ActiveChunks, PlayerCell, activate_nearby_chunks, deactivate_far_chunks, track_player_cell,
};
use crate::world::weather::WeatherState;

#[derive(Resource, Default, Debug, Clone)]
pub struct WorldStats {
    pub faction_skirmish_count: u32,
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldClock>()
            .init_resource::<WeatherState>()
            .init_resource::<PlayerCell>()
            .init_resource::<ActiveChunks>()
            .init_resource::<DungeonProgress>()
            .init_resource::<WorldStats>()
            .add_systems(
                FixedUpdate,
                (
                    track_player_cell,
                    activate_nearby_chunks,
                    deactivate_far_chunks,
                )
                    .chain()
                    .in_set(GameSet::World),
            );
    }
}
