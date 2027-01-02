// `Minecraft.setScreen` keeps the screen that a guide opened over, and the guide gives it back when it closes. Horizon has to close
// it first. So its own parts are put aside here, as they are, and put back later.
fn aside(game: &mut Game<'_>) -> ::core::ops::ControlFlow<bool> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use ::mod_guideme::client::aside::Wish;
    use horizon_protocol::packets::play;
    #[derive(Default)]
    struct Aside {
        screen: Option<Screen>,
        book: Option<crate::game::books::BookScreen>,
        sign: Option<crate::game::sign_edit::SignEditor>,
        dialogs: crate::game::dialogs::DialogState,
        link: Option<String>,
        /// The menu a lectern's book belongs to.
        menu: Option<(i32, u64)>,
    }
    ::std::thread_local! {
        static ASIDE: ::std::cell::RefCell<Option<Aside>> = const { ::std::cell::RefCell::new(None) };
    }
    match ::mod_guideme::client::aside::wished() {
        None => Continue(()),
        Some(Wish::Put) => {
            ASIDE.set(None);
            if game.player.is_none() || game.title.is_some() {
                return Break(false);
            }
            let mut aside = Aside {
                book: game.book.take(),
                sign: game.sign_edit.take(),
                dialogs: ::std::mem::take(&mut game.dialogs),
                link: game.link_prompt.take(),
                menu: game.open_menu_key(),
                ..Aside::default()
            };
            if let Some(edit) = &aside.sign {
                // `AbstractSignEditScreen.removed`: what was typed is sent, and the sign is given up.
                let pos = edit.pos;
                if game.remote.is_some() {
                    game.send(play::Serverbound::SignUpdate(play::SignUpdate {
                        pos: [pos.0, pos.1, pos.2],
                        lines: edit.lines.clone(),
                        front: edit.front,
                    }));
                } else {
                    game.mark_block_entity_updated(pos);
                }
                game.world.block_entities.set_sign_editor(pos, None);
            }
            match game.screen {
                // Those the mod opens again by itself, or that can't be left.
                Screen::Playing | Screen::Mod | Screen::Inventory | Screen::Creative | Screen::Paused | Screen::Chat | Screen::Dead | Screen::Win => {}
                screen => {
                    if screen == Screen::Options {
                        // `OptionsSubScreen.removed`.
                        game.settings.save(&Game::options_path());
                    }
                    game.set_screen(Screen::Playing);
                    if game.screen == Screen::Playing {
                        aside.screen = Some(screen);
                    }
                }
            }
            ASIDE.set(Some(aside));
            Break(true)
        }
        Some(Wish::Draft(typed)) => {
            // `ChatScreen.removed` and `ChatComponent.saveAsDraft`: only spaces are no draft.
            game.ui.chat_draft = (!typed.trim().is_empty()).then(|| crate::game::chat::ChatDraft {
                command: typed.starts_with('/'),
                text: typed,
            });
            Break(true)
        }
        Some(Wish::Look) => {
            let Some(mut aside) = ASIDE.take() else {
                return Break(true);
            };
            let mut there = true;
            if let Some(crate::game::books::BookScreen::View { lectern: Some(_), .. }) = &aside.book {
                if game.remote.is_some() {
                    there = aside.menu == game.open_menu_key();
                } else {
                    // Horizon's own look at the lectern, which only works while the book is open.
                    game.book = aside.book.take();
                    game.follow_lectern();
                    aside.book = game.book.take();
                    there = aside.book.is_some();
                }
            }
            ASIDE.set(Some(aside));
            Break(there)
        }
        Some(Wish::Back) => {
            let Some(aside) = ASIDE.take() else {
                return Break(false);
            };
            if let Some(screen) = aside.screen {
                game.set_screen(screen);
            }
            game.dialogs = aside.dialogs;
            game.link_prompt = aside.link;
            game.sign_edit = aside.sign;
            // The server took the lectern's menu away: then its book is gone too.
            if aside.menu.is_none() || aside.menu == game.open_menu_key() {
                game.book = aside.book;
            }
            if game.screen != Screen::Playing || game.screen_over_playing() {
                game.keys.clear();
                game.right = false;
                game.capture(false);
            }
            Break(true)
        }
    }
}
