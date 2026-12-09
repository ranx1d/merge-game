//! Orders and board relief (spec §7): the 3+1 dock, band-shaped generation
//! anchored to demonstrated max, session exhaustion drift, relief orders with
//! escalation, and the yield curves from `tuning`.

use std::collections::{HashMap, VecDeque};

use bevy::prelude::*;
use rand::Rng;

use crate::game::DemonstratedMax;
use crate::game::board::{BoardMap, CellPos};
use crate::game::economy::{Coins, SeasonPoints, Toast};
use crate::game::items::{Cobwebbed, Item};
use crate::game::theme::Chain;
use crate::game::tuning;

/// A customer request (spec §7.1): 1-3 items, pays coins + season points.
/// Orders do not expire; only relief orders escalate (§7.4).
#[derive(Clone, Debug)]
pub struct Order {
    pub id: u32,
    pub items: Vec<(Chain, u8)>,
    pub coins: u32,
    pub season_points: u32,
    pub relief: bool,
    pub spawned_at: f32,
}

impl Order {
    /// Current payout incl. relief escalation (spec §7.4).
    pub fn payout(&self, now: f32) -> u32 {
        if self.relief {
            tuning::escalated_relief_payout(self.coins, now - self.spawned_at)
        } else {
            self.coins
        }
    }
}

#[derive(Resource)]
pub struct OrdersState {
    pub slots: [Option<Order>; tuning::ORDER_SLOTS],
    pub relief: Option<Order>,
    pub buffer: VecDeque<Order>,
    next_id: u32,
    /// Orders with a T8+ item fulfilled this session (§7.3).
    pub fulfilled_t8_session: u32,
    pub exhausted: bool,
    pub generation_timer: Timer,
}

impl Default for OrdersState {
    fn default() -> Self {
        OrdersState {
            slots: [const { None }; tuning::ORDER_SLOTS],
            relief: None,
            buffer: VecDeque::new(),
            next_id: 0,
            fulfilled_t8_session: 0,
            exhausted: false,
            generation_timer: Timer::from_seconds(
                tuning::ORDER_GENERATION_INTERVAL_SECS,
                TimerMode::Repeating,
            ),
        }
    }
}

impl OrdersState {
    /// Order generation targets the band [demonstrated max - 2, demonstrated
    /// max] (spec §7.1). After session exhaustion the band drifts to T8-T10
    /// (spec §7.3). The dock fills from the hidden buffer first (§13 #13).
    pub fn generate(&mut self, demonstrated_max: u8, now: f32) {
        let (lo, hi) = if self.exhausted {
            (8u8.min(demonstrated_max), 10u8.min(demonstrated_max))
        } else {
            (demonstrated_max.saturating_sub(2).max(1), demonstrated_max)
        };
        if lo < 1 {
            return;
        }
        let candidates: Vec<Chain> = Chain::ALL
            .iter()
            .copied()
            .filter(|chain| chain.ceiling() >= lo)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let chain = candidates[rand::rng().random_range(0..candidates.len())];
        let tier = rand::rng().random_range(lo..=hi.min(chain.ceiling()));
        // 1-3 items of the same kind (duplicates allowed, spec §7.1).
        let roll: f32 = rand::rng().random();
        let count = if roll < 0.5 {
            1
        } else if roll < 0.85 {
            2
        } else {
            3
        };
        let items = vec![(chain, tier); count];
        let coins: u32 = items.iter().map(|(_, t)| tuning::order_yield(*t)).sum();
        let season_points: u32 = items.iter().map(|(_, t)| tuning::season_points(*t)).sum();
        self.next_id += 1;
        let order = Order {
            id: self.next_id,
            items,
            coins,
            season_points,
            relief: false,
            spawned_at: now,
        };
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(order);
        } else if self.buffer.len() < tuning::ORDER_BUFFER_MAX {
            self.buffer.push_back(order);
        }
    }

    fn remove(&mut self, id: u32) -> Option<Order> {
        if let Some(slot) = self
            .slots
            .iter_mut()
            .find(|s| s.as_ref().is_some_and(|o| o.id == id))
        {
            return slot.take();
        }
        if self.relief.as_ref().is_some_and(|o| o.id == id) {
            return self.relief.take();
        }
        None
    }

    pub fn find(&self, id: u32) -> Option<&Order> {
        self.slots
            .iter()
            .flatten()
            .chain(self.relief.as_ref())
            .find(|o| o.id == id)
    }
}

#[derive(Message)]
pub struct OrderFulfillRequested {
    pub id: u32,
}

/// Count active items per (chain, tier) for order satisfiability.
pub fn board_inventory(
    items: &Query<(&Item, &CellPos), Without<Cobwebbed>>,
) -> HashMap<(Chain, u8), u32> {
    let mut inventory = HashMap::new();
    for (item, _) in items {
        *inventory.entry((item.chain, item.tier)).or_insert(0) += 1;
    }
    inventory
}

pub struct OrdersPlugin;

impl Plugin for OrdersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OrdersState>()
            .add_message::<OrderFulfillRequested>()
            .add_systems(
                Update,
                (
                    order_generation,
                    relief_triggers,
                    fulfill_order.after(order_generation),
                ),
            )
            .add_systems(Startup, fill_initial_orders);
    }
}

fn fill_initial_orders(mut orders: ResMut<OrdersState>, max: Res<DemonstratedMax>) {
    for _ in 0..tuning::ORDER_SLOTS {
        orders.generate(max.0, 0.0);
    }
}

