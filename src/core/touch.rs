use std::collections::{HashMap, HashSet};

use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub const MIN_TOUCH_TARGET_DP: f32 = 48.0;
pub const TOUCH_BUTTON_MIN_DP: f32 = 48.0;
pub const JOYSTICK_MIN_DIAMETER_DP: f32 = 96.0;
pub const SAFE_AREA_MARGIN_DP: f32 = 12.0;
pub const MIN_TOUCH_GAP_DP: f32 = 8.0;
pub const JOYSTICK_DEADZONE: f32 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchButton {
    Attack,
    Dodge,
    Block,
    Sprint,
    Pause,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl TouchRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn center(self) -> Vec2 {
        Vec2::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }

    /// Returns the minimum orthogonal separation in dp (negative when overlapping).
    pub fn min_gap_to(self, other: Self) -> f32 {
        let dx = (other.x - self.right()).max(self.x - other.right());
        let dy = (other.y - self.bottom()).max(self.y - other.bottom());
        dx.max(dy)
    }
}

#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SafeAreaInsets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Default for SafeAreaInsets {
    fn default() -> Self {
        Self {
            left: 16.0,
            right: 16.0,
            top: 8.0,
            bottom: 12.0,
        }
    }
}

#[derive(Resource, Debug, Clone, PartialEq)]
pub struct TouchLayout {
    pub screen_dp: Vec2,
    pub joystick_center: Vec2,
    pub joystick_radius: f32,
    pub joystick_zone_max_x: f32,
    pub buttons: [(TouchButton, TouchRect); 5],
}

impl Default for TouchLayout {
    fn default() -> Self {
        layout_touch_controls(Vec2::new(854.0, 480.0), SafeAreaInsets::default())
    }
}

impl TouchLayout {
    pub fn button_rect(&self, button: TouchButton) -> TouchRect {
        for (kind, rect) in self.buttons {
            if kind == button {
                return rect;
            }
        }
        self.buttons[0].1
    }

    pub fn joystick_bounds(&self) -> TouchRect {
        let d = self.joystick_radius * 2.0;
        TouchRect::new(
            self.joystick_center.x - self.joystick_radius,
            self.joystick_center.y - self.joystick_radius,
            d,
            d,
        )
    }
}

/// Computes ergonomic landscape touch regions in logical dp (top-left origin, +Y down)
/// satisfying >= 48 dp target sizes, >= 8 dp pairwise gaps, and safe-area margins.
pub fn layout_touch_controls(screen_dp: Vec2, insets: SafeAreaInsets) -> TouchLayout {
    let width = screen_dp.x.max(320.0);
    let height = screen_dp.y.max(240.0);

    let usable_left = insets.left + SAFE_AREA_MARGIN_DP;
    let usable_right = (width - insets.right - SAFE_AREA_MARGIN_DP).max(usable_left + 160.0);
    let usable_top = insets.top + SAFE_AREA_MARGIN_DP;
    let usable_bottom = (height - insets.bottom - SAFE_AREA_MARGIN_DP).max(usable_top + 120.0);
    let usable_h = (usable_bottom - usable_top).max(120.0);

    let primary_size = (usable_h * 0.165).round().clamp(MIN_TOUCH_TARGET_DP, 64.0);
    let secondary_size = (usable_h * 0.145).round().clamp(MIN_TOUCH_TARGET_DP, 56.0);
    let pause_size = (usable_h * 0.135).round().clamp(MIN_TOUCH_TARGET_DP, 52.0);
    let gap = (usable_h * 0.03).round().clamp(MIN_TOUCH_GAP_DP, 14.0);
    let joy_radius = (usable_h * 0.175).round().clamp(MIN_TOUCH_TARGET_DP, 64.0);

    let joy_center = Vec2::new(usable_left + joy_radius, usable_bottom - joy_radius);

    let attack = TouchRect::new(
        usable_right - primary_size,
        usable_bottom - primary_size,
        primary_size,
        primary_size,
    );
    let dodge = TouchRect::new(
        usable_right - secondary_size,
        attack.y - gap - secondary_size,
        secondary_size,
        secondary_size,
    );

    let right_col_left = attack.x.min(dodge.x);
    let left_col_x = right_col_left - gap - secondary_size;

    let block = TouchRect::new(
        left_col_x,
        usable_bottom - secondary_size,
        secondary_size,
        secondary_size,
    );
    let sprint = TouchRect::new(
        left_col_x,
        block.y - gap - secondary_size,
        secondary_size,
        secondary_size,
    );
    let pause = TouchRect::new(usable_right - pause_size, usable_top, pause_size, pause_size);

    let joystick_zone_max_x = (width * 0.45).min(left_col_x - gap).max(usable_left + joy_radius);

    TouchLayout {
        screen_dp: Vec2::new(width, height),
        joystick_center: joy_center,
        joystick_radius: joy_radius,
        joystick_zone_max_x,
        buttons: [
            (TouchButton::Attack, attack),
            (TouchButton::Dodge, dodge),
            (TouchButton::Block, block),
            (TouchButton::Sprint, sprint),
            (TouchButton::Pause, pause),
        ],
    }
}

