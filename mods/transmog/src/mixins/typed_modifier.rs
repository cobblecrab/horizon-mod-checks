// An item modifier that stands in a command.
fn typed_modifier(game: &Game<'_>, ctx: &Context, name: &str) -> ::core::ops::ControlFlow<R<(serde_json::Value, Option<Tag>)>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() {
        return Continue(());
    }
    ASKED.set(true);
    let read = game.item_modifier_arg(ctx, name);
    ASKED.set(false);
    Break(read.map(|(json, tag)| {
        let tidied = tag.as_ref().and_then(|tag| crate::game::lan_crafting::fnr_transmog_menu::tidied(game, tag));
        match tidied {
            Some(tag) => (horizon_client::scoreboard::tag_to_json(&tag), Some(tag)),
            None => (json, tag),
        }
    }))
}
