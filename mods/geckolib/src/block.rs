//! Draws blocks: `GeoBlockRenderer`.
use crate::client;
use crate::instances::{Animatable, Instance, Sort};
use crate::manager::Manager;
use crate::pose::Matrix;
use crate::render::{self, Kind, Renderer};
use crate::render_state::{DataTicket, tickets};
use mod_api::{BlockEntityDrawContext, BlockEntitySubmitEvent, BlockState, BlockStates, ClientHost, HostBlockStates, ItemDisplayContext};
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

/// Where a block's front is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    #[default]
    North,
    South,
    West,
    East,
    Up,
    Down,
}

/// `GeoBlockRenderer.DIRECTION_FACING`.
pub const DIRECTION_FACING: DataTicket<Facing> = DataTicket::new("geoblockrenderer_direction_facing");

impl Facing {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "north" => Self::North,
            "south" => Self::South,
            "west" => Self::West,
            "east" => Self::East,
            "up" => Self::Up,
            "down" => Self::Down,
            _ => return None,
        })
    }
    /// `getBlockStateDirection`: the first of these properties that the block has.
    pub fn of(state: BlockState, states: &BlockStates) -> Self {
        let property = |name: &&str| Self::parse(state.property(states, name).ok()??);
        ["facing", "vertical_direction"].iter().find_map(property).unwrap_or_default()
    }
    pub(crate) fn turn(self, place: &mut Matrix) {
        match self {
            Self::North => {}
            Self::South => place.rotate_zyx([0.0, PI, 0.0]),
            Self::West => place.rotate_zyx([0.0, FRAC_PI_2, 0.0]),
            Self::East => place.rotate_zyx([0.0, -FRAC_PI_2, 0.0]),
            Self::Up => place.rotate_zyx([FRAC_PI_2, 0.0, 0.0]),
            Self::Down => place.rotate_zyx([-FRAC_PI_2, 0.0, 0.0]),
        }
    }
}

/// `BlockPos.hashCode`: how an animation knows this block from the others.
pub fn instance_id([x, y, z]: [i32; 3]) -> i64 {
    y.wrapping_add(z.wrapping_mul(31)).wrapping_mul(31).wrapping_add(x).into()
}

/// Draws all blocks with one type of block entity.
pub struct Blocks<R: Renderer> {
    renderer: R,
    animatable: Arc<Animatable>,
}

impl<R: Renderer> Blocks<R> {
    /// `kind` is the block entity type. Make it at the start of the game, so that a message of the server finds it.
    pub fn new(kind: &str, renderer: R, animatable: Animatable) -> Self {
        Self { renderer, animatable: animatable.register(Sort::Block, kind) }
    }
    /// Call it from `block_entity_submit`.
    pub fn draw(&self, host: &dyn ClientHost, subject: &R::Of, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some(level) = host.client_session().client_level() else { return };
        let Some(block) = host.block_entity_identity(level, event.pos) else { return };
        self.animatable.with(&Instance::Block(block), ItemDisplayContext::None, |manager| {
            draw(&self.renderer, subject, manager, host, event.pos, event.state, event.draw);
        });
    }
}

/// Draws a block. Call it from `block_entity_submit`, with a `Manager` that's kept for as long as the block entity is there.
pub fn draw<R: Renderer + ?Sized>(
    renderer: &R,
    subject: &R::Of,
    manager: &mut Manager,
    host: &dyn ClientHost,
    pos: [i32; 3],
    block: BlockState,
    draw: &mut dyn BlockEntityDrawContext,
) {
    let mut state = client::state(draw);
    state.instance_id = instance_id(pos);
    let facing = Facing::of(block, &host.block_states());
    state.set(&tickets::PACKED_LIGHT, draw.light());
    state.set(&tickets::PACKED_OVERLAY, crate::faces::NO_OVERLAY);
    state.set(&tickets::IS_MOVING, false);
    state.set(&tickets::POSITION, pos.map(|v| f64::from(v) + 0.5));
    state.set(&DIRECTION_FACING, facing);
    render::render(renderer, subject, manager, state, Kind::Block(facing), draw);
}
