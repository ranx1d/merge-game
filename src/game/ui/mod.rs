//! UI chrome: HUD, order dock, dialogs and feedback effects. The board is
//! the UI (spec §1.1 pillar 2) - the overlay never interrupts play except
//! for the refill/wake choice points.

pub mod dialogs;
pub mod effects;
pub mod hud;
pub mod orders_dock;

use bevy::prelude::*;

use dialogs::{ActiveDialog, dialog_button_activated, handle_open_dialog};
use hud::{mode_button_activated, rv_button_activated, spawn_hud, sync_hud};
use orders_dock::{order_card_activated, sync_dock};

/// Entity handles for the widgets the sync systems keep updated.
#[derive(Resource, Default)]
pub struct UiNodes {
    pub energy_fill: Option<Entity>,
    pub energy_text: Option<Entity>,
    pub coins_text: Option<Entity>,
    pub gems_text: Option<Entity>,
    pub season_text: Option<Entity>,
    pub mode_label: Option<Entity>,
    pub rv_label: Option<Entity>,
    pub dock_row: Option<Entity>,
    pub toast_root: Option<Entity>,
    pub dialog_root: Option<Entity>,
    pub combo_text: Option<Entity>,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiNodes>()
            .init_resource::<ActiveDialog>()
            .add_plugins(effects::EffectsPlugin)
            .add_systems(Startup, spawn_hud)
            .add_systems(Update, (sync_hud, sync_dock, handle_open_dialog))
            .add_observer(order_card_activated)
            .add_observer(mode_button_activated)
            .add_observer(rv_button_activated)
            .add_observer(dialog_button_activated);
    }
}
