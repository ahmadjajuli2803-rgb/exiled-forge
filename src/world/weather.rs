use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Rain,
    Fog,
}

impl WeatherKind {
    pub const ALL: [Self; 4] = [Self::Clear, Self::Cloudy, Self::Rain, Self::Fog];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Cloudy => "Cloudy",
            Self::Rain => "Rain",
            Self::Fog => "Fog",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "cloudy" => Self::Cloudy,
            "rain" => Self::Rain,
            "fog" => Self::Fog,
            _ => Self::Clear,
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Clear => 0,
            Self::Cloudy => 1,
            Self::Rain => 2,
            Self::Fog => 3,
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct WeatherState {
    pub current: WeatherKind,
    pub hours_until_shift: f32,
    rng: StdRng,
}

impl Default for WeatherState {
    fn default() -> Self {
        Self::seeded(42)
    }
}

impl WeatherState {
    pub fn seeded(seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed.wrapping_add(0x5745_4154));
        let idx = rng.random_range(0..4);
        let hours = rng.random_range(4.0..8.0);
        Self {
            current: WeatherKind::ALL[idx],
            hours_until_shift: hours,
            rng,
        }
    }

    pub fn advance_hours(&mut self, delta_hours: f32) {
        if !delta_hours.is_finite() || delta_hours <= 0.0 {
            return;
        }
        self.hours_until_shift -= delta_hours;
        while self.hours_until_shift <= 0.0 {
            // Advance 1 or 2 slots around the cycle so every weather state appears organically.
            let step = self.rng.random_range(1..=2);
            let next_idx = (self.current.index() + step) % WeatherKind::ALL.len();
            self.current = WeatherKind::ALL[next_idx];
            self.hours_until_shift += self.rng.random_range(4.0..8.0);
        }
    }
}
