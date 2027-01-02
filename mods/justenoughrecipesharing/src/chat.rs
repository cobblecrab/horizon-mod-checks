//! What the chat and the shared recipes know of each other. All of it is only used where the player's own game runs.
use crate::message::{Id, Row};
use crate::share::Shared;
use crate::store::Store;
use crate::{room, share};
use mod_api::{ClientHost, DrawContext};
use std::cell::RefCell;

#[derive(Default)]
struct State {
    recipes: Store<Shared>,
    /// What was drawn in this frame, and where.
    drawn: Vec<(Id, [i32; 4])>,
    /// Who shared what, until the chat hears it at the end of the tick.
    said: Vec<(String, Id)>,
    /// When the last message came.
    newest: Option<u64>,
    /// The player's own name.
    name: String,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// A recipe came in that can be shown.
pub fn add(sharer: String, id: Id, shared: Shared) {
    STATE.with_borrow_mut(|state| {
        state.recipes.add(id, shared);
        state.said.push((sharer, id));
    });
}
pub fn take_said() -> Vec<(String, Id)> {
    STATE.with_borrow_mut(|state| std::mem::take(&mut state.said))
}

pub fn set_name(name: String) {
    STATE.with_borrow_mut(|state| state.name = name);
}
/// None before the player is anywhere.
pub fn name() -> Option<String> {
    STATE.with_borrow(|state| Some(state.name.clone()).filter(|name| !name.is_empty()))
}

/// How many empty lines a message with this recipe needs. None when the recipe isn't kept any more.
pub fn lines(id: Id, line_height: i32) -> usize {
    STATE.with_borrow_mut(|state| state.recipes.get(id).map_or(0, |shared| room::lines(shared.height(), line_height)))
}
/// A message with room for a recipe came at this tick.
pub fn came(added: u64) {
    STATE.with_borrow_mut(|state| state.newest = state.newest.max(Some(added)));
}
/// Whether there can be a recipe in sight, so that the chat isn't searched for nothing.
pub fn may_show(now: f32, focused: bool) -> bool {
    STATE.with_borrow(|state| !state.recipes.is_empty() && state.newest.is_some_and(|newest| focused || room::shows(newest, now)))
}

/// `beginFrame`.
pub fn new_frame() {
    STATE.with_borrow_mut(|state| state.drawn.clear());
}
/// Draws the recipes that belong to these lines.
pub fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext, look: &room::Chat, rows: Vec<(Row, i32)>, focused: bool) {
    // The original hands the recipe the mouse's place on the screen, not in the chat, which starts 4 pixels further and can have
    // another size, so it finds the wrong item. Repaired, as the pack owner wanted (PORT.md B25).
    let cursor = if focused { host.cursor().map(|at| f64::from(at).floor()) } else { [f64::from(i32::MIN); 2] };
    let mouse = if focused { look.inside(cursor) } else { cursor };
    STATE.with_borrow_mut(|state| {
        for (id, at) in room::places(look, rows, |id| state.recipes.get(id).map(|shared| shared.height())) {
            if let Some(area) = state.recipes.get(id).and_then(|shared| shared.draw(host, draw, at, mouse, cursor)) {
                state.drawn.push((id, area));
            }
        }
    });
}
/// The player clicked in the open chat.
pub fn click(host: &dyn ClientHost, mouse: [f64; 2]) {
    let settings = host.chat_options();
    let at = room::Chat::new(settings.scale, settings.width, settings.height_focused, settings.line_spacing).inside(mouse);
    let clicked = STATE.with_borrow_mut(|state| state.recipes.get(room::hit(&state.drawn, at)?).map(|shared| shared.whole()));
    if let Some(whole) = clicked {
        share::open(whole);
    }
}
