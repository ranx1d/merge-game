//! The order dock: 3 active orders + the relief slot across the top of the
//! board (spec §3.4, §7.1). Cards are tappable and show live payouts.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::game::board::CellPos;
use crate::game::items::{Cobwebbed, Item};
use crate::game::orders::{Order, OrderFulfillRequested, OrdersState, board_inventory};
use crate::game::ui::UiNodes;

#[derive(Component)]
pub struct OrderCardRef(pub u32);

#[derive(Component)]
pub struct CardTexts {
    pub items: Entity,
    pub reward: Entity,
}

const FULFILLABLE: Color = Color::hsl(145.0, 0.6, 0.45);
const RELIEF: Color = Color::hsl(45.0, 0.9, 0.55);
const LOCKED: Color = Color::linear_rgb(0.28, 0.30, 0.36);

#[allow(clippy::too_many_arguments)]
/// Keep card entities in sync with the orders resource: remove stale cards,
/// spawn missing ones, update text, payouts (with escalation) and
/// satisfiability colors every frame.
pub fn sync_dock(
    orders: Res<OrdersState>,
    time: Res<Time>,
    items: Query<(&Item, &CellPos), Without<Cobwebbed>>,
    nodes: Res<UiNodes>,
    mut commands: Commands,
    cards: Query<(Entity, &OrderCardRef, &CardTexts)>,
    mut texts: Query<&mut Text>,
    mut borders: Query<&mut BorderColor>,
) {
    let Some(dock) = nodes.dock_row else {
        return;
    };
    let current: Vec<&Order> = orders
        .slots
        .iter()
        .flatten()
        .chain(orders.relief.as_ref())
        .collect();

    // Remove cards whose order is gone.
    for (entity, card, _) in &cards {
        if !current.iter().any(|order| order.id == card.0) {
            commands.entity(entity).despawn();
        }
    }

    // Spawn cards for orders without one yet.
    for order in &current {
        if !cards.iter().any(|(_, card, _)| card.0 == order.id) {
            spawn_card(&mut commands, dock, order.id, order.relief);
        }
    }

    // Update contents.
    let inventory = board_inventory(&items);
    for (card_entity, card, card_texts) in &cards {
        let Some(order) = current.iter().find(|o| o.id == card.0) else {
            continue;
        };
        let (chain, tier) = order.items[0];
        let count = order.items.len();
        let items_line = format!("{} T{} x{count}", chain.label(), tier);
        let payout = order.payout(time.elapsed_secs());
        let reward_line = if order.relief {
            format!("{payout}c RELIEF")
        } else {
            format!("{payout}c +{}sp", order.season_points)
        };
        if let Ok(mut text) = texts.get_mut(card_texts.items) {
            *text = Text::new(items_line);
        }
        if let Ok(mut text) = texts.get_mut(card_texts.reward) {
            *text = Text::new(reward_line);
        }
        let fulfillable = inventory
            .get(&order.items[0])
            .is_some_and(|c| *c as usize >= order.items.len());
        let border = if fulfillable {
            FULFILLABLE
        } else if order.relief {
            RELIEF
        } else {
            LOCKED
        };
        if let Ok(mut border_color) = borders.get_mut(card_entity) {
            *border_color = BorderColor::all(border);
        }
    }
}

fn spawn_card(commands: &mut Commands, parent: Entity, id: u32, relief: bool) {
    let card = commands
        .spawn((
            Button,
            Hovered::default(),
            OrderCardRef(id),
            Node {
                width: Val::Percent(24.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                padding: UiRect::all(Val::Px(3.0)),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(if relief {
                Color::linear_rgb(0.22, 0.17, 0.08)
            } else {
                Color::linear_rgb(0.12, 0.13, 0.18)
            }),
            BorderColor::all(LOCKED),
        ))
        .id();
    let items_text = commands
        .spawn((
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::linear_rgb(0.92, 0.93, 0.97)),
        ))
        .id();
    let reward_text = commands
        .spawn((
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(Color::hsl(45.0, 0.8, 0.6)),
        ))
        .id();
    commands.entity(items_text).insert(ChildOf(card));
    commands.entity(reward_text).insert(ChildOf(card));
    commands
        .entity(card)
        .insert(CardTexts {
            items: items_text,
            reward: reward_text,
        })
        .insert(ChildOf(parent));
}

/// Tap a card to fulfill the order (items are collected from the board).
pub fn order_card_activated(
    activate: On<Activate>,
    cards: Query<&OrderCardRef>,
    mut fulfill: MessageWriter<OrderFulfillRequested>,
) {
    if let Ok(card) = cards.get(activate.entity) {
        fulfill.write(OrderFulfillRequested { id: card.0 });
    }
}
