//! Feedback effects: merge pops, bounce-backs, generator shakes, toasts and
//! the combo popup (spec §6.1 bounce-back rule, §8.3, §11.2).

use bevy::prelude::*;

use crate::game::board::CellPos;
use crate::game::combo::ComboBump;
use crate::game::economy::Toast;
use crate::game::tuning;
use crate::game::ui::UiNodes;

/// Spawn pop: the new item blooms from 1.35x scale down to 1.0 (spec §11.4).
#[derive(Component)]
pub struct PopAnim {
    pub base: Vec3,
    pub t: f32,
}

/// Invalid drops bounce back to the origin cell, never consuming the item
/// (spec §6.1/§6.3).
#[derive(Component)]
pub struct BounceBack {
    pub target: Vec2,
}

impl BounceBack {
    pub fn to(cell: CellPos) -> Self {
        BounceBack {
            target: cell.local_center(),
        }
    }
}

/// Rejected-tap shake (board full, §6.4).
#[derive(Component, Default)]
pub struct ShakeAnim {
    pub base: Option<Vec3>,
    pub t: f32,
}

/// Lifetime marker for floating toast lines.
#[derive(Component)]
pub struct ToastText {
    pub t: f32,
}

/// The combo popup label.
#[derive(Component)]
pub struct ComboText {
    pub t: f32,
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                pop_anims,
                bounce_backs,
                shake_anims,
                display_toasts,
                toast_fades,
                combo_popups,
                combo_fades,
            ),
        );
    }
}

fn pop_anims(
    time: Res<Time>,
    mut anims: Query<(Entity, &mut Transform, &mut PopAnim)>,
    mut commands: Commands,
) {
    for (entity, mut transform, mut anim) in &mut anims {
        anim.t = (anim.t + time.delta_secs() / 0.18).min(1.0);
        let factor = 1.35 - 0.35 * anim.t;
        transform.scale = anim.base * factor;
        if anim.t >= 1.0 {
            transform.scale = anim.base;
            commands.entity(entity).remove::<PopAnim>();
        }
    }
}

fn bounce_backs(
    time: Res<Time>,
    mut items: Query<(Entity, &mut Transform, &BounceBack)>,
    mut commands: Commands,
) {
    for (entity, mut transform, bounce) in &mut items {
        let delta = bounce.target - transform.translation.xy();
        if delta.length() < 2.0 {
            transform.translation = bounce.target.extend(2.0);
            commands.entity(entity).remove::<BounceBack>();
        } else {
            let step = (delta * time.delta_secs() * 14.0).min(delta);
            transform.translation += step.extend(0.0);
            transform.translation.z = (transform.translation.z - 4.0).max(2.0);
        }
    }
}

fn shake_anims(
    time: Res<Time>,
    mut anims: Query<(Entity, &mut Transform, &mut ShakeAnim)>,
    mut commands: Commands,
) {
    for (entity, mut transform, mut anim) in &mut anims {
        let base = *anim.base.get_or_insert(transform.translation);
        anim.t += time.delta_secs() / 0.3;
        if anim.t >= 1.0 {
            transform.translation = base;
            commands.entity(entity).remove::<ShakeAnim>();
        } else {
            let amplitude = 6.0 * (1.0 - anim.t);
            transform.translation = base + Vec3::new(amplitude * (anim.t * 40.0).sin(), 0.0, 0.0);
        }
    }
}

fn display_toasts(mut events: MessageReader<Toast>, nodes: Res<UiNodes>, mut commands: Commands) {
    let Some(root) = nodes.toast_root else {
        return;
    };
    for toast in events.read() {
        let entity = commands
            .spawn((
                Text::new(toast.0.clone()),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::linear_rgb(0.92, 0.93, 0.97)),
                ToastText { t: 1.8 },
            ))
            .id();
        commands.entity(entity).insert(ChildOf(root));
    }
}

fn toast_fades(
    time: Res<Time>,
    mut toasts: Query<(Entity, &mut TextColor, &mut ToastText)>,
    mut commands: Commands,
) {
    for (entity, mut color, mut toast) in &mut toasts {
        toast.t -= time.delta_secs();
        let alpha = (toast.t / 1.8).clamp(0.0, 1.0);
        color.0 = Color::linear_rgb(0.92, 0.93, 0.97).with_alpha(alpha);
        if toast.t <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn combo_popups(
    mut events: MessageReader<ComboBump>,
    nodes: Res<UiNodes>,
    mut labels: Query<(&mut Text, &mut ComboText)>,
) {
    let Some(count) = events.read().map(|bump| bump.count).max() else {
        return;
    };
    let Some(entity) = nodes.combo_text else {
        return;
    };
    if let Ok((mut text, mut label)) = labels.get_mut(entity) {
        *text = Text::new(format!("Combo x{count}"));
        label.t = 0.7;
    }
    let _ = tuning::COMBO_WINDOW_SECS;
}

fn combo_fades(time: Res<Time>, mut labels: Query<(&mut TextColor, &mut ComboText)>) {
    for (mut color, mut label) in &mut labels {
        label.t -= time.delta_secs();
        let alpha = (label.t / 0.7).clamp(0.0, 1.0);
        color.0 = Color::WHITE.with_alpha(alpha);
    }
}
