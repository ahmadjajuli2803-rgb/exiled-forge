use bevy::prelude::*;

use crate::core::viewport::LogicalPosition;
use crate::world::ldtk::{OverworldMap, chunk_cell_for_pos};

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCell(pub IVec2);

#[derive(Component, Debug, Clone, Copy)]
pub struct Resident {
    pub cell: IVec2,
}

#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Active;

#[derive(Resource, Default, Debug, Clone)]
pub struct ActiveChunks {
    pub coords: Vec<IVec2>,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct PlayerMarker;

pub fn chebyshev_dist(a: IVec2, b: IVec2) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

pub fn track_player_cell(
    player_q: Query<&LogicalPosition, With<PlayerMarker>>,
    mut cell: ResMut<PlayerCell>,
) {
    if let Ok(pos) = player_q.single() {
        let next = chunk_cell_for_pos(pos.0);
        if cell.0 != next {
            cell.0 = next;
        }
    }
}

pub fn activate_nearby_chunks(
    mut commands: Commands,
    cell: Res<PlayerCell>,
    overworld: Option<Res<OverworldMap>>,
    mut active_chunks: ResMut<ActiveChunks>,
    inactive_q: Query<(Entity, &Resident), Without<Active>>,
) {
    if let Some(map) = overworld {
        let mut coords: Vec<IVec2> = map
            .chunks
            .keys()
            .copied()
            .filter(|c| chebyshev_dist(*c, cell.0) <= 1)
            .collect();
        coords.sort_by_key(|c| (c.x, c.y));
        active_chunks.coords = coords;
    }

    for (entity, resident) in &inactive_q {
        if chebyshev_dist(resident.cell, cell.0) <= 1 {
            commands.entity(entity).insert(Active);
        }
    }
}

pub fn deactivate_far_chunks(
    mut commands: Commands,
    cell: Res<PlayerCell>,
    active_q: Query<(Entity, &Resident), With<Active>>,
) {
    for (entity, resident) in &active_q {
        if chebyshev_dist(resident.cell, cell.0) > 1 {
            commands.entity(entity).remove::<Active>();
        }
    }
}
