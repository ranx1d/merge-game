//! Single tuning table (spec §17 check 20: every §19 constant lives here).
//!
//! The formulas, not the printed tables, are the contract (spec §1). Values
//! asserted in the tests at the bottom of this file are the spec's own
//! calibration anchors (T6 pays 120, T8 pays 450, relief at T7 pays 750).

use bevy::prelude::*;

// --- Board (spec §3) -------------------------------------------------------

pub const GRID_COLS: usize = 7;
pub const GRID_ROWS: usize = 9;

/// 0-indexed rows that start unlocked; 1-based rows 4-6 (spec §3.3).
pub const UNLOCKED_ROWS: std::ops::RangeInclusive<u8> = 3..=5;

pub const CELL_SIZE: f32 = 100.0;

/// Fraction of the viewport reserved for the overlay chrome (spec §3.4).
pub const HUD_HEIGHT_FRACTION: f64 = 0.24;

// --- Energy (spec §9.2-9.3) ------------------------------------------------

pub const ENERGY_TANK: f32 = 100.0;
pub const ENERGY_REGEN_SECS: f32 = 120.0;
pub const REFILL_BASE_GEMS: u32 = 5;

pub const RV_ENERGY_GRANT: f32 = 25.0;
pub const RV_ENERGY_DAILY_CAP: u32 = 4;
pub const RV_COOLDOWN_CUT_SECS: f32 = 30.0 * 60.0;
pub const RV_COOLDOWN_DAILY_CAP: u32 = 3;

// Debug starting balances (discovery rewards and milestone grants are the
// faucets in the full design; not implemented in the core-loop build).
pub const STARTING_COINS: u32 = 100;
pub const STARTING_GEMS: u32 = 50;

// --- Generators (spec §5, §19) ----------------------------------------------

/// Charge batches of 30-50 taps (spec §5.1); we ship the friendly top of range.
pub const CHARGE_BATCH_TAPS: u32 = 50;
/// Cooldown between charge batches, 30-120 min (spec §5.1); low end for v1.
pub const GENERATOR_COOLDOWN_SECS: f32 = 30.0 * 60.0;
/// Cooldown skips cost 1 gem per 2 remaining minutes (spec §9.4).
pub const COOLDOWN_SKIP_GEMS_PER_2_MIN: u32 = 1;
/// Dual-output split: 90% primary / 10% secondary (spec §5.1).
pub const DUAL_OUTPUT_PRIMARY_CHANCE: f64 = 0.90;
/// Consumable generators yield for a fixed tap count, then dissolve (spec §5.1).
pub const CONSUMABLE_TAPS: u32 = 10;
/// Ambient production interval of passive auto-producers. The spec leaves the
/// exact value to tuning; 30s keeps the board breathing without flooding it.
pub const AUTO_PRODUCER_INTERVAL_SECS: f32 = 30.0;

// --- Interaction (spec §6.3) ------------------------------------------------

/// Movement > 10 dp within 200 ms counts as drag intent; otherwise a tap.
pub const TAP_DRAG_THRESHOLD_PX: f32 = 10.0;
pub const TAP_DRAG_WINDOW_SECS: f32 = 0.2;
pub const GENERATOR_DEBOUNCE_SECS: f32 = 0.25;

// --- Combos (spec §8.3, §11.2) ----------------------------------------------

pub const COMBO_WINDOW_SECS: f32 = 2.0;

// --- Orders & relief (spec §7, §19) ------------------------------------------

pub const ORDER_SLOTS: usize = 3;
/// New orders wait in a hidden buffer while the dock is full (spec §13 #13).
pub const ORDER_BUFFER_MAX: usize = 2;
pub const ORDER_GENERATION_INTERVAL_SECS: f32 = 20.0;
/// After two T8+ fulfillments in one session, orders drift to T8-T10 (spec §7.3).
pub const SESSION_EXHAUSTION_AFTER_T8_ORDERS: u32 = 2;

