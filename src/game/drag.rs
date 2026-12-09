//! Pointer/touch interaction: tap vs drag threshold (spec §6.3), drag &
//! drop with bounce-back, first-pointer-owns rule (§6.4), and interrupted
//! drags cancelling back to the origin cell (§13.4).

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::game::board::{BoardLayout, CellPos};
use crate::game::generators::{Generator, GeneratorTapped};
use crate::game::items::{Cobwebbed, Item};
use crate::game::merge::DropAttempted;
use crate::game::tuning;
use crate::game::ui::dialogs::ActiveDialog;
use crate::game::ui::effects::BounceBack;

pub struct DragPlugin;

impl Plugin for DragPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DragState>().add_systems(
            Update,
            (pointer_press, pointer_follow, pointer_release).chain(),
        );
    }
}

#[derive(Resource, Default)]
struct DragState {
    press: Option<Press>,
}

struct Press {
    world: Vec2,
    time: f32,
    cell: CellPos,
    /// Some when the press picked up an active (draggable) item.
    dragged: Option<Entity>,
}

fn pointer_just_pressed(mouse: &ButtonInput<MouseButton>, touches: &Touches) -> bool {
    mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed()
}

fn pointer_just_released(mouse: &ButtonInput<MouseButton>, touches: &Touches) -> bool {
    mouse.just_released(MouseButton::Left)
        || touches.any_just_released()
        || touches.any_just_canceled()
}

/// Screen position of the active pointer (mouse first, else first touch).
fn pointer_position(window: &Window, touches: &Touches) -> Option<Vec2> {
    window
        .cursor_position()
        .or_else(|| touches.iter().next().map(|t| t.position()))
}

#[allow(clippy::too_many_arguments)]
fn on_press(
    state: &mut DragState,
    active_dialog: &ActiveDialog,
    mouse: &ButtonInput<MouseButton>,
    touches: &Touches,
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
    layout: &BoardLayout,
    board: &crate::game::board::BoardMap,
    items: &Query<Entity, (With<Item>, Without<Cobwebbed>)>,
    now: f32,
) {
    if active_dialog.0.is_some() || state.press.is_some() {
        return; // a dialog owns the input / first pointer owns the gesture (§6.4)
    }
    if !pointer_just_pressed(mouse, touches) {
        return;
    }
    let Some(viewport) = pointer_position(window, touches) else {
        return;
    };
    let Ok(world) = camera.viewport_to_world_2d(camera_transform, viewport) else {
        return;
    };
    let Some(cell) = CellPos::from_local(layout.world_to_local(world)) else {
        return;
    };
    let dragged = board.get(cell).filter(|e| items.contains(*e));
    state.press = Some(Press {
        world,
        time: now,
        cell,
        dragged,
    });
}

#[allow(clippy::too_many_arguments)]
fn pointer_press(
    mut state: ResMut<DragState>,
    active_dialog: Res<ActiveDialog>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    layout: Res<BoardLayout>,
    board: Res<crate::game::board::BoardMap>,
    items: Query<Entity, (With<Item>, Without<Cobwebbed>)>,
    time: Res<Time>,
) {
    let Ok(window) = window.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    on_press(
        &mut state,
        &active_dialog,
        &mouse,
        &touches,
        window,
        camera,
        camera_transform,
        &layout,
        &board,
        &items,
        time.elapsed_secs(),
    );
}

fn pointer_follow(
    state: Res<DragState>,
    window: Query<&Window, With<PrimaryWindow>>,
    touches: Res<Touches>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    layout: Res<BoardLayout>,
    mut transforms: Query<&mut Transform, With<Item>>,
) {
    let Some(press) = state.press.as_ref() else {
        return;
    };
    let Some(dragged) = press.dragged else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    let Some(viewport) = pointer_position(window, &touches) else {
        return;
    };
    let Ok(world) = camera.viewport_to_world_2d(camera_transform, viewport) else {
        return;
    };
    if let Ok(mut transform) = transforms.get_mut(dragged) {
        transform.translation = layout.world_to_local(world).extend(10.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn pointer_release(
    mut state: ResMut<DragState>,
    active_dialog: Res<ActiveDialog>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    layout: Res<BoardLayout>,
    board: Res<crate::game::board::BoardMap>,
    items: Query<(Entity, &Item), Without<Cobwebbed>>,
    generators: Query<(), With<Generator>>,
    mut commands: Commands,
    mut drops: MessageWriter<DropAttempted>,
    mut taps: MessageWriter<GeneratorTapped>,
    mut toasts: MessageWriter<crate::game::economy::Toast>,
    time: Res<Time>,
) {
    let Some(press) = state.press.take() else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };

    // A dialog opened mid-gesture: cancel, return the item (§6.4 / §13.4).
    if active_dialog.0.is_some() {
        if let Some(dragged) = press.dragged {
            commands.entity(dragged).insert(BounceBack::to(press.cell));
        }
        return;
    }

    if !pointer_just_released(&mouse, &touches) {
        // The pointer is still down; restore the press.
        state.press = Some(press);
        return;
    }

    let position = pointer_position(window, &touches);
    let Some(world) =
        position.and_then(|viewport| camera.viewport_to_world_2d(camera_transform, viewport).ok())
    else {
        // Pointer lost (interrupted drag): cancel back to origin (§13.4).
        if let Some(dragged) = press.dragged {
            commands.entity(dragged).insert(BounceBack::to(press.cell));
        }
        return;
    };

    let now = time.elapsed_secs();
    let distance = world.distance(press.world);
    let duration = now - press.time;
    // Tap vs drag threshold (spec §6.3).
    let is_tap =
        distance <= tuning::TAP_DRAG_THRESHOLD_PX && duration <= tuning::TAP_DRAG_WINDOW_SECS;

    if let Some(dragged) = press.dragged {
        if is_tap {
            // Tapping an active item gives gentle info feedback (board is the UI).
            if let Ok((_, item)) = items.get(dragged) {
                toasts.write(crate::game::economy::Toast::new(format!(
                    "{} T{}",
                    item.chain.label(),
                    item.tier
                )));
            }
            commands.entity(dragged).insert(BounceBack::to(press.cell));
        } else {
            match CellPos::from_local(layout.world_to_local(world)) {
                Some(target) => {
                    drops.write(DropAttempted { dragged, target });
                }
                None => {
                    commands.entity(dragged).insert(BounceBack::to(press.cell));
                }
            }
        }
    } else if is_tap
        && let Some(occupant) = board.get(press.cell)
        && generators.contains(occupant)
    {
        // A quick tap on a generator cell charges it (spec §5.1).
        taps.write(GeneratorTapped(occupant));
    }
}