#[derive(Resource, Default, Debug, Clone)]
pub struct TouchControlState {
    pub joystick_finger: Option<u64>,
    pub joystick_origin: Vec2,
    pub joystick_current: Vec2,
    pub joystick_vector: Vec2,
    active_buttons: HashMap<u64, TouchButton>,
    just_pressed: HashSet<TouchButton>,
}

impl TouchControlState {
    pub fn handle_touch_event(
        &mut self,
        id: u64,
        phase: TouchPhase,
        pos_dp: Vec2,
        layout: &TouchLayout,
    ) {
        match phase {
            TouchPhase::Started => {
                for (button, rect) in layout.buttons {
                    if rect.contains(pos_dp) {
                        self.active_buttons.insert(id, button);
                        self.just_pressed.insert(button);
                        return;
                    }
                }
                if self.joystick_finger.is_none() && pos_dp.x <= layout.joystick_zone_max_x {
                    self.joystick_finger = Some(id);
                    self.joystick_origin = pos_dp;
                    self.joystick_current = pos_dp;
                    self.joystick_vector = Vec2::ZERO;
                }
            }
            TouchPhase::Moved => {
                if self.joystick_finger == Some(id) {
                    self.joystick_current = pos_dp;
                    // Invert Y so screen-down touch coordinates map to Bevy 2D +Y up.
                    let raw = Vec2::new(
                        pos_dp.x - self.joystick_origin.x,
                        -(pos_dp.y - self.joystick_origin.y),
                    );
                    let radius = layout.joystick_radius.max(1.0);
                    let normalized = raw / radius;
                    let mag = normalized.length();
                    self.joystick_vector = if !mag.is_finite() || mag < JOYSTICK_DEADZONE {
                        Vec2::ZERO
                    } else {
                        let clamped = ((mag - JOYSTICK_DEADZONE) / (1.0 - JOYSTICK_DEADZONE)).min(1.0);
                        normalized.normalize_or_zero() * clamped
                    };
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                if self.joystick_finger == Some(id) {
                    self.joystick_finger = None;
                    self.joystick_vector = Vec2::ZERO;
                }
                self.active_buttons.remove(&id);
            }
        }
    }

    pub fn is_button_held(&self, button: TouchButton) -> bool {
        self.active_buttons.values().any(|&active| active == button)
    }

    pub fn take_just_pressed(&mut self, button: TouchButton) -> bool {
        self.just_pressed.remove(&button)
    }

    pub fn clear_just_pressed(&mut self) {
        self.just_pressed.clear();
    }

    pub fn clear_all(&mut self) {
        self.joystick_finger = None;
        self.joystick_vector = Vec2::ZERO;
        self.active_buttons.clear();
        self.just_pressed.clear();
    }

    pub fn active_finger_count(&self) -> usize {
        self.active_buttons.len() + usize::from(self.joystick_finger.is_some())
    }
}

pub fn ingest_touch_inputs(
    mut reader: MessageReader<TouchInput>,
    layout: Res<TouchLayout>,
    mut touch_state: ResMut<TouchControlState>,
) {
    for event in reader.read() {
        touch_state.handle_touch_event(event.id, event.phase, event.position, &layout);
    }
}

pub fn sync_touch_layout_to_window(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    insets: Res<SafeAreaInsets>,
    mut layout: ResMut<TouchLayout>,
) {
    let Some(window) = window else {
        return;
    };
    let screen_dp = Vec2::new(window.width(), window.height());
    if screen_dp.x <= 0.0 || screen_dp.y <= 0.0 {
        return;
    }
    if layout.screen_dp != screen_dp || insets.is_changed() {
        *layout = layout_touch_controls(screen_dp, *insets);
    }
}
