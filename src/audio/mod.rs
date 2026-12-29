use bevy::prelude::*;

use crate::core::lifecycle::LifecycleState;
use crate::world::clock::WorldClock;
use crate::world::dungeons::ActiveDungeon;
use crate::world::weather::{WeatherKind, WeatherState};

#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct AudioState {
    pub current_bgm: Option<String>,
    pub active_ambience: Option<String>,
    pub recent_sfx_count: usize,
    pub paused: bool,
    pub pending_sfx: Vec<String>,
}

impl AudioState {
    pub fn emit_sfx(&mut self, sfx_id: &str) {
        self.recent_sfx_count = self.recent_sfx_count.saturating_add(1);
        if self.pending_sfx.len() < 16 {
            self.pending_sfx.push(sfx_id.to_owned());
        }
    }
}

pub fn sync_audio_state(
    clock: Res<WorldClock>,
    weather: Res<WeatherState>,
    dungeon: Option<Res<ActiveDungeon>>,
    lifecycle: Res<LifecycleState>,
    mut audio: ResMut<AudioState>,
) {
    let desired_bgm = if dungeon.is_some() {
        Some("bgm_dungeon".to_owned())
    } else if clock.is_night() {
        Some("bgm_night".to_owned())
    } else {
        Some("bgm_day".to_owned())
    };
    let desired_ambience = if dungeon.is_some() {
        None
    } else {
        match weather.current {
            WeatherKind::Rain => Some("ambience_rain".to_owned()),
            WeatherKind::Fog => Some("ambience_fog".to_owned()),
            WeatherKind::Clear | WeatherKind::Cloudy => None,
        }
    };

    if audio.current_bgm != desired_bgm {
        audio.current_bgm = desired_bgm;
    }
    if audio.active_ambience != desired_ambience {
        audio.active_ambience = desired_ambience;
    }
    audio.paused = lifecycle.suspended;
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioState>()
            // Run in Update without Playing gating so Android suspend immediately pauses audio.
            .add_systems(Update, sync_audio_state);
    }
}
