// A jigsaw block's own button puts down its building: its pieces are asked for beforehand, and are the same each time.
fn jigsaw_block(game: &Game, asked: &play::JigsawGenerate) {
    let pos = (asked.pos[0], asked.pos[1], asked.pos[2]);
    let ::core::option::Option::Some(BlockEntity::JigsawBlock(block)) = game.world.block_entities.get(&pos) else { return };
    let ::core::option::Option::Some(front) = game.jigsaw_front(pos) else { return };
    if !game.ui.registries.ids("minecraft:worldgen/template_pool").contains(&block.pool) {
        return;
    }
    let step = super::facing_offset(&front);
    let position = [pos.0 + step[0], pos.1 + step[1], pos.2 + step[2]];
    crate::game::world_gen_snapshot::fnr_litho_structures::jigsaw_comes(
        game,
        &block.pool,
        &block.target,
        asked.levels,
        position,
        asked.keep_jigsaws,
    );
}