pub const RELIEF_OCCUPIED_TRIGGER: usize = 58;
pub const RELIEF_SECONDARY_TRIGGER: usize = 3;
/// Relief pays 3.24x the single-item yield, nearest 50 (spec §7.2).
pub const RELIEF_PREMIUM: f64 = 3.24;
/// Escalation x1.25 after 10 min, x1.5 cap after 20 min (spec §7.4).
pub const RELIEF_ESCALATION_10M: f64 = 1.25;
pub const RELIEF_ESCALATION_20M: f64 = 1.5;

// --- Yield curves (spec §7.2, §4.2, §5.2) ------------------------------------

pub const ORDER_YIELD_BASE: f64 = 4.407;
pub const ORDER_YIELD_GROWTH: f64 = 1.936;

/// Round to the nearest multiple of `multiple` (half away from zero).
pub fn round_to_nearest(value: f64, multiple: f64) -> i64 {
    ((value / multiple).round() * multiple) as i64
}

/// Single-item order payout in coins (spec §7.2), rounded to nearest 5.
pub fn order_yield(tier: u8) -> u32 {
    round_to_nearest(
        ORDER_YIELD_BASE * ORDER_YIELD_GROWTH.powi(i32::from(tier) - 1),
        5.0,
    ) as u32
}

/// Season points for one item: coins / 10 rounded half-up (spec §7.2).
pub fn season_points(tier: u8) -> u32 {
    (f64::from(order_yield(tier)) / 10.0 + 0.5).floor() as u32
}

/// Relief order payout (3 items) = 3.24x single-item yield, nearest 50 (spec §7.2).
pub fn relief_item_yield(tier: u8) -> u32 {
    round_to_nearest(
        RELIEF_PREMIUM * ORDER_YIELD_BASE * ORDER_YIELD_GROWTH.powi(i32::from(tier) - 1),
        50.0,
    ) as u32
}

/// Escalated relief payout for a base payout (spec §7.4).
pub fn escalated_relief_payout(base: u32, age_secs: f32) -> u32 {
    let factor = if age_secs >= 20.0 * 60.0 {
        RELIEF_ESCALATION_20M
    } else if age_secs >= 10.0 * 60.0 {
        RELIEF_ESCALATION_10M
    } else {
        1.0
    };
    round_to_nearest(f64::from(base) * factor, 50.0) as u32
}

/// Refill price: 5 x 2^(k-1) gems, capped at the 6th deterrent tier (spec §9.3).
pub fn refill_cost(purchases_today: u32) -> u32 {
    let k = purchases_today.saturating_add(1).min(6);
    REFILL_BASE_GEMS * (1u32 << (k - 1))
}

/// Base items needed for tier L: N(L) = 2^(L-1) (spec §4.2, doubling law R1).
pub fn base_items(tier: u8) -> u64 {
    1u64 << (tier - 1)
}

/// Effective energy for tier L from a D-tier drop: E(L,D) = 2^(L-D) (spec §5.2).
pub fn energy_for_tier(tier: u8, drop_tier: u8) -> f64 {
    2f64.powi(i32::from(tier) - i32::from(drop_tier))
}

/// Tap-energy multiplier modes (spec §5.3). Unlocked by milestones M3/M5 in
/// the full design; the core-loop build exposes them ungated for tuning.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Resource)]
pub enum MultiplierMode {
    #[default]
    X1,
    X2,
    X4,
}

impl MultiplierMode {
    pub fn energy_cost(self) -> f32 {
        match self {
            MultiplierMode::X1 => 1.0,
            MultiplierMode::X2 => 2.0,
            MultiplierMode::X4 => 4.0,
        }
    }

    /// The mode spawns items this many tiers above the generator's drop tier.
    pub fn tier_shift(self) -> u8 {
        match self {
            MultiplierMode::X1 => 0,
            MultiplierMode::X2 => 1,
            MultiplierMode::X4 => 2,
        }
    }

