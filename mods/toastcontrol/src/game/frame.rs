// All pop-ups of a frame, as the original's `BetterToastManager` keeps and draws them:
// `crate::game::native_hooks::client_toasts::fnr_toastcontrol`. Horizon has them in seven places, each with its own code.
use super::Game;
use crate::game::{advancements::fnr_toastcontrol as advancements, server_packs::fnr_toastcontrol as packs, tutorial::fnr_toastcontrol as hints};
use horizon_client::hud::HudBatch;
use super::fnr_toastcontrol_popup::{Popup, again, draw_system, system_size};
use horizon_client::toasts::SystemToast;
use ::mod_toastcontrol::{rules, settings};
use ::std::cell::RefCell;
use ::std::time::Instant;

#[derive(Default)]
struct Book {
    rows: rules::Rows,
    last: Option<Instant>,
}

::std::thread_local! {
    /// Per game: a split screen has several.
    static BOOKS: RefCell<Vec<(usize, Book)>> = const { RefCell::new(Vec::new()) };
    /// Messages about worlds, which Horizon keeps in the title screen. Java's stay when that closes, and there can be several.
    static WORLDS: RefCell<Vec<SystemToast>> = const { RefCell::new(Vec::new()) };
}

/// Every pop-up there is, waiting or shown. `f` says whether it stays.
macro_rules! each {
    ($game:expr, $f:expr) => {{
        let f: &mut dyn FnMut(&mut dyn Popup) -> bool = &mut $f;
        $game.adv.toasts.retain_mut(|toast| f(toast));
        $game.tutorial_toasts.retain_mut(|toast| f(toast));
        packs::each(&mut $game.server_packs, &mut |toast| f(toast));
        $game.insecure_chat.toast.take_if(|toast| !f(toast));
        WORLDS.with_borrow_mut(|worlds| worlds.retain_mut(|toast| f(toast)));
        $game.narrator_toast.take_if(|toast| !f(toast));
        $game.mod_toasts.queue.retain_mut(|own| f(&mut own.toast));
    }};
}

/// What `Title::apply_toast` would get.
pub fn world(toast: SystemToast) {
    WORLDS.with_borrow_mut(|worlds| worlds.push(toast));
}

pub fn frame(game: &mut Game<'_>, batch: &mut HudBatch) {
    let key = ::std::ptr::from_ref::<Game<'_>>(game).cast::<()>() as usize;
    let mut book = BOOKS.with_borrow_mut(|books| {
        let at = books.iter().position(|(game, _)| *game == key);
        at.map(|at| books.swap_remove(at).1).unwrap_or_default()
    });
    all(game, batch, &mut book);
    BOOKS.with_borrow_mut(|books| books.push((key, book)));
}

