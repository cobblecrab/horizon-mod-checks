// A frame that is walked through has its own outline for a player with the right tool.
fn pointed_at(shapes: Option<&horizon_client::containers::PublishedShapes>, state: BlockStateId, pos: [i32; 3]) -> Option<&horizon_client::containers::PublishedShapes> {
    shapes.filter(|_| !crate::game::api_values::fnr_framedblocks_like::pointed_at(state, pos))
}
