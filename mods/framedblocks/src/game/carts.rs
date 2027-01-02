// Carts go through a framed slope with a rail on it, while everybody else stands on it (`FramedRailSlopeBlock.getCollisionShape`):
// `crate::game::minecart_moves::fnr_framedblocks_carts`. A cart asks the game for blocks without saying that it is one.
use ::horizon_client::collisions::{EntityCollisions, SceneCollisions};
use ::horizon_core::geometry::{Aabb, Vec3, VoxelShape};
use ::horizon_core::position::{BlockPos, ChunkPos};
use ::horizon_world::block_collision_scan::{BlockCollisionWorld, CollisionBlock};
use ::horizon_world::collision_context::CollisionContext;
use ::horizon_world::entity_obstruction::EntityIdentity;
use ::horizon_world::world_movement::{EntityMovementWorld, MovementRequest, resolve_world_movement};
use ::std::io;

use crate::game::api_values::TryIntoApi;

type Around<'a, 'w, 'r> = EntityCollisions<'a, SceneCollisions<'w, 'r>>;

/// The same surroundings, without the slopes that carry a rail.
struct Rails<'s, 'a, 'w, 'r>(&'s mut Around<'a, 'w, 'r>);

impl<'a, 'w, 'r> BlockCollisionWorld for Rails<'_, 'a, 'w, 'r> {
    type Error = io::Error;
    type Chunk = <Around<'a, 'w, 'r> as BlockCollisionWorld>::Chunk;

    fn collision_chunk(&mut self, at: ChunkPos) -> io::Result<Option<Self::Chunk>> {
        self.0.collision_chunk(at)
    }
    fn collision_block(&mut self, chunk: Self::Chunk, at: BlockPos) -> io::Result<CollisionBlock> {
        let mut block = self.0.collision_block(chunk, at)?;
        if !block.empty_shape && block.state.try_into_api().is_ok_and(|state| ::mod_framedblocks::rails::is_slope(state)) {
            block.empty_shape = true;
        }
        Ok(block)
    }
    fn is_suffocating(&mut self, chunk: Self::Chunk, block: CollisionBlock, at: BlockPos) -> io::Result<bool> {
        self.0.is_suffocating(chunk, block, at)
    }
    fn context_shape(&mut self, block: CollisionBlock, at: BlockPos, context: &CollisionContext<'_>) -> io::Result<VoxelShape> {
        self.0.context_shape(block, at, context)
    }
    fn may_reach_out(&mut self, chunk: Self::Chunk, section: i32) -> io::Result<bool> {
        self.0.may_reach_out(chunk, section)
    }
    fn section_is_empty(&mut self, chunk: Self::Chunk, section: i32) -> io::Result<bool> {
        self.0.section_is_empty(chunk, section)
    }
    fn scan_finds_nothing(&mut self, bounds: Aabb) -> bool {
        self.0.scan_finds_nothing(bounds)
    }
    fn missing_chunks_stay_missing(&self) -> bool {
        self.0.missing_chunks_stay_missing()
    }
    fn is_full_cube(&self, block: CollisionBlock) -> bool {
        self.0.is_full_cube(block)
    }
}

impl EntityMovementWorld for Rails<'_, '_, '_, '_> {
    type Error = io::Error;

    fn entity_collisions(&mut self, entity: EntityIdentity, bounds: Aabb) -> io::Result<Vec<VoxelShape>> {
        self.0.entity_collisions(entity, bounds)
    }
    fn movement_border(&mut self, entity: EntityIdentity, bounds: Aabb) -> io::Result<Option<VoxelShape>> {
        self.0.movement_border(entity, bounds)
    }
}

/// `EntityCollisions::resolve`, for a cart.
pub(in crate::game) fn moved(around: &mut Around<'_, '_, '_>, bounds: Aabb, movement: Vec3, on_ground: bool) -> ::horizon_client::Result<Vec3> {
    let request = MovementRequest {
        entity: EntityIdentity(0),
        context: CollisionContext::position(bounds.min_position().y),
        bounds,
        movement,
        max_step: 0.0,
        on_ground,
        candidate_budget: 1_000_000,
    };
    Ok(resolve_world_movement(&mut Rails(around), request)?)
}
