//! Currencies and the toast feedback channel.

use bevy::prelude::*;

use crate::game::tuning;

#[derive(Resource, Clone, Copy)]
pub struct Coins(pub u32);

#[derive(Resource, Clone, Copy)]
pub struct Gems(pub u32);

/// Season points accumulate on the season track (§12.1); the core-loop build
/// just displays the running total.
#[derive(Resource, Clone, Copy, Default)]
pub struct SeasonPoints(pub u32);

/// Floating text feedback (no blocking dialogs for non-error information).
#[derive(Message)]
pub struct Toast(pub String);

impl Toast {
    pub fn new(message: impl Into<String>) -> Self {
        Toast(message.into())
    }
}

pub struct EconomyPlugin;

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Coins(tuning::STARTING_COINS))
            .insert_resource(Gems(tuning::STARTING_GEMS))
            .init_resource::<SeasonPoints>()
            .add_message::<Toast>();
    }
}
