//! Merge rules: the §6.1 drop resolution table as a pure function plus the
//! system that applies it to the world. Merging is strictly pairwise (§6.1)
//! and the chain ceiling blocks over-cap merges (§6.2).

use bevy::prelude::*;

use crate::game::DemonstratedMax;
use crate::game::board::{BoardLayout, BoardMap, CellPos, cell_locked};
use crate::game::economy::Toast;
use crate::game::generators::Generator;
use crate::game::items::{Cobwebbed, Item, spawn_item};
use crate::game::theme::{Chain, GameMaterials, GameMeshes};
use crate::game::ui::effects::BounceBack;

/// What occupies the target cell, as seen by the pure resolution rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OccupantView {
    Empty,
    LockedEmpty,
    SameItemActive,
    SameItemStatic,
    OtherItemActive,
    OtherItemStatic,
    Generator,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropAction {
    Merge,
    UnlockMerge,
    Swap,
    Move,
    Invalid,
}

/// The spec §6.1 drop resolution table (priority: merge, unlock-merge, swap,
/// move, invalid). The dragged item is `(chain, tier)`.
pub fn resolve_drop(dragged: (Chain, u8), target: OccupantView) -> DropAction {
    // The merge result (tier + 1) must not exceed the chain ceiling (§6.2).
    let next_ok = dragged.1 < dragged.0.ceiling();
    match target {
        OccupantView::SameItemActive if next_ok => DropAction::Merge,
        OccupantView::SameItemStatic if next_ok => DropAction::UnlockMerge,
        // Blocked at the ceiling: gentle "max" feedback, nothing consumed (§6.2).
        OccupantView::SameItemActive | OccupantView::SameItemStatic => DropAction::Invalid,
        // Different active item: swap. Generators never swap (§6.1/§6.3).
        OccupantView::OtherItemActive => DropAction::Swap,
        OccupantView::Generator => DropAction::Invalid,
        // A different cobwebbed item: invalid, bounce-back (§6.1 #5).
        OccupantView::OtherItemStatic | OccupantView::LockedEmpty => DropAction::Invalid,
        OccupantView::Empty => DropAction::Move,
    }
}

#[derive(Message)]
pub struct DropAttempted {
    pub dragged: Entity,
    pub target: CellPos,
}

#[derive(Message)]
pub struct MergeHappened {
    pub chain: Chain,
    pub tier: u8,
}

/// How the target cell looks to the dragged `(chain, tier)` item.
fn occupant_view(
    board: &BoardMap,
    items: &Query<(Entity, &Item, &CellPos, Option<&Cobwebbed>, &Transform)>,
    generators: &Query<(), With<Generator>>,
    target: CellPos,
    dragged: (Chain, u8),
) -> OccupantView {
    match board.get(target) {
        None => {
            if cell_locked(target) {
                OccupantView::LockedEmpty
            } else {
                OccupantView::Empty
            }
        }
        Some(entity) if generators.contains(entity) => OccupantView::Generator,
        Some(entity) => match items.get(entity) {
            Ok((_, item, _, cobwebbed, _)) => {
                let same = item.chain == dragged.0 && item.tier == dragged.1;
                match (same, cobwebbed.is_some()) {
                    (true, false) => OccupantView::SameItemActive,
                    (true, true) => OccupantView::SameItemStatic,
                    (false, false) => OccupantView::OtherItemActive,
                    (false, true) => OccupantView::OtherItemStatic,
                }
            }
            Err(_) => OccupantView::Generator,
        },
    }
}

pub struct MergePlugin;

impl Plugin for MergePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DropAttempted>()
            .add_message::<MergeHappened>()
            .add_systems(Update, apply_drop);
    }
}

