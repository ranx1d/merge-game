//! Theme data: chains, shapes and colors. Basic shapes only, zero assets
//! (spec §4.3: tiers must be readable without text - they grow in size and
//! luminance). A skin swap changes words and art only, never a number.

use bevy::prelude::*;
use bevy::shape::{Circle, RegularPolygon};

use crate::game::tuning;

/// Item chains. Two long primary ladders and one short, rarer secondary
/// ladder (spec §4.1). The dual-output generator is the only source of the
/// secondary chain (spec §5.1).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Chain {
    /// Primary chain A: amber circles.
    Amber,
    /// Primary chain B: azure squares.
    Azure,
    /// Secondary chain (ceiling ~T7): jade triangles.
    Jade,
}

impl Chain {
    pub const ALL: [Chain; 3] = [Chain::Amber, Chain::Azure, Chain::Jade];

    /// Launch ladder ceiling (spec §4.4: T15 primary, secondary ~T7).
    pub fn ceiling(self) -> u8 {
        match self {
            Chain::Amber | Chain::Azure => 15,
            Chain::Jade => 7,
        }
    }

    pub fn is_secondary(self) -> bool {
        self == Chain::Jade
    }

    /// Basic shape rendering this chain's items use.
    pub fn shape(self) -> Shape {
        match self {
            Chain::Amber => Shape::Circle,
            Chain::Azure => Shape::Square,
            Chain::Jade => Shape::Triangle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Chain::Amber => "Amber",
            Chain::Azure => "Azure",
            Chain::Jade => "Jade",
        }
    }
}

/// Basic shape per chain so chains stay distinguishable at a glance.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Circle,
    Square,
    Triangle,
    Hexagon,
    Diamond,
}

/// Unit meshes (radius 1); tier size comes from the entity transform scale.
#[derive(Resource)]
pub struct GameMeshes {
    pub circle: Handle<Mesh>,
    pub square: Handle<Mesh>,
    pub triangle: Handle<Mesh>,
    pub hexagon: Handle<Mesh>,
    pub diamond: Handle<Mesh>,
}

impl GameMeshes {
    pub fn from_assets(meshes: &mut Assets<Mesh>) -> Self {
        GameMeshes {
            circle: meshes.add(Circle::new(1.0)),
            square: meshes.add(RegularPolygon::new(1.0, 4)),
            triangle: meshes.add(RegularPolygon::new(1.0, 3)),
            hexagon: meshes.add(RegularPolygon::new(1.0, 6)),
            diamond: meshes.add(RegularPolygon::new(1.0, 4)),
        }
    }

    pub fn get(&self, shape: Shape) -> Handle<Mesh> {
        match shape {
            Shape::Circle => self.circle.clone(),
            // RegularPolygon(4) renders as a diamond; rotate the transform by
            // 45 degrees for an axis-aligned square.
            Shape::Square => self.square.clone(),
            Shape::Triangle => self.triangle.clone(),
            Shape::Hexagon => self.hexagon.clone(),
            Shape::Diamond => self.diamond.clone(),
        }
    }
}

/// One tinted material per (chain, tier) plus ghost variants for cobwebbed
/// static items. Precomputed once at startup.
#[derive(Resource, Default)]
pub struct GameMaterials {
    item: [Vec<Handle<ColorMaterial>>; 3],
    ghost_item: [Vec<Handle<ColorMaterial>>; 3],
}

fn chain_index(chain: Chain) -> usize {
    match chain {
        Chain::Amber => 0,
        Chain::Azure => 1,
        Chain::Jade => 2,
    }
}

impl GameMaterials {
    pub fn from_assets(materials: &mut Assets<ColorMaterial>) -> Self {
        let mut game = GameMaterials::default();
        for chain in Chain::ALL {
            let idx = chain_index(chain);
            game.item[idx] = (1..=chain.ceiling())
                .map(|tier| materials.add(ColorMaterial::from(tier_color(chain, tier))))
                .collect();
            game.ghost_item[idx] = (1..=chain.ceiling())
                .map(|tier| {
                    materials.add(ColorMaterial::from(tier_color(chain, tier).with_alpha(0.4)))
                })
                .collect();
        }
        game
    }

    pub fn item(&self, chain: Chain, tier: u8) -> Handle<ColorMaterial> {
        self.item[chain_index(chain)][tier as usize - 1].clone()
    }

    pub fn ghost_item(&self, chain: Chain, tier: u8) -> Handle<ColorMaterial> {
        self.ghost_item[chain_index(chain)][tier as usize - 1].clone()
    }
}

/// Base hue per chain (neutral vivid palette).
pub fn chain_base_color(chain: Chain) -> Color {
    match chain {
        Chain::Amber => Color::hsl(38.0, 0.90, 0.55),
        Chain::Azure => Color::hsl(215.0, 0.85, 0.60),
        Chain::Jade => Color::hsl(150.0, 0.70, 0.50),
    }
}

/// Tier color: base hue with rising luminance so a higher tier always reads
/// as "more" without any text (spec §4.3 value intuition rule).
pub fn tier_color(chain: Chain, tier: u8) -> Color {
    let base = Hsla::from(chain_base_color(chain));
    let t = (f32::from(tier) - 1.0) / 14.0;
    let lightness = base.lightness + (0.92 - base.lightness) * t * 0.85;
    Color::hsl(base.hue, base.saturation, lightness)
}

/// Tier radius: size grows with tier, clamped inside the cell.
pub fn tier_radius(tier: u8) -> f32 {
    16.0 + (f32::from(tier) - 1.0) * 2.0
}

/// Board backdrop and cell colors.
pub const BOARD_BACKDROP: Color = Color::linear_rgb(0.043, 0.051, 0.071);
pub const CELL_UNLOCKED: Color = Color::linear_rgb(0.13, 0.15, 0.20);
pub const CELL_LOCKED: Color = Color::linear_rgb(0.05, 0.06, 0.09);
pub const COBWEB_LINE: Color = Color::srgba(0.75, 0.75, 0.78, 0.55);

/// Generator identity colors (shape differs per kind as well).
pub fn generator_color(kind: &crate::game::generators::GenKind) -> Color {
    use crate::game::generators::GenKind;
    match kind {
        GenKind::ActiveEnergy => Color::hsl(35.0, 0.25, 0.75),
        GenKind::DualOutput => Color::hsl(275.0, 0.45, 0.70),
        GenKind::AutoProducer => Color::hsl(175.0, 0.45, 0.55),
        GenKind::Consumable => Color::hsl(320.0, 0.55, 0.70),
    }
}

/// How many world units of padding the board needs around it.
pub const BOARD_MARGIN: f32 = 40.0;

/// Camera half-height / half-width needed so board + HUD overlay fit.
pub fn camera_scale(window: &Window) -> f32 {
    let aspect = window.width() / window.height();
    let half_width = (tuning::GRID_COLS as f32 * tuning::CELL_SIZE) / 2.0 + BOARD_MARGIN;
    let half_height = (tuning::GRID_ROWS as f32 * tuning::CELL_SIZE) / 2.0 + BOARD_MARGIN;
    let by_height = half_height / (1.0 - tuning::HUD_HEIGHT_FRACTION as f32) / 2.0;
    let by_width = half_width / aspect;
    by_height.max(by_width)
}
