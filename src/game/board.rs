//! The 7x9 playfield: geometry, cell states, lockout map and occupancy.
//! The board never scrolls and never resizes (spec §3.1).

use bevy::camera::Projection;
use bevy::prelude::*;

use crate::game::items::{Cobwebbed, Item};
use crate::game::theme::{self, Chain, GameMaterials, GameMeshes};
use crate::game::tuning;

/// Board position, 0-indexed. Row 0 is the top row (spec rows are 1-based).
#[derive(Clone, Copy, Component, PartialEq, Eq, Debug, Hash)]
pub struct CellPos {
    pub col: u8,
    pub row: u8,
}

impl CellPos {
    pub fn new(col: u8, row: u8) -> Self {
        CellPos { col, row }
    }

    pub fn try_new(col: i32, row: i32) -> Option<Self> {
        if col < 0 || row < 0 || col >= tuning::GRID_COLS as i32 || row >= tuning::GRID_ROWS as i32
        {
            None
        } else {
            Some(CellPos::new(col as u8, row as u8))
        }
    }

    pub fn index(self) -> usize {
        self.row as usize * tuning::GRID_COLS + self.col as usize
    }

    /// Local position (relative to the board root) of this cell's center.
    pub fn local_center(self) -> Vec2 {
        Vec2::new(
            (f32::from(self.col) - (tuning::GRID_COLS as f32 - 1.0) / 2.0) * tuning::CELL_SIZE,
            ((tuning::GRID_ROWS as f32 - 1.0) / 2.0 - f32::from(self.row)) * tuning::CELL_SIZE,
        )
    }

    /// Board cell containing the given local point, if any.
    pub fn from_local(point: Vec2) -> Option<CellPos> {
        let half_w = tuning::GRID_COLS as f32 * tuning::CELL_SIZE / 2.0;
        let half_h = tuning::GRID_ROWS as f32 * tuning::CELL_SIZE / 2.0;
        if point.x < -half_w || point.x >= half_w || point.y > half_h || point.y <= -half_h {
            return None;
        }
        let col = ((point.x + half_w) / tuning::CELL_SIZE).floor() as i32;
        let row = ((half_h - point.y) / tuning::CELL_SIZE).floor() as i32;
        CellPos::try_new(col, row)
    }

    pub fn all() -> impl Iterator<Item = CellPos> {
        (0..tuning::GRID_ROWS as u8)
            .flat_map(|row| (0..tuning::GRID_COLS as u8).map(move |col| CellPos::new(col, row)))
    }

    /// 4-neighborhood, in board bounds.
    pub fn neighbors(self) -> impl Iterator<Item = CellPos> {
        [
            CellPos::try_new(i32::from(self.col), i32::from(self.row) - 1),
            CellPos::try_new(i32::from(self.col) + 1, i32::from(self.row)),
            CellPos::try_new(i32::from(self.col), i32::from(self.row) + 1),
            CellPos::try_new(i32::from(self.col) - 1, i32::from(self.row)),
        ]
        .into_iter()
        .flatten()
    }
}

/// Rows 4-6 (1-based) start unlocked: 21 cells (spec §3.3).
pub fn row_unlocked(row: u8) -> bool {
    tuning::UNLOCKED_ROWS.contains(&row)
}

pub fn cell_locked(pos: CellPos) -> bool {
    !row_unlocked(pos.row)
}

/// Lockout map (spec §3.3): every locked cell holds a designated static item
/// wrapped in cobweb, chosen deterministically by position (a data-driven
/// map in the full design; the launch layout is a stable formula).
pub fn lockout_item(pos: CellPos) -> (Chain, u8) {
    let tier = 2 + (u16::from(pos.col) + u16::from(pos.row) + 1) % 5; // 2..=6
    let chain = match (pos.col + pos.row) % 3 {
        0 => Chain::Amber,
        1 => Chain::Azure,
        _ => Chain::Jade,
    };
    (chain, tier as u8)
}

/// Marker for the root entity all board visuals hang under.
#[derive(Component)]
pub struct BoardRootMarker;

/// Board placement info kept in sync by the layout system.
#[derive(Resource, Clone, Copy)]
pub struct BoardLayout {
    pub root: Entity,
    pub center: Vec2,
}

impl Default for BoardLayout {
    fn default() -> Self {
        BoardLayout {
            root: Entity::PLACEHOLDER,
            center: Vec2::ZERO,
        }
    }
}

impl BoardLayout {
    pub fn world_to_local(&self, world: Vec2) -> Vec2 {
        world - self.center
    }

    pub fn local_to_world(&self, local: Vec2) -> Vec2 {
        local + self.center
    }
}

/// Occupancy of every cell: an item, a generator, or a cobwebbed static item.
#[derive(Resource)]
pub struct BoardMap {
    occupants: [Option<Entity>; tuning::GRID_COLS * tuning::GRID_ROWS],
}

impl Default for BoardMap {
    fn default() -> Self {
        BoardMap {
            occupants: [const { None }; tuning::GRID_COLS * tuning::GRID_ROWS],
        }
    }
}

impl BoardMap {
    pub fn get(&self, pos: CellPos) -> Option<Entity> {
        self.occupants[pos.index()]
    }

    pub fn set(&mut self, pos: CellPos, occupant: Option<Entity>) {
        self.occupants[pos.index()] = occupant;
    }

    pub fn swap(&mut self, a: CellPos, b: CellPos) {
        self.occupants.swap(a.index(), b.index());
    }

    /// Total occupied cells (cobwebbed statics count: their cells are not free).
    pub fn occupied_count(&self) -> usize {
        self.occupants.iter().filter(|o| o.is_some()).count()
    }

