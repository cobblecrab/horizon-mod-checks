fn narrating(value: (), game: &Game<'_>) {
    use ::mod_guideme::spoken::What;
    use horizon_client::widgets::{self, Narratable, What as Kind};
    if game.native_mod_screen.as_deref() != Some(::mod_guideme::ID) {
        return;
    }
    let Some(spoken) = ::mod_guideme::spoken::take(widgets::narrating()) else {
        return;
    };
    widgets::screen_mut(|screen| screen.title = spoken.title.to_owned());
    for part in spoken.parts {
        let narratable = match part.what {
            What::Quiet => Narratable::new(Kind::Text { message: String::new() }, part.rect),
            What::Button => {
                let mut button = Narratable::button(part.name.clone(), part.rect, true);
                button.hint = Some(part.name);
                button
            }
            What::Box(typed) => Narratable::edit_box(part.name, typed, part.rect),
        };
        let narratable =
            narratable.key(1 + part.order as u64).order(part.order).hovered(part.hovered).focused(part.focused);
        widgets::narratable(|| narratable);
    }
}
