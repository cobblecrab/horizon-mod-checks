fn asked(game: &Game<'_>, level: LevelRef) -> ::core::ops::ControlFlow<Option<Vec<mod_api::StructureAt>>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    let Some(question) = ::mod_explorerscompass::question::asked() else {
        return Continue(());
    };
    ::mod_explorerscompass::question::answer(super::levels::explorerscompass::answer(game, level, question));
    Break(None)
}
