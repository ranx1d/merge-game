//! Energy tank, passive regen, refill curve and rewarded-video debug stubs
//! (spec §9.2, §9.3, §9.6). RV grants are instant and capped per UTC day;
//! a real ad SDK slots in behind the same events.

use bevy::prelude::*;

use crate::game::economy::{Gems, Toast};
use crate::game::tuning;

#[derive(Resource)]
pub struct Energy {
    pub current: f32,
}

/// Refill purchases within the UTC day; price doubles per purchase (§9.3).
#[derive(Resource, Default)]
pub struct RefillState {
    pub day: u64,
    pub purchases: u32,
}

/// Rewarded-video placements used today (§9.6, debug stubs).
#[derive(Resource, Default)]
pub struct RvState {
    pub day: u64,
    pub energy_used: u32,
    pub cooldown_used: u32,
}

#[derive(Message)]
pub struct RefillRequested;

#[derive(Message)]
pub struct RvEnergyRequested;

/// Which modal dialog is being requested: the refill offer (spec §9.3, §13.3)
/// or the generator wake/skip offer (spec §5.1).
#[derive(Clone, Copy, Debug)]
pub enum DialogKind {
    Refill,
    Wake { generator: Entity },
}

#[derive(Message)]
pub struct OpenDialog(pub DialogKind);

pub fn utc_day() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0)
}

pub struct EnergyPlugin;

impl Plugin for EnergyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Energy {
            current: tuning::ENERGY_TANK,
        })
        .init_resource::<RefillState>()
        .init_resource::<RvState>()
        .add_message::<RefillRequested>()
        .add_message::<RvEnergyRequested>()
        .add_message::<OpenDialog>()
        .add_systems(Update, (energy_regen, refill_handler, rv_energy_handler));
    }
}

/// Passive regen 1 per 120 s, capped at the tank (§9.2). The UTC day
/// rollover resets the refill counter and RV caps (§14 R12).
fn energy_regen(
    time: Res<Time>,
    mut energy: ResMut<Energy>,
    mut refill: ResMut<RefillState>,
    mut rv: ResMut<RvState>,
) {
    let day = utc_day();
    if refill.day != day {
        refill.day = day;
        refill.purchases = 0;
    }
    if rv.day != day {
        rv.day = day;
        rv.energy_used = 0;
        rv.cooldown_used = 0;
    }
    if energy.current < tuning::ENERGY_TANK {
        energy.current = (energy.current + time.delta_secs() / tuning::ENERGY_REGEN_SECS)
            .min(tuning::ENERGY_TANK);
    }
}

fn refill_handler(
    mut events: MessageReader<RefillRequested>,
    mut gems: ResMut<Gems>,
    mut refill: ResMut<RefillState>,
    mut energy: ResMut<Energy>,
    mut toasts: MessageWriter<Toast>,
) {
    for _ in events.read() {
        let cost = tuning::refill_cost(refill.purchases);
        if gems.0 >= cost {
            gems.0 -= cost;
            refill.purchases += 1;
            energy.current = tuning::ENERGY_TANK;
            toasts.write(Toast::new(format!("Tank refilled (-{cost} gems)")));
        } else {
            toasts.write(Toast::new("Not enough gems"));
        }
    }
}

fn rv_energy_handler(
    mut events: MessageReader<RvEnergyRequested>,
    mut rv: ResMut<RvState>,
    mut energy: ResMut<Energy>,
    mut toasts: MessageWriter<Toast>,
) {
    for _ in events.read() {
        if rv.energy_used >= tuning::RV_ENERGY_DAILY_CAP {
            toasts.write(Toast::new("Daily cap reached"));
            continue;
        }
        rv.energy_used += 1;
        energy.current = (energy.current + tuning::RV_ENERGY_GRANT).min(tuning::ENERGY_TANK);
        toasts.write(Toast::new("RV stub: +25 energy"));
    }
}
