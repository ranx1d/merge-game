//! HUD: energy bar, currencies, multiplier-mode toggle and the RV debug
//! stub button (spec §3.4 overlay chrome, §5.3 modes, §9.6 RV caps).

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::game::economy::{Coins, Gems, SeasonPoints, Toast};
use crate::game::energy::{Energy, RvEnergyRequested, RvState};
use crate::game::tuning::{self, MultiplierMode};
use crate::game::ui::UiNodes;
use crate::game::ui::effects::ComboText;

#[derive(Component)]
pub struct ModeButton;

#[derive(Component)]
pub struct RvButton;

pub fn spawn_hud(mut commands: Commands, mut nodes: ResMut<UiNodes>) {
    let hud_root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(tuning::HUD_HEIGHT_FRACTION as f32 * 100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(6.0)),
                row_gap: Val::Px(4.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.02, 0.04, 0.92)),
        ))
        .id();

    // Row 1: energy bar and currency readouts.
    let currency = commands
        .spawn((Node {
            height: Val::Px(30.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },))
        .id();
    let bar_bg = commands
        .spawn((
            Node {
                width: Val::Percent(28.0),
                height: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::linear_rgb(0.08, 0.09, 0.13)),
        ))
        .id();
    let fill = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::hsl(145.0, 0.6, 0.5)),
        ))
        .id();
    commands.entity(fill).insert(ChildOf(bar_bg));
    let energy_text = spawn_text(&mut commands, "", 16.0);
    let coins_text = spawn_text(&mut commands, "", 16.0);
    let gems_text = spawn_text(&mut commands, "", 16.0);
    let season_text = spawn_text(&mut commands, "", 14.0);
    for child in [bar_bg, energy_text, coins_text, gems_text, season_text] {
        commands.entity(child).insert(ChildOf(currency));
    }

    // Row 2: multiplier mode and the RV energy stub.
    let controls = commands
        .spawn((Node {
            height: Val::Px(34.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },))
        .id();
    let mode = commands
        .spawn((
            Button,
            Hovered::default(),
            ModeButton,
            Node {
                width: Val::Px(60.0),
                height: Val::Px(30.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::linear_rgb(0.15, 0.17, 0.24)),
        ))
        .id();
    let mode_label = spawn_text(&mut commands, "x1", 16.0);
    commands.entity(mode_label).insert(ChildOf(mode));
    let rv = commands
        .spawn((
            Button,
            Hovered::default(),
            RvButton,
            Node {
                width: Val::Px(130.0),
                height: Val::Px(30.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::linear_rgb(0.15, 0.17, 0.24)),
        ))
        .id();
    let rv_label = spawn_text(&mut commands, "", 14.0);
    commands.entity(rv_label).insert(ChildOf(rv));
    commands.entity(mode).insert(ChildOf(controls));
    commands.entity(rv).insert(ChildOf(controls));

    // Row 3: the order dock (cards spawned by orders_dock::sync_dock).
    let dock = commands
        .spawn((Node {
            flex_grow: 1.0,
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(4.0),
            ..default()
        },))
        .id();

    for child in [currency, controls, dock] {
        commands.entity(child).insert(ChildOf(hud_root));
    }

    // Toast stack, just below the HUD.
    let toast_root = commands
        .spawn((Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(25.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        },))
        .id();

    // Full-screen dialog layer (transparent when empty).
    let dialog_root = commands
        .spawn((Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            ..default()
        },))
        .id();

    // Combo popup label (spec §8.3).
    let combo_text = commands
        .spawn((
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(40.0),
                ..default()
            },
            TextColor(Color::NONE),
            TextLayout::justify(Justify::Center),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(28.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                ..default()
            },
            ComboText { t: 0.0 },
        ))
        .id();

    nodes.energy_fill = Some(fill);
    nodes.energy_text = Some(energy_text);
    nodes.coins_text = Some(coins_text);
    nodes.gems_text = Some(gems_text);
    nodes.season_text = Some(season_text);
    nodes.mode_label = Some(mode_label);
    nodes.rv_label = Some(rv_label);
    nodes.dock_row = Some(dock);
    nodes.toast_root = Some(toast_root);
    nodes.dialog_root = Some(dialog_root);
    nodes.combo_text = Some(combo_text);
}

fn spawn_text(commands: &mut Commands, content: &str, size: f32) -> Entity {
    commands
        .spawn((
            Text::new(content),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(Color::linear_rgb(0.9, 0.91, 0.95)),
        ))
        .id()
}

#[allow(clippy::too_many_arguments)]
pub fn sync_hud(
    energy: Res<Energy>,
    coins: Res<Coins>,
    gems: Res<Gems>,
    season: Res<SeasonPoints>,
    mode: Res<MultiplierMode>,
    rv: Res<RvState>,
    nodes: Res<UiNodes>,
    mut node_query: Query<&mut Node>,
    mut text_query: Query<&mut Text>,
) {
    let percent = (energy.current / tuning::ENERGY_TANK * 100.0).clamp(0.0, 100.0);
    if let Some(entity) = nodes.energy_fill
        && let Ok(mut node) = node_query.get_mut(entity)
    {
        node.width = Val::Percent(percent);
    }
    set_text(
        &nodes.energy_text,
        &mut text_query,
        format!(
            "{}/{}",
            energy.current.round() as i32,
            tuning::ENERGY_TANK as i32
        ),
    );
    set_text(
        &nodes.coins_text,
        &mut text_query,
        format!("Coins {}", coins.0),
    );
    set_text(
        &nodes.gems_text,
        &mut text_query,
        format!("Gems {}", gems.0),
    );
    set_text(
        &nodes.season_text,
        &mut text_query,
        format!("Season {}", season.0),
    );
    set_text(&nodes.mode_label, &mut text_query, mode.label().to_string());
    let left = tuning::RV_ENERGY_DAILY_CAP.saturating_sub(rv.energy_used);
    set_text(
        &nodes.rv_label,
        &mut text_query,
        format!("RV +{} ({left})", tuning::RV_ENERGY_GRANT as i32),
    );
}

fn set_text(entity: &Option<Entity>, query: &mut Query<&mut Text>, content: String) {
    if let Some(entity) = entity
        && let Ok(mut text) = query.get_mut(*entity)
    {
        *text = Text::new(content);
    }
}

/// Cycle the tap-energy multiplier (spec §5.3). Modes are milestone-gated
/// (M3/M5) in the full design; the core-loop build exposes them for tuning.
pub fn mode_button_activated(
    activate: On<Activate>,
    buttons: Query<(), With<ModeButton>>,
    mut mode: ResMut<MultiplierMode>,
    mut toasts: MessageWriter<Toast>,
) {
    if !buttons.contains(activate.entity) {
        return;
    }
    *mode = mode.next();
    toasts.write(Toast::new(format!("Multiplier mode {}", mode.label())));
}

/// Rewarded-video energy top-up stub (spec §9.6): instant grant, capped at
/// 4/day; a real ad SDK slots in behind the same event.
pub fn rv_button_activated(
    activate: On<Activate>,
    buttons: Query<(), With<RvButton>>,
    mut requests: MessageWriter<RvEnergyRequested>,
) {
    if buttons.contains(activate.entity) {
        requests.write(RvEnergyRequested);
    }
}
