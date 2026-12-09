//! Endless merge-2 core loop (design spec v1.0, 2026-12-09).
//!
//! Scope of this first implementation ("core loop only"):
//! - 7x9 board with cobwebbed lockout map and unlock via item merges (spec §3)
//! - Items, chains, tier ladder, doubling law (spec §4)
//! - All four generator types, drop tiers, multiplier modes (spec §5)
//! - Merge rules and the §6.1 drop resolution table (spec §6)
//! - Energy tank, refill curve, RV debug stubs with daily caps (spec §9)
//! - Orders, yield curves, session exhaustion, relief + escalation (spec §7)
//! - Combo window feedback (spec §8.3); shapes only, no assets (spec §18)
//!
//! Not yet implemented (roadmap, see README): persistence & offline
//! progression (§13, §16), milestones M1-M6 (§10), facility investment
//! (§9.5), storage pockets (§9.4), double bubbles & bonus drops (§11.3),
//! discovery rewards (§10.3), season pass / album / sprint (§12), IAP, audio,
//! haptics, server validation. Curves for those systems already live in
//! `tuning.rs` and are pinned by its tests.

pub mod board;
pub mod combo;
mod drag;
pub mod economy;
pub mod energy;
pub mod generators;
pub mod items;
pub mod merge;
pub mod orders;
pub mod theme;
pub mod tuning;
pub mod ui;

use bevy::prelude::*;

use board::{BoardLayout, BoardMap, CellPos};
use generators::{GenKind, spawn_generator};
use items::spawn_item;
use theme::{Chain, GameMaterials, GameMeshes};
use tuning::MultiplierMode;

/// Highest tier ever produced on the board; anchors order generation (spec §7.1).
#[derive(Resource, Clone, Copy, Debug)]
pub struct DemonstratedMax(pub u8);

impl Default for DemonstratedMax {
    fn default() -> Self {
        DemonstratedMax(1)
    }
}

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(theme::BOARD_BACKDROP))
            .init_resource::<MultiplierMode>()
            .insert_resource(DemonstratedMax(1))
            .add_plugins((
                board::BoardPlugin,
                generators::GeneratorsPlugin,
                merge::MergePlugin,
                drag::DragPlugin,
                energy::EnergyPlugin,
                economy::EconomyPlugin,
                orders::OrdersPlugin,
                combo::ComboPlugin,
                ui::UiPlugin,
            ))
            .add_systems(Startup, init_theme.before(board::spawn_cells))
            .add_systems(
                Startup,
                (spawn_camera, setup_world).after(board::spawn_cells),
            );
    }
}

/// Build the shared shape meshes and tinted materials before the board spawns.
fn init_theme(world: &mut World) {
    let game_meshes = {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        GameMeshes::from_assets(&mut meshes)
    };
    world.insert_resource(game_meshes);
    let game_materials = {
        let mut materials = world.resource_mut::<Assets<ColorMaterial>>();
        GameMaterials::from_assets(&mut materials)
    };
    world.insert_resource(game_materials);
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((Camera2d, Msaa::Off));
}

/// Starting playfield content: the four generator types and two T1 items
/// inside the initially unlocked rows (spec §3.3; content arrival that the
/// full design gates behind milestones is available from the start here).
#[allow(clippy::too_many_arguments)]
fn setup_world(
    mut commands: Commands,
    layout: Res<BoardLayout>,
    meshes: Res<GameMeshes>,
    materials: Res<GameMaterials>,
    mut material_assets: ResMut<Assets<ColorMaterial>>,
    mut board: ResMut<BoardMap>,
) {
    spawn_generator(
        &mut commands,
        &meshes,
        &mut material_assets,
        &layout,
        &mut board,
        CellPos::new(3, 3),
        GenKind::DualOutput,
    );
    spawn_generator(
        &mut commands,
        &meshes,
        &mut material_assets,
        &layout,
        &mut board,
        CellPos::new(3, 4),
        GenKind::ActiveEnergy,
    );
    spawn_generator(
        &mut commands,
        &meshes,
        &mut material_assets,
        &layout,
        &mut board,
        CellPos::new(3, 5),
        GenKind::AutoProducer,
    );
    spawn_generator(
        &mut commands,
        &meshes,
        &mut material_assets,
        &layout,
        &mut board,
        CellPos::new(1, 5),
        GenKind::Consumable,
    );

    // Two starting T1 items (spec §3.3).
    for col in [2u8, 4u8] {
        let item = spawn_item(
            &mut commands,
            &meshes,
            &materials,
            &layout,
            CellPos::new(col, 4),
            Chain::Amber,
            1,
        );
        board.set(CellPos::new(col, 4), Some(item));
    }
}