    pub fn is_free(&self, pos: CellPos) -> bool {
        self.get(pos).is_none()
    }

    /// Any free, unlocked cell exists? (spec §6.4: no charge without delivery).
    pub fn has_free_unlocked(&self) -> bool {
        CellPos::all().any(|pos| row_unlocked(pos.row) && self.is_free(pos))
    }

    /// Nearest free unlocked cell by breadth-first search from `from`
    /// (adjacent-first spawn placement for tapped generators).
    pub fn nearest_free(&self, from: CellPos) -> Option<CellPos> {
        let mut visited = [false; tuning::GRID_COLS * tuning::GRID_ROWS];
        let mut queue = std::collections::VecDeque::from([from]);
        visited[from.index()] = true;
        while let Some(pos) = queue.pop_front() {
            if pos != from && row_unlocked(pos.row) && self.is_free(pos) {
                return Some(pos);
            }
            for n in pos.neighbors() {
                if !visited[n.index()] {
                    visited[n.index()] = true;
                    queue.push_back(n);
                }
            }
        }
        None
    }

    /// A free cell directly adjacent to `from`, for passive producers
    /// (spec §5.1: spawn into an adjacent empty cell, silently skip if none).
    pub fn adjacent_free(&self, from: CellPos) -> Option<CellPos> {
        from.neighbors()
            .find(|n| row_unlocked(n.row) && self.is_free(*n))
    }
}

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BoardMap>()
            .init_resource::<BoardLayout>()
            .add_systems(Startup, (spawn_board_root, spawn_cells).chain())
            .add_systems(Update, update_board_layout);
    }
}

fn spawn_board_root(mut commands: Commands, mut layout: ResMut<BoardLayout>) {
    let root = commands
        .spawn((BoardRootMarker, Transform::default(), Visibility::default()))
        .id();
    layout.root = root;
}

/// Cell backgrounds, the plate behind the grid and, for locked cells, the
/// cobwebbed static item that makes the cell a merge target (spec §3.2-3.3).
pub fn spawn_cells(
    mut commands: Commands,
    layout: Res<BoardLayout>,
    meshes: Res<GameMeshes>,
    materials: Res<GameMaterials>,
    mut board: ResMut<BoardMap>,
) {
    let root = layout.root;

    // Backdrop plate behind the grid.
    commands.entity(root).with_children(|parent| {
        parent.spawn((
            Sprite {
                color: theme::BOARD_BACKDROP,
                custom_size: Some(Vec2::new(
                    tuning::GRID_COLS as f32 * tuning::CELL_SIZE + 30.0,
                    tuning::GRID_ROWS as f32 * tuning::CELL_SIZE + 30.0,
                )),
                ..default()
            },
            Transform::from_xyz(0.0, 0.0, -1.0),
        ));
    });

    for pos in CellPos::all() {
        // Cell background.
        commands.entity(root).with_children(|parent| {
            parent.spawn((
                Sprite {
                    color: if cell_locked(pos) {
                        theme::CELL_LOCKED
                    } else {
                        theme::CELL_UNLOCKED
                    },
                    custom_size: Some(Vec2::new(tuning::CELL_SIZE - 8.0, tuning::CELL_SIZE - 8.0)),
                    ..default()
                },
                Transform::from_translation(pos.local_center().extend(0.0)),
            ));
        });

        if cell_locked(pos) {
            // Cobwebbed static item: merge target for the item unlock path.
            let (chain, tier) = lockout_item(pos);
            let radius = theme::tier_radius(tier);
            let static_item = commands
                .spawn((
                    Item { chain, tier },
                    pos,
                    Cobwebbed,
                    Mesh2d(meshes.get(chain.shape())),
                    MeshMaterial2d(materials.ghost_item(chain, tier)),
                    Transform::from_translation(pos.local_center().extend(1.0))
                        .with_scale(Vec3::new(radius, radius, 1.0)),
                ))
                .insert(ChildOf(root))
                .with_children(|cobweb| {
                    // A cross of thin bars reads as cobweb at shape fidelity.
                    for angle in [0.0, std::f32::consts::FRAC_PI_4] {
                        cobweb.spawn((
                            Sprite {
                                color: theme::COBWEB_LINE,
                                custom_size: Some(Vec2::new(tuning::CELL_SIZE * 0.92, 4.0)),
                                ..default()
                            },
                            Transform::from_rotation(Quat::from_rotation_z(angle))
                                .with_translation(Vec3::new(0.0, 0.0, 2.0)),
                        ));
                    }
                })
                .id();
            board.set(pos, Some(static_item));
        }
    }
}

/// Keep the camera projection and board position fitted to the window so the
/// 7x9 grid plus the HUD overlay always fit (portrait-first, resize-safe).
fn update_board_layout(
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut projection: Query<&mut Projection, With<Camera2d>>,
    mut root_transform: Query<&mut Transform, With<BoardRootMarker>>,
    mut layout: ResMut<BoardLayout>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    let Ok(mut projection) = projection.single_mut() else {
        return;
    };
    let scale = theme::camera_scale(window);
    if let Projection::Orthographic(ref mut ortho) = *projection {
        ortho.scale = scale;
    }
    // Shift the board down so it centers inside the non-HUD region.
    let center = Vec2::new(0.0, -(tuning::HUD_HEIGHT_FRACTION as f32) * scale);
    layout.center = center;
    if let Ok(mut transform) = root_transform.single_mut() {
        transform.translation.x = center.x;
        transform.translation.y = center.y;
    }
}
