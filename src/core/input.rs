use bevy::prelude::*;
use leafwing_input_manager::prelude::*;
use thiserror::Error;

use crate::core::touch::{JOYSTICK_DEADZONE, TouchButton, TouchControlState};

#[derive(Actionlike, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum PlayerAction {
    #[actionlike(DualAxis)]
    Move,
    Attack,
    Dodge,
    Block,
    Sprint,
    Interact,
    Pause,
    HotbarSkill1,
    HotbarSkill2,
    HotbarSkill3,
    HotbarSkill4,
    QuickSlot1,
    QuickSlot2,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InputRebindError {
    #[error("move action must be rebound with rebind_move_dpad")]
    NonButtonAction,
}

pub fn default_player_input_map() -> InputMap<PlayerAction> {
    InputMap::default()
        .with_dual_axis(PlayerAction::Move, VirtualDPad::wasd())
        .with_dual_axis(PlayerAction::Move, VirtualDPad::arrow_keys())
        .with_dual_axis(PlayerAction::Move, VirtualDPad::dpad())
        .with_dual_axis(PlayerAction::Move, GamepadStick::LEFT)
        .with(PlayerAction::Attack, MouseButton::Left)
        .with(PlayerAction::Attack, KeyCode::KeyJ)
        .with(PlayerAction::Attack, GamepadButton::West)
        .with(PlayerAction::Dodge, KeyCode::Space)
        .with(PlayerAction::Dodge, KeyCode::KeyK)
        .with(PlayerAction::Dodge, GamepadButton::South)
        .with(PlayerAction::Block, MouseButton::Right)
        .with(PlayerAction::Block, KeyCode::KeyL)
        .with(PlayerAction::Block, GamepadButton::LeftTrigger)
        .with(PlayerAction::Sprint, KeyCode::ShiftLeft)
        .with(PlayerAction::Sprint, GamepadButton::LeftThumb)
        .with(PlayerAction::Interact, KeyCode::KeyE)
        .with(PlayerAction::Interact, GamepadButton::North)
        .with(PlayerAction::Pause, KeyCode::Escape)
        .with(PlayerAction::Pause, GamepadButton::Start)
        .with(PlayerAction::HotbarSkill1, KeyCode::Digit1)
        .with(PlayerAction::HotbarSkill2, KeyCode::Digit2)
        .with(PlayerAction::HotbarSkill3, KeyCode::Digit3)
        .with(PlayerAction::HotbarSkill4, KeyCode::Digit4)
        .with(PlayerAction::QuickSlot1, KeyCode::KeyQ)
        .with(PlayerAction::QuickSlot2, KeyCode::KeyR)
}

pub fn rebind_button_action(
    map: &mut InputMap<PlayerAction>,
    action: PlayerAction,
    key: KeyCode,
) -> Result<(), InputRebindError> {
    if matches!(action, PlayerAction::Move) {
        return Err(InputRebindError::NonButtonAction);
    }
    map.clear_action(&action);
    map.insert(action, key);
    Ok(())
}

pub fn rebind_move_dpad(
    map: &mut InputMap<PlayerAction>,
    up: KeyCode,
    down: KeyCode,
    left: KeyCode,
    right: KeyCode,
) {
    map.clear_action(&PlayerAction::Move);
    map.insert_dual_axis(PlayerAction::Move, VirtualDPad::new(up, down, left, right));
    map.insert_dual_axis(PlayerAction::Move, VirtualDPad::dpad());
    map.insert_dual_axis(PlayerAction::Move, GamepadStick::LEFT);
}

/// Applies radial deadzone and clamps diagonal input to the unit circle.
pub fn normalize_move_axis(raw: Vec2) -> Vec2 {
    if !raw.x.is_finite() || !raw.y.is_finite() {
        return Vec2::ZERO;
    }
    let mag = raw.length();
    if mag < JOYSTICK_DEADZONE {
        return Vec2::ZERO;
    }
    if mag >= 1.0 {
        return raw / mag;
    }
    let scaled = (mag - JOYSTICK_DEADZONE) / (1.0 - JOYSTICK_DEADZONE);
    (raw / mag) * scaled
}

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub struct UnifiedPlayerInput {
    pub move_axis: Vec2,
    pub attack_just_pressed: bool,
    pub dodge_just_pressed: bool,
    pub block_held: bool,
    pub block_just_pressed: bool,
    pub sprint_held: bool,
    pub interact_just_pressed: bool,
    pub pause_just_pressed: bool,
}

pub fn sync_unified_input(
    action_query: Option<Single<&ActionState<PlayerAction>>>,
    mut touch: ResMut<TouchControlState>,
    mut unified: ResMut<UnifiedPlayerInput>,
) {
    let action_move = action_query
        .as_ref()
        .map(|state| normalize_move_axis(state.axis_pair(&PlayerAction::Move)))
        .unwrap_or(Vec2::ZERO);

    let move_axis = if touch.joystick_vector.length_squared() > 0.0 {
        touch.joystick_vector
    } else {
        action_move
    };

    let pressed = |action: PlayerAction| -> bool {
        action_query
            .as_ref()
            .is_some_and(|state| state.pressed(&action))
    };
    let just_pressed = |action: PlayerAction| -> bool {
        action_query
            .as_ref()
            .is_some_and(|state| state.just_pressed(&action))
    };

    let touch_attack = touch.take_just_pressed(TouchButton::Attack);
    let touch_dodge = touch.take_just_pressed(TouchButton::Dodge);
    let touch_block_just = touch.take_just_pressed(TouchButton::Block);
    let touch_pause = touch.take_just_pressed(TouchButton::Pause);
    let _ = touch.take_just_pressed(TouchButton::Sprint);

    *unified = UnifiedPlayerInput {
        move_axis,
        attack_just_pressed: just_pressed(PlayerAction::Attack) || touch_attack,
        dodge_just_pressed: just_pressed(PlayerAction::Dodge) || touch_dodge,
        block_held: pressed(PlayerAction::Block) || touch.is_button_held(TouchButton::Block),
        block_just_pressed: just_pressed(PlayerAction::Block) || touch_block_just,
        sprint_held: pressed(PlayerAction::Sprint) || touch.is_button_held(TouchButton::Sprint),
        interact_just_pressed: just_pressed(PlayerAction::Interact),
        pause_just_pressed: just_pressed(PlayerAction::Pause) || touch_pause,
    };
}