fn all(game: &mut Game<'_>, batch: &mut HudBatch, book: &mut Book) {
    let settings = settings::get();
    let now = rules::frames();
    hints::wanted(game);
    game.admit_mod_toasts();
    let (clear, anew) = rules::asked();
    if clear {
        each!(game, |_: &mut dyn Popup| false);
        hints::clear(game);
        game.mod_toasts.pending.borrow_mut().clear();
    }
    if anew {
        if let Some(song) = &mut game.now_playing {
            *song = Default::default();
        }
        { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[toastcontrol] Toast control config reloaded."); }
    }

    // A pop-up's own moment tells it from the others, and which came first.
    let mut there = Vec::new();
    each!(game, |popup: &mut dyn Popup| {
        let id = match popup.slide().origin {
            Some(id) => id,
            None => *popup.slide().origin.insert(rules::moment(&mut book.last)),
        };
        if popup.slot().is_some() && !book.rows.has(id) {
            *popup.slot() = None;
        }
        there.push(id);
        true
    });
    book.rows.keep(|id| there.contains(&id));

    if !there.is_empty() {
        let mut sound: Option<(Instant, bool)> = None;
        update(game, book, &settings, now, &mut sound);
        if let Some((_, show)) = sound {
            let event = if show { "minecraft:ui.toast.in" } else { "minecraft:ui.toast.out" };
            game.audio.play(event, None, 1.0, 1.0);
        }
        if !game.toasts_held() && admit(game, book, &settings, now) {
            game.audio.play("minecraft:ui.toast.challenge_complete", None, 1.0, 1.0);
        }
        if !game.ui.hide_gui && !game.overlay_holds_view() {
            for id in book.rows.ids() {
                draw(game, batch, book, &settings, id);
            }
        }
    }
    // Java draws the song last, over the others.
    if let Some(hidden) = ::mod_toastcontrol::song::due() {
        game.draw_music_toast(batch, hidden);
        ::mod_toastcontrol::song::done();
    }
}

/// Moves the shown ones on. `sound` is the first change, oldest pop-up first.
fn update(game: &mut Game<'_>, book: &mut Book, settings: &settings::Settings, now: u64, sound: &mut Option<(Instant, bool)>) {
    let multiplier = f64::from(game.settings.notification_display_time);
    let order = book.rows.ids();
    let place = |id| order.iter().position(|&other| other == id);
    each!(game, |popup: &mut dyn Popup| {
        let Some(id) = popup.slide().origin.filter(|&id| book.rows.has(id)) else {
            return true;
        };
        let (change, gone) = popup.update(multiplier, book.rows.forced(id, settings, now));
        if let Some(show) = book.rows.changed(id, change)
            && sound.is_none_or(|(first, _)| place(id) < place(first))
        {
            *sound = Some((id, show));
        }
        if gone {
            book.rows.remove(id);
        }
        !gone
    });
}

/// Gives the waiting ones a place, first come first served. Whether a challenge came in.
fn admit(game: &mut Game<'_>, book: &mut Book, settings: &settings::Settings, now: u64) -> bool {
    let mut waiting = Vec::new();
    let atlas = &game.gui.atlas;
    each!(game, |popup: &mut dyn Popup| {
        if popup.slot().is_none()
            && let Some(id) = popup.slide().origin
        {
            waiting.push((id, popup.span(atlas), popup.challenge()));
        }
        true
    });
    waiting.sort_unstable_by_key(|&(id, ..)| id);
    let shown = book.rows.ids();
    let mut new = Vec::new();
    let mut challenge = false;
    for (id, span, own_sound) in waiting {
        if let Some(slot) = book.rows.admit(id, span, settings.count, now) {
            new.push((id, slot));
            challenge |= own_sound;
        }
    }
    if new.is_empty() {
        return false;
    }
    each!(game, |popup: &mut dyn Popup| {
        let id = popup.slide().origin;
        if let Some(&(_, slot)) = new.iter().find(|(new, _)| Some(*new) == id) {
            *popup.slot() = Some(slot);
        } else if settings.top_down && id.is_some_and(|id| shown.contains(&id)) {
            // The others slide in again, one row lower.
            if let Some(id) = id {
                again(popup.slide(), book.rows.again(id));
            }
        }
        true
    });
    challenge
}

fn draw(game: &mut Game<'_>, batch: &mut HudBatch, book: &Book, settings: &settings::Settings, id: Instant) {
    let Some((slot, order)) = book.rows.spot(id) else { return };
    let width = batch.width;
    let place = |size, portion| rules::place(settings, width, size, slot, order, portion);
    if let Some(index) = game.adv.toasts.iter_mut().position(|toast| toast.slide().origin == Some(id)) {
        let at = place(advancements::SIZE, game.adv.toasts[index].slide().portion);
        let multiplier = f64::from(game.settings.notification_display_time);
        return advancements::draw(game, batch, index, at, settings.look, multiplier);
    }
    let atlas = &game.gui.atlas;
    let mut tips = game.tutorial_toasts.iter_mut();
    if let Some(toast) = tips.find_map(|toast| (toast.slide().origin == Some(id)).then_some(toast)) {
        let at = place(hints::size(toast), toast.slide().portion);
        return hints::draw(toast, atlas, batch, at, settings.look);
    }
    let mut one = |toast: &mut SystemToast| {
        if toast.slide.origin == Some(id) {
            let at = place(system_size(toast, atlas), toast.slide.portion);
            draw_system(toast, atlas, batch, at, settings.look);
        }
        true
    };
    packs::each(&mut game.server_packs, &mut one);
    WORLDS.with_borrow_mut(|worlds| worlds.iter_mut().for_each(|toast| _ = one(toast)));
    let rest = [game.insecure_chat.toast.as_mut(), game.narrator_toast.as_mut()];
    for toast in rest.into_iter().flatten().chain(game.mod_toasts.queue.iter_mut().map(|own| &mut own.toast)) {
        one(toast);
    }
}
