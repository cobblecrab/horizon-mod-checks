// The original's message names a table that has no name, and Java can't send that to a player. So a player reads that it can't be sent.
fn typed_table(game: &Game<'_>, context: &Context) -> ::core::ops::ControlFlow<super::commands::R<i32>> {
    use ::horizon_client_core::text::{Text as Said, named_color};
    let typed = context.args.first().is_some_and(|argument| match &argument.value {
        Arg::Resource(text) => ::mod_placebo::commands::typed_out(&context.literals, text),
        _ => false,
    });
    if !typed {
        return ::core::ops::ControlFlow::Continue(());
    }
    let to_player = game.command_source.is_none_or(|source| source.origin_player);
    let text = if to_player {
        let lost = Said::colored("null was not found.", named_color("yellow").unwrap_or(0xffff_ff55));
        Said::translate("multiplayer.message_not_delivered", &[lost])
    } else {
        Said::tr("placebo.cmd.not_found", &[&"null"])
    };
    ::core::ops::ControlFlow::Break(Err(horizon_client::command::CommandError::new(text)))
}
