//! Items: `(chain, tier)` identity (spec §4.1) and spawning.

use bevy::prelude::*;

use crate::game::board::{BoardLayout, CellPos};
use crate::game::theme::{self, Chain, GameMaterials, GameMeshes, Shape};
use crate::game::ui::effects::PopAnim;

#[derive(Component, Clone, Copy, Debug)]
pub struct Item {
    pub chain: Chain,
    pub tier: u8,
}

/// Static item under cobweb in a locked cell: a merge target only (spec §3.3).
#[derive(Component)]
pub struct Cobwebbed;

/// Spawn an active item into `pos` as a child of the board root and return
/// its entity. The caller registers it in the [`crate::game::board::BoardMap`].
pub fn spawn_item(
    commands: &mut Commands,
    meshes: &GameMeshes,
    materials: &GameMaterials,
    layout: &BoardLayout,
    pos: CellPos,
    chain: Chain,
    tier: u8,
) -> Entity {
    let radius = theme::tier_radius(tier);
    let mut transform = Transform::from_translation(pos.local_center().extend(2.0));
    transform.scale = Vec3::new(radius, radius, 1.0);
    // RegularPolygon(4) renders as a diamond; rotate for an axis-aligned square.
    if chain.shape() == Shape::Square {
        transform.rotate_z(std::f32::consts::FRAC_PI_4);
    }
    commands
        .spawn((
            Item { chain, tier },
            pos,
            Mesh2d(meshes.get(chain.shape())),
            MeshMaterial2d(materials.item(chain, tier)),
            transform,
            PopAnim {
                base: transform.scale,
                t: 0.0,
            },
        ))
        .insert(ChildOf(layout.root))
        .id()
}
