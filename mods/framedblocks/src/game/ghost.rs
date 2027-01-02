// Asks the game how a block would stand that a click would put down, without putting it down: `crate::game::remote::fnr_framedblocks_ghost`.
// What is done here for `mod_framedblocks::ghost` is what `remote_can_place_body` does before a click on another computer's world.
use ::horizon_core::geometry::Direction;
use ::horizon_core::position::BlockPos;
use ::horizon_world::level::{LevelAccess, PlaceContext, PlaceOutcome, PlacementSource, Ticks};
use ::mod_framedblocks::{ghost, outline};

use super::*;
use crate::game::api_values::{TryIntoApi, TryIntoEngine};

pub(in crate::game) fn look(game: &mut Game<'_>) {
    outline::high_contrast(game.settings.file.bool("highContrastBlockOutline"));
    if let Some((pos, state)) = outline::plain()
        && let Ok(state) = state.try_into_engine(&())
    {
        outline::plain_lines(&edges(game, pos, state));
    }
    if let Some(hit) = game.pick()
        && let Some(stack) = ghost::tries(hit.pos, hit.face, hit.point)
    {
        ghost::tried(stands(game, &hit, &stack));
    }
    let free = ghost::checks();
    if !free.is_empty() {
        let all = free.into_iter().map(|([x, y, z], state)| Some((BlockPos::new(x, y, z), state.try_into_engine(&()).ok()?)));
        let all: Option<Vec<_>> = all.collect();
        let free = all.is_some_and(|all| game.with_level(|_, level, _| all.iter().all(|(pos, state)| level.is_unobstructed(*pos, *state))));
        ghost::checked(free);
    }
}

/// The cracks in the pole of a banner that is being broken: the game only cracks what stands still.
pub(in crate::game) fn cracks(game: &Game<'_>, camera: ::glam::DVec3, out: &mut Vec<::horizon_client::mesher::Vertex>) {
    for (pos, stage) in game.cracks(camera) {
        let state = game.world.block(pos[0], pos[1], pos[2]);
        let Some(pole) = state.try_into_api().ok().and_then(::mod_framedblocks::banner::pole) else { continue };
        let origin = (::glam::DVec3::from(pos.map(f64::from)) - camera).as_vec3();
        let start = out.len();
        out.extend(pole.iter().flatten().map(|at| ::horizon_client::mesher::Vertex {
            pos: (origin + ::glam::Vec3::from(*at)).to_array(),
            uv: [0.0; 2],
            layer: 11,
            color: u32::MAX,
            light: 0,
            normal: [0; 4],
            glint_uv: [0.0; 2],
        }));
        ::horizon_client::breaking::entity_geometry(&mut out[start..], origin, stage);
    }
}

/// The lines that the game itself draws around a block, counted from the block.
fn edges(game: &Game<'_>, pos: [i32; 3], state: BlockStateId) -> Vec<[f64; 6]> {
    if let Some(published) = game.published_shapes(state, pos) {
        return published.outline_shape().edges();
    }
    if let Some(edges) = game.collision.cached_shapes().context_outline_edges(state, game.outline_context_kind()) {
        return edges.to_vec();
    }
    game.res.facts().get(state).outline_edges.to_vec()
}

fn stands(game: &mut Game<'_>, hit: &crate::game::Hit, stack: &mod_api::ItemStack) -> Option<([i32; 3], mod_api::BlockState)> {
    let stack: ItemStack = stack.try_into_engine(game.items()).ok()?;
    let [x, y, z] = hit.pos;
    let face = Direction::ALL[usize::from(face_direction(hit.face))];
    let context = PlaceContext {
        clicked_pos: BlockPos::new(x, y, z),
        face,
        hit: ::horizon_core::geometry::Vec3::new(hit.point[0], hit.point[1], hit.point[2]),
        inside: hit.inside,
        source: PlacementSource::Player { yaw: game.yaw, pitch: game.pitch, sneaking: game.remote_shift_down() },
        item: stack.item.to_string(),
        can_use_game_master_blocks: game.can_use_game_master_blocks(),
    };
    let placed = game.with_level(|behaviours, level, _| {
        // Nothing done to this copy gets into the world.
        match behaviours.place_block(&mut DryLevel::new(level), &mut Ticks::default(), &context) {
            PlaceOutcome::Placed { pos, state } => Some((pos, state)),
            _ => None,
        }
    });
    let (pos, state) = placed?;
    Some(([pos.x, pos.y, pos.z], state.try_into_api().ok()?))
}
