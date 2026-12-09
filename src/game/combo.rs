//! Combo window (spec §8.3, §6.3): successive merges within 2.0 s climb a
//! counter. The full design drives an audible pitch ladder; with zero assets
//! this build shows a combo popup instead.

use bevy::prelude::*;

use crate::game::merge::MergeHappened;
use crate::game::tuning;

#[derive(Resource, Clone, Copy, Default)]
pub struct ComboState {
    pub count: u32,
    pub last_merge_at: f32,
}

#[derive(Message)]
pub struct ComboBump {
    pub count: u32,
}

pub struct ComboPlugin;

impl Plugin for ComboPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ComboState>()
            .add_message::<ComboBump>()
            .add_systems(Update, (on_merge, combo_reset));
    }
}

fn on_merge(
    mut merges: MessageReader<MergeHappened>,
    time: Res<Time>,
    mut state: ResMut<ComboState>,
    mut bumps: MessageWriter<ComboBump>,
) {
    for _ in merges.read() {
        let now = time.elapsed_secs();
        if now - state.last_merge_at <= tuning::COMBO_WINDOW_SECS && state.count > 0 {
            state.count += 1;
        } else {
            state.count = 1;
        }
        state.last_merge_at = now;
        if state.count >= 2 {
            bumps.write(ComboBump { count: state.count });
        }
    }
}

/// The window closes after 2.0 s without a merge; the ladder resets (§11.2).
fn combo_reset(time: Res<Time>, mut state: ResMut<ComboState>) {
    if state.count > 0 && time.elapsed_secs() - state.last_merge_at > tuning::COMBO_WINDOW_SECS {
        state.count = 0;
    }
}
