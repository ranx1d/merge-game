//! Modal choice points: the energy refill offer (spec §9.3, §13.3) and the
//! generator wake dialog with cooldown skips and RV cuts (spec §5.1, §9.4,
//! §9.6). These are the only interruptions, and they never destroy player
//! property (§1.1 pillar 4).

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::game::economy::{Gems, Toast};
use crate::game::energy::{
    DialogKind, OpenDialog, RefillRequested, RefillState, RvEnergyRequested, RvState,
};
use crate::game::generators::Generator;
use crate::game::tuning;
use crate::game::ui::UiNodes;

/// The currently open dialog's root entity, if any. While set, board input is
/// suspended (drag checks this resource).
#[derive(Resource, Default)]
pub struct ActiveDialog(pub Option<Entity>);

/// What a dialog button does when activated.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    RefillNow,
    RvEnergy,
    SkipCooldown(Entity),
    RvCooldown(Entity),
    Close,
}

#[derive(Component)]
pub struct DialogAction(pub Action);

/// Replace any open dialog with the newly requested one (last wins).
pub fn handle_open_dialog(
    mut events: MessageReader<OpenDialog>,
    mut active: ResMut<ActiveDialog>,
    nodes: Res<UiNodes>,
    mut commands: Commands,
    refill: Res<RefillState>,
    rv: Res<RvState>,
    gens: Query<&Generator>,
) {
    for OpenDialog(kind) in events.read() {
        if let Some(root) = active.0 {
            commands.entity(root).despawn();
        }
        let Some(dialog_root) = nodes.dialog_root else {
            continue;
        };

        let (title, info, buttons) = match kind {
            DialogKind::Refill => {
                let cost = tuning::refill_cost(refill.purchases);
                let rv_left = tuning::RV_ENERGY_DAILY_CAP.saturating_sub(rv.energy_used);
                (
                    "Out of energy".to_string(),
                    format!(
                        "Refill the tank for {cost} gems, or claim +{} energy.",
                        tuning::RV_ENERGY_GRANT as i32
                    ),
                    vec![
                        (format!("Refill ({cost} gems)"), Action::RefillNow),
                        (
                            format!("RV +{} ({rv_left} left)", tuning::RV_ENERGY_GRANT as i32),
                            Action::RvEnergy,
                        ),
                        ("Close".to_string(), Action::Close),
                    ],
                )
            }
            DialogKind::Wake { generator } => {
                let Ok(resting) = gens.get(*generator) else {
                    continue;
                };
                let (mins, cost) = match resting.cooldown.as_ref() {
                    Some(timer) => {
                        let secs = timer.remaining_secs();
                        let mins = (secs / 60.0).ceil().max(1.0) as u32;
                        // 1 gem per 2 remaining minutes (spec §9.4).
                        let cost = mins.div_ceil(2).max(1);
                        (mins, cost)
                    }
                    None => (0, 0),
                };
                let rv_left = tuning::RV_COOLDOWN_DAILY_CAP.saturating_sub(rv.cooldown_used);
                (
                    "Generator resting".to_string(),
                    format!("{mins} min of cooldown left. Skip it or cut 30 min."),
                    vec![
                        (
                            format!("Skip ({cost} gems)"),
                            Action::SkipCooldown(*generator),
                        ),
                        (
                            format!("RV -30 min ({rv_left} left)"),
                            Action::RvCooldown(*generator),
                        ),
                        ("Close".to_string(), Action::Close),
                    ],
                )
            }
        };

        let panel = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
            ))
            .with_children(|parent| {
                parent
                    .spawn((
                        Node {
                            width: Val::Px(460.0),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::all(Val::Px(20.0)),
                            row_gap: Val::Px(12.0),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::linear_rgb(0.12, 0.13, 0.18)),
                        BorderColor::all(Color::linear_rgb(0.35, 0.38, 0.45)),
                    ))
                    .with_children(|panel| {
                        panel.spawn((
                            Text::new(title),
                            TextFont {
                                font_size: FontSize::Px(24.0),
                                ..default()
                            },
                            TextColor(Color::linear_rgb(0.95, 0.95, 0.98)),
                        ));
                        panel.spawn((
                            Text::new(info),
                            TextFont {
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(Color::linear_rgb(0.75, 0.77, 0.83)),
                        ));
                        panel
                            .spawn((Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(10.0),
                                ..default()
                            },))
                            .with_children(|row| {
                                for (label, action) in buttons {
                                    row.spawn((
                                        Button,
                                        Hovered::default(),
                                        Node {
                                            padding: UiRect::all(Val::Px(10.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::linear_rgb(0.18, 0.20, 0.28)),
                                        DialogAction(action),
                                    ))
                                    .with_child((
                                        Text::new(label),
                                        TextFont {
                                            font_size: FontSize::Px(16.0),
                                            ..default()
                                        },
                                        TextColor(Color::linear_rgb(0.9, 0.91, 0.95)),
                                    ));
                                }
                            });
                    });
            })
            .id();
        commands.entity(panel).insert(ChildOf(dialog_root));
        active.0 = Some(panel);
    }
}

#[allow(clippy::too_many_arguments)]
/// Apply dialog button actions. Buying a refill or an RV goes through the
/// energy module so daily caps and the doubling curve stay in one place.
pub fn dialog_button_activated(
    activate: On<Activate>,
    actions: Query<&DialogAction>,
    mut gens: Query<&mut Generator>,
    mut gems: ResMut<Gems>,
    mut rv: ResMut<RvState>,
    mut toasts: MessageWriter<Toast>,
    mut refills: MessageWriter<RefillRequested>,
    mut rv_energy: MessageWriter<RvEnergyRequested>,
    mut active: ResMut<ActiveDialog>,
    mut commands: Commands,
) {
    let Ok(DialogAction(action)) = actions.get(activate.entity) else {
        return;
    };
    match action {
        Action::RefillNow => {
            refills.write(RefillRequested);
        }
        Action::RvEnergy => {
            rv_energy.write(RvEnergyRequested);
        }
        Action::SkipCooldown(generator) => {
            if let Ok(mut resting) = gens.get_mut(*generator)
                && let Some(timer) = resting.cooldown.as_ref()
            {
                let mins = (timer.remaining_secs() / 60.0).ceil().max(1.0) as u32;
                let cost = mins.div_ceil(2).max(1);
                if gems.0 >= cost {
                    gems.0 -= cost;
                    resting.cooldown = None;
                    toasts.write(Toast::new(format!("Cooldown skipped (-{cost} gems)")));
                } else {
                    toasts.write(Toast::new("Not enough gems"));
                }
            }
        }
        Action::RvCooldown(generator) => {
            if rv.cooldown_used >= tuning::RV_COOLDOWN_DAILY_CAP {
                toasts.write(Toast::new("Daily cap reached"));
            } else if let Ok(mut resting) = gens.get_mut(*generator)
                && let Some(timer) = resting.cooldown.as_mut()
            {
                rv.cooldown_used += 1;
                let cut = (timer.elapsed().as_secs_f32() + tuning::RV_COOLDOWN_CUT_SECS)
                    .min(timer.duration().as_secs_f32());
                timer.set_elapsed(std::time::Duration::from_secs_f32(cut));
                if timer.is_finished() {
                    resting.cooldown = None;
                }
                toasts.write(Toast::new("RV stub: -30 min cooldown"));
            }
        }
        Action::Close => {}
    }
    if let Some(root) = active.0.take() {
        commands.entity(root).despawn();
    }
}