    pub fn next(self) -> Self {
        match self {
            MultiplierMode::X1 => MultiplierMode::X2,
            MultiplierMode::X2 => MultiplierMode::X4,
            MultiplierMode::X4 => MultiplierMode::X1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MultiplierMode::X1 => "x1",
            MultiplierMode::X2 => "x2",
            MultiplierMode::X4 => "x4",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec §7.2 table: order pays column (formula-generated, spec QA check 9).
    #[test]
    fn order_yields_match_spec_anchors() {
        let expected = [5u32, 10, 15, 30, 60, 120, 230, 450, 870];
        for (i, value) in expected.iter().enumerate() {
            assert_eq!(order_yield(i as u8 + 1), *value, "tier {}", i + 1);
        }
    }

    #[test]
    fn season_points_match_spec_anchors() {
        assert_eq!(season_points(3), 2);
        assert_eq!(season_points(6), 12);
        assert_eq!(season_points(8), 45);
        assert_eq!(season_points(9), 87);
    }

    /// Spec §7.2 relief column: 3.24x yield rounded to nearest 50.
    #[test]
    fn relief_yields_match_spec_anchors() {
        assert_eq!(relief_item_yield(6), 400);
        assert_eq!(relief_item_yield(7), 750);
        assert_eq!(relief_item_yield(8), 1450);
        assert_eq!(relief_item_yield(9), 2800);
    }

    #[test]
    fn relief_escalation() {
        let base = relief_item_yield(7);
        assert_eq!(base, 750);
        assert_eq!(escalated_relief_payout(base, 5.0 * 60.0), 750);
        assert_eq!(escalated_relief_payout(base, 10.0 * 60.0), 950);
        assert_eq!(escalated_relief_payout(base, 21.0 * 60.0), 1150);
    }

    /// Spec §9.3: 5, 10, 20, 40, 80, 160 (deterrent cap on the 6th+).
    #[test]
    fn refill_costs_double_per_purchase() {
        assert_eq!(refill_cost(0), 5);
        assert_eq!(refill_cost(1), 10);
        assert_eq!(refill_cost(2), 20);
        assert_eq!(refill_cost(3), 40);
        assert_eq!(refill_cost(4), 80);
        assert_eq!(refill_cost(5), 160);
        assert_eq!(refill_cost(6), 160);
        assert_eq!(refill_cost(99), 160);
    }

    /// Spec §4.2 doubling law.
    #[test]
    fn doubling_law() {
        assert_eq!(base_items(1), 1);
        assert_eq!(base_items(4), 8);
        assert_eq!(base_items(10), 512);
        assert_eq!(base_items(15), 16384);
    }

    /// Spec §4.2 table column "Energy @ D=1" and spot checks of other Ds.
    #[test]
    fn effective_energy_table() {
        assert_eq!(energy_for_tier(4, 1), 8.0);
        assert_eq!(energy_for_tier(4, 4), 1.0);
        assert_eq!(energy_for_tier(10, 3), 128.0);
        assert_eq!(energy_for_tier(15, 1), 16384.0);
    }

    /// Spec §5.3 mode invariance: for any target tier, total energy is
    /// 2^(L-D) in every mode; only the action count shrinks.
    #[test]
    fn multiplier_modes_are_economy_invariant() {
        for mode in [MultiplierMode::X1, MultiplierMode::X2, MultiplierMode::X4] {
            for drop in 1u8..=4 {
                for target in drop..=15u8 {
                    let taps = 2f64.powi(i32::from(target - drop - mode.tier_shift()));
                    let energy = f64::from(mode.energy_cost()) * taps;
                    assert_eq!(
                        energy,
                        energy_for_tier(target, drop),
                        "mode {:?} target {} drop {}",
                        mode,
                        target,
                        drop
                    );
                }
            }
        }
    }
}