#[allow(clippy::too_many_arguments)]
/// Apply the drop resolution table to a finished drag (spec §6.1).
fn apply_drop(
    mut events: MessageReader<DropAttempted>,
    mut commands: Commands,
    mut board: ResMut<BoardMap>,
    items: Query<(Entity, &Item, &CellPos, Option<&Cobwebbed>, &Transform)>,
    generators: Query<(), With<Generator>>,
    meshes: Res<GameMeshes>,
    materials: Res<GameMaterials>,
    layout: Res<BoardLayout>,
    mut max: ResMut<DemonstratedMax>,
    mut merges: MessageWriter<MergeHappened>,
    mut toasts: MessageWriter<Toast>,
) {
    for event in events.read() {
        let Ok((dragged_entity, dragged_item, origin, cobwebbed, dragged_transform)) =
            items.get(event.dragged)
        else {
            continue;
        };
        // Only active, un-cobwebbed items can be dragged (§3.3 item path).
        if cobwebbed.is_some() {
            continue;
        }
        let dragged = (dragged_item.chain, dragged_item.tier);

        // Dropping back onto the origin cell is a no-op.
        if *origin == event.target {
            commands
                .entity(dragged_entity)
                .insert(BounceBack::to(*origin));
            continue;
        }

        let view = occupant_view(&board, &items, &generators, event.target, dragged);
        let action = resolve_drop(dragged, view);

        match action {
            DropAction::Merge => {
                let Some(target_entity) = board.get(event.target) else {
                    continue;
                };
                let tier = dragged.1 + 1;
                commands.entity(dragged_entity).despawn();
                commands.entity(target_entity).despawn();
                board.set(event.target, None);
                let item = spawn_item(
                    &mut commands,
                    &meshes,
                    &materials,
                    &layout,
                    event.target,
                    dragged.0,
                    tier,
                );
                board.set(event.target, Some(item));
                max.0 = max.0.max(tier);
                merges.write(MergeHappened {
                    chain: dragged.0,
                    tier,
                });
            }
            DropAction::UnlockMerge => {
                let Some(static_entity) = board.get(event.target) else {
                    continue;
                };
                let tier = dragged.1 + 1;
                commands.entity(dragged_entity).despawn();
                commands.entity(static_entity).despawn();
                board.set(event.target, None);
                let item = spawn_item(
                    &mut commands,
                    &meshes,
                    &materials,
                    &layout,
                    event.target,
                    dragged.0,
                    tier,
                );
                board.set(event.target, Some(item));
                max.0 = max.0.max(tier);
                merges.write(MergeHappened {
                    chain: dragged.0,
                    tier,
                });
                toasts.write(Toast::new("Cell unlocked!"));
            }
            DropAction::Swap => {
                let Some(other_entity) = board.get(event.target) else {
                    continue;
                };
                let Ok((_, _, _, _, other_transform)) = items.get(other_entity) else {
                    continue;
                };
                // Exchange cell positions, keeping each item's scale/rotation.
                let mut moved_a = *dragged_transform;
                moved_a.translation = event.target.local_center().extend(2.0);
                let mut moved_b = *other_transform;
                moved_b.translation = origin.local_center().extend(2.0);
                commands
                    .entity(dragged_entity)
                    .insert((event.target, moved_a));
                commands.entity(other_entity).insert((*origin, moved_b));
                board.swap(*origin, event.target);
            }
            DropAction::Move => {
                commands.entity(dragged_entity).insert((
                    event.target,
                    Transform::from_translation(event.target.local_center().extend(2.0)),
                ));
                board.set(*origin, None);
                board.set(event.target, Some(dragged_entity));
            }
            DropAction::Invalid => {
                // Blocked at the ceiling: gentle "max" feedback (§6.2).
                if matches!(
                    view,
                    OccupantView::SameItemActive | OccupantView::SameItemStatic
                ) {
                    toasts.write(Toast::new("Max tier for this chain"));
                }
                commands
                    .entity(dragged_entity)
                    .insert(BounceBack::to(*origin));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dragged() -> (Chain, u8) {
        (Chain::Amber, 3)
    }

    #[test]
    fn identical_active_item_merges() {
        assert_eq!(
            resolve_drop(dragged(), OccupantView::SameItemActive),
            DropAction::Merge
        );
    }

    #[test]
    fn identical_cobwebbed_item_unlocks() {
        assert_eq!(
            resolve_drop(dragged(), OccupantView::SameItemStatic),
            DropAction::UnlockMerge
        );
    }

    #[test]
    fn different_item_swaps_but_generators_do_not() {
        assert_eq!(
            resolve_drop(dragged(), OccupantView::OtherItemActive),
            DropAction::Swap
        );
        assert_eq!(
            resolve_drop(dragged(), OccupantView::Generator),
            DropAction::Invalid
        );
    }

    #[test]
    fn empty_cell_moves() {
        assert_eq!(
            resolve_drop(dragged(), OccupantView::Empty),
            DropAction::Move
        );
    }

    #[test]
    fn different_cobwebbed_item_is_invalid() {
        assert_eq!(
            resolve_drop(dragged(), OccupantView::OtherItemStatic),
            DropAction::Invalid
        );
        assert_eq!(
            resolve_drop(dragged(), OccupantView::LockedEmpty),
            DropAction::Invalid
        );
    }

    #[test]
    fn chain_ceiling_blocks_the_merge() {
        // Amber ceiling is 15; two T15s cannot merge (§6.2).
        assert_eq!(
            resolve_drop((Chain::Amber, 15), OccupantView::SameItemActive),
            DropAction::Invalid
        );
        // Jade ceiling is 7 (§4.1).
        assert_eq!(
            resolve_drop((Chain::Jade, 7), OccupantView::SameItemActive),
            DropAction::Invalid
        );
        // One below the ceiling still merges.
        assert_eq!(
            resolve_drop((Chain::Jade, 6), OccupantView::SameItemActive),
            DropAction::Merge
        );
    }
}
