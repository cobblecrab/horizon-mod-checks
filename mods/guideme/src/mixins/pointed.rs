fn pointed(game: &mut Game<'_>, e: &CommandError, command: &str) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() {
        return Continue(());
    }
    let wrong = match e.input.as_deref() {
        // Said by `given`, which doesn't know the whole command.
        Some("guideme:guide_id") => CommandError {
            cursor: ::mod_guideme::commands::guide_in(command).unwrap_or(command.len()),
            input: Some(command.to_owned()),
            ..e.clone()
        },
        Some(line) => match ::mod_guideme::commands::pointed(line, e.cursor) {
            Some(cursor) if cursor != e.cursor => CommandError { cursor, ..e.clone() },
            _ => return Continue(()),
        },
        None => return Continue(()),
    };
    ASKED.set(true);
    game.syntax_failure(&wrong, command);
    ASKED.set(false);
    Break(())
}
