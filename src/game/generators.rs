//! Generators: the four types of spec §5.1, charge batches, cooldowns and
//! production economics (drop-tier shifting §5.2, multiplier modes §5.3).

use bevy::prelude::*;
use rand::Rng;

use crate::game::DemonstratedMax;
use crate::game::board::{BoardLayout, BoardMap, CellPos};
use crate::game::economy::Toast;
use crate::game::energy::{DialogKind, Energy, OpenDialog};
use crate::game::items::spawn_item;
use crate::game::theme::{self, Chain, GameMaterials, GameMeshes, Shape};
use crate::game::tuning::{self, MultiplierMode};
use crate::game::ui::effects::ShakeAnim;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GenKind {
    /// Tapped, costs energy, spawns the primary chain at its drop tier.
    ActiveEnergy,
    /// Tapped, costs energy: primary chain at 90%, secondary at 10%.
    DualOutput,
    /// Free, spawns on an ambient timer into an adjacent empty cell.
    AutoProducer,
    /// Tapped, costs energy; a fixed tap count, then dissolves.
    Consumable,
}

#[derive(Component)]
pub struct Generator {
    pub kind: GenKind,
    /// Primary output chain.
    pub chain: Chain,
    /// Secondary byproduct chain (dual-output only).
    pub secondary: Option<Chain>,
    pub drop_tier: u8,
    /// Taps left before a cooldown (None = never cools down).
    pub charges_left: Option<u32>,
    pub cooldown: Option<Timer>,
    pub auto_timer: Option<Timer>,
    pub last_tap: f32,
}

/// Visual handles so sleeping generators can be dimmed live.
#[derive(Component)]
pub struct GeneratorVisual {
    pub bar: Entity,
    pub material: Handle<ColorMaterial>,
    pub base_color: Color,
}

#[derive(Component)]
pub struct CooldownBar;

#[derive(Message)]
pub struct GeneratorTapped(pub Entity);

pub struct GeneratorsPlugin;

impl Plugin for GeneratorsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<GeneratorTapped>().add_systems(
            Update,
            (
                on_generator_tapped,
                auto_producers_tick,
                generator_timers_and_visuals,
            ),
        );
    }
}

/// Spawn a generator entity and register it in the board map.
#[allow(clippy::too_many_arguments)]
pub fn spawn_generator(
    commands: &mut Commands,
    meshes: &GameMeshes,
    material_assets: &mut Assets<ColorMaterial>,
    layout: &BoardLayout,
    board: &mut BoardMap,
    pos: CellPos,
    kind: GenKind,
) -> Entity {
    let color = theme::generator_color(&kind);
    let (shape, size, rotation) = match kind {
        GenKind::ActiveEnergy => (Shape::Hexagon, 36.0, 0.0),
        GenKind::DualOutput => (Shape::Square, 38.0, std::f32::consts::FRAC_PI_4),
        GenKind::AutoProducer => (Shape::Hexagon, 28.0, 0.0),
        GenKind::Consumable => (Shape::Diamond, 30.0, 0.0),
    };
    let material = material_assets.add(ColorMaterial::from(color));
    let (chain, secondary, drop_tier, charges, auto_timer) = match kind {
        GenKind::ActiveEnergy => (Chain::Amber, None, 1, Some(tuning::CHARGE_BATCH_TAPS), None),
        GenKind::DualOutput => (
            Chain::Azure,
            Some(Chain::Jade),
            1,
            Some(tuning::CHARGE_BATCH_TAPS),
            None,
        ),
        GenKind::AutoProducer => (
            Chain::Amber,
            None,
            1,
            None,
            Some(Timer::from_seconds(
                tuning::AUTO_PRODUCER_INTERVAL_SECS,
                TimerMode::Repeating,
            )),
        ),
        GenKind::Consumable => (Chain::Jade, None, 3, Some(tuning::CONSUMABLE_TAPS), None),
    };
    let mut transform = Transform::from_translation(pos.local_center().extend(2.0));
    transform.scale = Vec3::new(size, size, 1.0);
    transform.rotate_z(rotation);

    let entity = commands
        .spawn((
            Generator {
                kind,
                chain,
                secondary,
                drop_tier,
                charges_left: charges,
                cooldown: None,
                auto_timer,
                last_tap: -10.0,
            },
            pos,
            Mesh2d(meshes.get(shape)),
            MeshMaterial2d(material.clone()),
            transform,
        ))
        .insert(ChildOf(layout.root))
        .id();

    // Cooldown progress bar above the generator.
    let bar = commands
        .spawn((
            CooldownBar,
            Sprite {
                color: Color::srgb(1.0, 0.8, 0.3),
                custom_size: Some(Vec2::new(64.0, 6.0)),
                ..default()
            },
            Transform::from_xyz(0.0, 40.0, 3.0),
        ))
        .id();
    commands.entity(bar).insert(ChildOf(entity));

    // Inner accent shape for the dual-output generator (distinct silhouette).
    if kind == GenKind::DualOutput {
        let inner = commands
            .spawn((
                Mesh2d(meshes.get(Shape::Diamond)),
                MeshMaterial2d(
                    material_assets.add(ColorMaterial::from(theme::chain_base_color(Chain::Jade))),
                ),
                Transform::from_xyz(0.0, 0.0, 1.0).with_scale(Vec3::new(14.0, 14.0, 1.0)),
            ))
            .id();
        commands.entity(inner).insert(ChildOf(entity));
    }

    commands.entity(entity).insert(GeneratorVisual {
        bar,
        material,
        base_color: color,
    });
    board.set(pos, Some(entity));
    entity
}

