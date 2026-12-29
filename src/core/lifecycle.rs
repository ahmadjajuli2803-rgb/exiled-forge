use bevy::prelude::*;
use bevy::window::AppLifecycle;

use crate::core::AppState;
use crate::core::touch::TouchControlState;

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifecycleState {
    pub suspended: bool,
    pub paused_by_suspend: bool,
}

pub fn app_is_active(lifecycle: Res<LifecycleState>) -> bool {
    !lifecycle.suspended
}

pub fn handle_app_lifecycle(
    mut reader: MessageReader<AppLifecycle>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut lifecycle: ResMut<LifecycleState>,
    mut touch: ResMut<TouchControlState>,
) {
    for event in reader.read() {
        match event {
            AppLifecycle::WillSuspend | AppLifecycle::Suspended => {
                lifecycle.suspended = true;
                // Android may pause the surface without delivering TouchPhase::Ended.
                touch.clear_all();
                if *state.get() == AppState::Playing {
                    next_state.set_if_different(AppState::Paused);
                    lifecycle.paused_by_suspend = true;
                }
            }
            AppLifecycle::WillResume | AppLifecycle::Running => {
                lifecycle.suspended = false;
            }
            AppLifecycle::Idle => {}
        }
    }
}
