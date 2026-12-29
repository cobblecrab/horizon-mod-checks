// `ChatComponentMixin2`: the recipes in the chat.
fn recipes(game: &mut Game<'_>, batch: &mut HudBatch, now: f32, focused: bool, offset: [f32; 2]) {
    crate::game::chat::fnr_justenoughrecipesharing_chat::recipes(game, batch, now, focused, offset);
}