#[allow(clippy::too_many_arguments)]
/// Resolve a generator tap: debounce, cooldown, energy, board space and then
/// spawn (spec §5.1, hard fairness rules §6.4, edge cases §13.2-13.3).
fn on_generator_tapped(
    mut events: MessageReader<GeneratorTapped>,
    time: Res<Time>,
    mut gens: Query<(Entity, &mut Generator, &CellPos)>,
    mut board: ResMut<BoardMap>,
    mut energy: ResMut<Energy>,
    mode: Res<MultiplierMode>,
    meshes: Res<GameMeshes>,
    materials: Res<GameMaterials>,
    layout: Res<BoardLayout>,
    mut commands: Commands,
    mut dialogs: MessageWriter<OpenDialog>,
    mut toasts: MessageWriter<Toast>,
    mut max: ResMut<DemonstratedMax>,
) {
    for GeneratorTapped(entity) in events.read() {
        let Ok((_, mut generator, pos)) = gens.get_mut(*entity) else {
            continue;
        };
        let now = time.elapsed_secs();
        // Generator tap debounce, 250 ms (spec §6.3).
        if now - generator.last_tap < tuning::GENERATOR_DEBOUNCE_SECS {
            continue;
        }
        generator.last_tap = now;

        // A tap on a sleeping generator opens the wake dialog and never
        // consumes energy (spec §5.1, §6.4).
        if generator
            .cooldown
            .as_ref()
            .is_some_and(|t| !t.is_finished())
        {
            dialogs.write(OpenDialog(DialogKind::Wake { generator: *entity }));
            continue;
        }

        // Empty tank: refill offer, no partial spawn (spec §13.3).
        let cost = mode.energy_cost();
        if energy.current < cost {
            dialogs.write(OpenDialog(DialogKind::Refill));
            continue;
        }

        // No charge without delivery: reject taps with a full board (spec §6.4).
        let Some(target) = board.nearest_free(*pos) else {
            commands.entity(*entity).insert(ShakeAnim::default());
            toasts.write(Toast::new("Board full!"));
            continue;
        };

        energy.current -= cost;

        // Dual-output split: 90% primary / 10% secondary (spec §5.1).
        let chain = match (generator.kind, generator.secondary) {
            (GenKind::DualOutput, Some(secondary)) => {
                if rand::rng().random_bool(tuning::DUAL_OUTPUT_PRIMARY_CHANCE) {
                    generator.chain
                } else {
                    secondary
                }
            }
            _ => generator.chain,
        };
        // Mode-adjusted spawn tier (spec §5.3), clamped to the chain ceiling.
        let tier = (generator.drop_tier + mode.tier_shift()).min(chain.ceiling());
        let item = spawn_item(
            &mut commands,
            &meshes,
            &materials,
            &layout,
            target,
            chain,
            tier,
        );
        board.set(target, Some(item));
        max.0 = max.0.max(tier);

        // Charge accounting: batches then cooldown, consumables dissolve.
        let batch_done = generator.charges_left.as_mut().is_some_and(|charges| {
            *charges = charges.saturating_sub(1);
            *charges == 0
        });
        if batch_done {
            if generator.kind == GenKind::Consumable {
                board.set(*pos, None);
                commands.entity(*entity).despawn();
                toasts.write(Toast::new("Consumable generator used up"));
            } else {
                generator.charges_left = Some(tuning::CHARGE_BATCH_TAPS);
                generator.cooldown = Some(Timer::from_seconds(
                    tuning::GENERATOR_COOLDOWN_SECS,
                    TimerMode::Once,
                ));
                toasts.write(Toast::new("Generator resting (cooldown)"));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Passive auto-producers spawn into an adjacent empty cell on an ambient
/// timer, silently skipping when blocked (spec §5.1).
fn auto_producers_tick(
    time: Res<Time>,
    mut gens: Query<(&mut Generator, &CellPos)>,
    meshes: Res<GameMeshes>,
    materials: Res<GameMaterials>,
    layout: Res<BoardLayout>,
    mut board: ResMut<BoardMap>,
    mut commands: Commands,
    mut max: ResMut<DemonstratedMax>,
) {
    for (mut generator, pos) in &mut gens {
        if generator.kind != GenKind::AutoProducer {
            continue;
        }
        let Some(timer) = generator.auto_timer.as_mut() else {
            continue;
        };
        timer.tick(time.delta());
        if !timer.just_finished() {
            continue;
        }
        if let Some(target) = board.adjacent_free(*pos) {
            let item = spawn_item(
                &mut commands,
                &meshes,
                &materials,
                &layout,
                target,
                generator.chain,
                generator.drop_tier,
            );
            board.set(target, Some(item));
            max.0 = max.0.max(generator.drop_tier);
        }
    }
}

/// Tick cooldowns and drive generator visuals (dim while sleeping, cooldown
/// bar shows the remaining fraction).
fn generator_timers_and_visuals(
    time: Res<Time>,
    mut gens: Query<(&mut Generator, &GeneratorVisual)>,
    mut bars: Query<&mut Transform, With<CooldownBar>>,
    mut material_assets: ResMut<Assets<ColorMaterial>>,
) {
    for (mut generator, visual) in &mut gens {
        if let Some(timer) = generator.cooldown.as_mut() {
            timer.tick(time.delta());
            if timer.is_finished() {
                generator.cooldown = None;
            }
        }
        let sleeping = generator
            .cooldown
            .as_ref()
            .is_some_and(|t| !t.is_finished());
        if let Some(mut material) = material_assets.get_mut(&visual.material) {
            material.color = if sleeping {
                visual.base_color.with_alpha(0.35)
            } else {
                visual.base_color
            };
        }
        if let Ok(mut bar) = bars.get_mut(visual.bar) {
            if let Some(timer) = generator.cooldown.as_ref() {
                let fraction =
                    (timer.remaining_secs() / timer.duration().as_secs_f32()).clamp(0.0, 1.0);
                bar.scale.x = fraction.max(0.0001);
                bar.translation.z = 3.0;
            } else {
                bar.scale.x = 0.0001;
            }
        }
    }
}
