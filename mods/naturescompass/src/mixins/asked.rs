fn asked(game: &Game<'_>, level: LevelRef) -> ::core::ops::ControlFlow<Option<i32>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    let Some(question) = ::mod_naturescompass::ground::asked() else {
        return Continue(());
    };
    ::mod_naturescompass::ground::answer(super::levels::naturescompass::answer(game, level, question));
    Break(None)
}
