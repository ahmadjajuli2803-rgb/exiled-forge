use bevy::prelude::*;

pub const SECONDS_PER_GAME_DAY: f32 = 1080.0;
pub const SECONDS_PER_GAME_HOUR: f32 = SECONDS_PER_GAME_DAY / 24.0;

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct WorldClock {
    pub day: u32,
    pub hour_f32: f32,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self {
            day: 1,
            hour_f32: 10.0,
        }
    }
}

impl WorldClock {
    pub fn hour(&self) -> u8 {
        (self.hour_f32.floor() as i32).rem_euclid(24) as u8
    }

    pub fn minute(&self) -> u8 {
        let frac = self.hour_f32 - self.hour_f32.floor();
        ((frac * 60.0).floor() as u8).min(59)
    }

    pub fn phase(&self) -> &'static str {
        let h = self.hour();
        if (5..8).contains(&h) {
            "Dawn"
        } else if (8..18).contains(&h) {
            "Day"
        } else if (18..21).contains(&h) {
            "Dusk"
        } else {
            "Night"
        }
    }

    pub fn is_night(&self) -> bool {
        self.phase() == "Night"
    }

    pub fn ambient_light_intensity(&self, in_dungeon: bool) -> f32 {
        if in_dungeon {
            return 0.22;
        }
        let h = self.hour_f32.rem_euclid(24.0);
        if (5.0..8.0).contains(&h) {
            let t = (h - 5.0) / 3.0;
            0.25 + (0.95 - 0.25) * t
        } else if (8.0..18.0).contains(&h) {
            0.95
        } else if (18.0..21.0).contains(&h) {
            let t = (h - 18.0) / 3.0;
            0.95 - (0.95 - 0.25) * t
        } else {
            0.25
        }
    }

    pub fn advance_seconds(&mut self, real_secs: f32) -> f32 {
        let hours = real_secs.max(0.0) / SECONDS_PER_GAME_HOUR;
        self.advance_hours(hours);
        hours
    }

    pub fn advance_hours(&mut self, hours: f32) {
        if !hours.is_finite() || hours <= 0.0 {
            return;
        }
        let total = self.hour_f32 + hours;
        let days_passed = (total / 24.0).floor() as u32;
        self.day = self.day.saturating_add(days_passed);
        self.hour_f32 = total.rem_euclid(24.0);
    }
}