/// Periodic generation into free slots / the hidden buffer (spec §7.1, §13 #13).
fn order_generation(time: Res<Time>, mut orders: ResMut<OrdersState>, max: Res<DemonstratedMax>) {
    let has_free_slot = orders.slots.iter().any(|s| s.is_none());
    if !has_free_slot && orders.buffer.len() >= tuning::ORDER_BUFFER_MAX {
        return;
    }
    orders.generation_timer.tick(time.delta());
    if orders.generation_timer.just_finished() {
        orders.generate(max.0, time.elapsed_secs());
    }
    // Promote buffered orders into free dock slots.
    while let Some(order) = orders.buffer.front().cloned() {
        if let Some(slot) = orders.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(order);
            orders.buffer.pop_front();
        } else {
            break;
        }
    }
}

/// Relief architecture (spec §7.4): force-spawn a relief order when the board
/// clogs up. The auto-order variant fires when three max-tier byproducts sit
/// on the board. Board lock (63/63, no valid merges) always force-spawns (§13.1).
fn relief_triggers(
    time: Res<Time>,
    board: Res<BoardMap>,
    items: Query<(&Item, &CellPos), Without<Cobwebbed>>,
    mut orders: ResMut<OrdersState>,
    mut toasts: MessageWriter<Toast>,
) {
    if orders.relief.is_some() {
        return;
    }
    let occupied = board.occupied_count();
    let inventory = board_inventory(&items);

    // Secondary (jade) byproducts by tier.
    let mut jade_by_tier: HashMap<u8, u32> = HashMap::new();
    let mut jade_total = 0u32;
    for ((chain, tier), count) in &inventory {
        if chain.is_secondary() {
            jade_by_tier.insert(*tier, *count);
            jade_total += count;
        }
    }

    // Auto-order: three max-tier byproducts (§7.4 #2).
    let auto_order_tier = jade_by_tier
        .get(&Chain::Jade.ceiling())
        .is_some_and(|c| *c >= 3)
        .then_some(Chain::Jade.ceiling());

    // No valid merges left at a full board: force relief (§13.1).
    let board_locked =
        occupied >= tuning::GRID_COLS * tuning::GRID_ROWS && inventory.values().all(|c| *c < 2);

    let trigger = auto_order_tier.is_some()
        || board_locked
        || (occupied >= tuning::RELIEF_OCCUPIED_TRIGGER
            && jade_total as usize >= tuning::RELIEF_SECONDARY_TRIGGER);

    if !trigger {
        return;
    }

    // Relief asks for 3x secondary items at the most common jade tier
    // (falling back to any tier, then T1).
    let tier = auto_order_tier
        .or_else(|| {
            jade_by_tier
                .iter()
                .max_by_key(|(t, c)| (**c, *t))
                .map(|(t, _)| *t)
        })
        .unwrap_or(1);
    orders.next_id += 1;
    orders.relief = Some(Order {
        id: orders.next_id,
        items: vec![(Chain::Jade, tier); 3],
        coins: tuning::relief_item_yield(tier),
        season_points: 0,
        relief: true,
        spawned_at: time.elapsed_secs(),
    });
    toasts.write(Toast::new("Relief order available"));
}

#[allow(clippy::too_many_arguments)]
/// Tap-to-fulfill: consume the requested items from the board and pay out
/// coins + season points (spec §7.1-7.2).
fn fulfill_order(
    mut events: MessageReader<OrderFulfillRequested>,
    time: Res<Time>,
    mut orders: ResMut<OrdersState>,
    mut board: ResMut<BoardMap>,
    items: Query<(Entity, &Item, &CellPos), Without<Cobwebbed>>,
    mut coins: ResMut<Coins>,
    mut season_points: ResMut<SeasonPoints>,
    mut toasts: MessageWriter<Toast>,
    mut commands: Commands,
) {
    for OrderFulfillRequested { id } in events.read() {
        let Some(order) = orders.find(*id).cloned() else {
            continue;
        };

        // Pick board entities for every requested item (deterministic order).
        let mut consumed: Vec<Entity> = Vec::with_capacity(order.items.len());
        let mut missing = false;
        for (chain, tier) in &order.items {
            let found = items.iter().find(|(e, item, _)| {
                item.chain == *chain && item.tier == *tier && !consumed.contains(e)
            });
            match found {
                Some((entity, _, _)) => consumed.push(entity),
                None => {
                    missing = true;
                    break;
                }
            }
        }
        if missing {
            toasts.write(Toast::new("Missing items"));
            continue;
        }

        for entity in &consumed {
            if let Ok((_, _, pos)) = items.get(*entity) {
                board.set(*pos, None);
            }
            commands.entity(*entity).despawn();
        }
        let payout = order.payout(time.elapsed_secs());
        coins.0 += payout;
        season_points.0 += order.season_points;
        toasts.write(Toast::new(format!("Order fulfilled: +{payout} coins")));

        // Session exhaustion bookkeeping (spec §7.3).
        if order.items.iter().any(|(_, tier)| *tier >= 8) {
            orders.fulfilled_t8_session += 1;
            if orders.fulfilled_t8_session >= tuning::SESSION_EXHAUSTION_AFTER_T8_ORDERS
                && !orders.exhausted
            {
                orders.exhausted = true;
                toasts.write(Toast::new("Orders drift to T8-T10 for now"));
            }
        }
        orders.remove(*id);
    }
}
