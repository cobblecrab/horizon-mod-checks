//! The framing saw's window on the server: `FramingSawBlock` and `FramingSawMenu` of the original. It keeps nothing: what is in it goes
//! back to the player when it closes. What the server's own menus do for it is in `game/applicator.rs`.
use crate::saw::{self, ADDITIVES, INPUT, RESULT, Recipe, SLOTS, Saw, Stack};
use crate::saw_screen;
use crate::tools::swings;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};

use mod_api::{
    BlockClick, BlockPart, ClientHost, Hand, Host, InteractionResult, ItemKey, ItemStack, LevelRef, MenuContainer, MenuPart, MenuReplace, MenuScreenDrawEvent,
    MenuScreenEvent, MenuSlotPickupEvent, MenuSlotRulesEvent, PayloadCodec, PayloadId, PlayerRef, Registrar, Screen, ServerHost, StatType, Text, ToServer,
    UseWithoutItemEvent,
};

pub const SAW: &str = "framedblocks:framing_saw";
pub const POWERED: &str = "framedblocks:powered_framing_saw";
/// The two windows are called like their blocks.
pub const MENU: &str = SAW;
/// How much further than a player reaches a window stays open.
const FURTHER: f64 = 4.0;

type Place = (LevelRef, [i32; 3]);

/// A player who has the window open.
struct Window {
    place: Place,
    /// Which recipe is chosen; from the beginning that's the first.
    chosen: usize,
    saw: Arc<Saw>,
    /// What was in the slots when somebody last put in or took out another item, or another number of them.
    seen: [Stack; RESULT],
    /// Something else was chosen, so something else comes out.
    changed: bool,
}

static OPEN: LazyLock<Mutex<HashMap<u128, Window>>> = LazyLock::new(Default::default);
/// Who is about to get a window, and of which saw.
static OPENING: LazyLock<Mutex<HashMap<u128, Place>>> = LazyLock::new(Default::default);

fn windows() -> MutexGuard<'static, HashMap<u128, Window>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn opening() -> MutexGuard<'static, HashMap<u128, Place>> {
    OPENING.lock().unwrap_or_else(|e| e.into_inner())
}

fn count(stack: &Stack) -> u32 {
    stack.as_ref().map_or(0, ItemStack::count)
}

pub fn take(stack: &mut Stack, count: i32) {
    let count = u32::try_from(count).unwrap_or(0);
    *stack = stack.take().and_then(|stack| if count == 0 { Some(stack) } else { stack.shrink(count) });
}

/// Another item lies in a slot, or another number of them. What an item holds isn't looked at.
pub fn renew(seen: &mut [Stack], slots: &[Stack]) -> bool {
    let known = |stack: &Stack| stack.as_ref().map(|stack| (stack.item(), stack.count()));
    let changed = seen.iter().zip(slots).any(|(seen, slot)| known(seen) != known(slot));
    if changed {
        seen.clone_from_slice(slots);
    }
    changed
}

impl Window {
    fn recipe(&self) -> Option<&Recipe> {
        self.saw.recipes.get(self.chosen)
    }

    /// `slotsChanged` and `setupResultSlot`: what comes out now.
    fn look(&mut self, host: &dyn Host, slots: &[Stack]) -> Stack {
        renew(&mut self.seen, slots);
        self.changed = false;
        let recipe = self.recipe()?;
        let turn = self.saw.fit(host, recipe, &self.seen);
        let input = self.seen[INPUT].as_ref().filter(|_| turn == saw::Fit::Success)?;
        recipe.result(self.saw.turn(recipe, input).output(recipe))
    }

    /// `ResultSlot.onTake`: one turn is used up.
    fn use_up(&mut self, host: &dyn Host, slots: &mut [Stack]) {
        if let (Some(recipe), Some(input)) = (self.recipe(), &slots[INPUT]) {
            let turn = self.saw.turn(recipe, input);
            let counts: Vec<i32> = recipe.additives.iter().map(|additive| turn.additive(additive)).collect();
            take(&mut slots[INPUT], turn.input());
            for (slot, count) in slots[INPUT + 1..].iter_mut().zip(counts) {
                take(slot, count);
            }
        }
        slots[RESULT] = self.look(host, &slots[..RESULT]);
    }
}

/// `stillValid`: the saw is there, and the player near it.
fn near(host: &dyn Host, id: u128, (level, pos): Place) -> bool {
    let Some(player) = host.player(id) else { return false };
    let entity = player.entity();
    let there = level.block_state(host, pos).is_some_and(|state| host.block_key(SAW) == Some(state.block()));
    let near = || {
        let reach = host.living(entity)?.attribute_value(host, "minecraft:block_interaction_range")? + FURTHER;
        let eye = entity.eye_position(host)?;
        let away: f64 = eye.iter().zip(pos).map(|(eye, at)| (eye - eye.clamp(f64::from(at), f64::from(at) + 1.0)).powi(2)).sum();
        Some(away < reach * reach)
    };
    there && entity.level(host) == Some(level) && near().unwrap_or(false)
}

/// The window opens: nothing is in it yet.
pub fn opened(host: &dyn Host, id: u128) -> Option<Vec<Stack>> {
    let place = opening().remove(&id)?;
    // Read first: the windows of every region wait while the list is held.
    let saw = saw::saw(host, false);
    windows().insert(id, Window { place, chosen: 0, saw, seen: Default::default(), changed: false });
    Some(vec![None; SLOTS])
}

pub fn is_open(id: u128) -> bool {
    windows().contains_key(&id)
}

pub fn closed(id: u128) {
    windows().remove(&id);
}

/// The player clicked: what comes out of what is in the slots now.
pub fn result(host: &dyn Host, id: u128, slots: &[Stack]) -> Option<Stack> {
    Some(windows().get_mut(&id)?.look(host, slots.get(..RESULT)?))
}

/// Every tick of an open window. `None`: it closes. Otherwise whether something else was chosen.
pub fn tick(host: &dyn Host, id: u128) -> Option<bool> {
    let place = windows().get(&id)?.place;
    near(host, id, place).then(|| windows().get(&id).is_some_and(|window| window.changed))
}

/// What a click can move: every slot as the window counts them (its own, the 27 in the middle of the inventory and the nine of the
/// hotbar), the other hand, and what is on the mouse.
#[derive(Clone, Debug, PartialEq)]
pub struct Hands {
    pub slots: Vec<Stack>,
    pub offhand: Stack,
    pub carried: Stack,
}

/// The kinds of clicks, as the game numbers them.
const PICKUP: i32 = 0;
const QUICK_MOVE: i32 = 1;
const SWAP: i32 = 2;
const THROW: i32 = 4;
/// Buttons of `SWAP`: a place in the hotbar, or the other hand.
const HOTBAR: i32 = 9;
const OFFHAND: i32 = 40;
pub const MIDDLE: usize = 27;
pub const ALL: usize = SLOTS + MIDDLE + HOTBAR as usize;

/// Whether this click is ours to do: on what comes out, or one with shift. Everything else the game does itself.
pub fn is_ours(slot: i32, kind: i32) -> bool {
    match kind {
        QUICK_MOVE => (0..ALL as i32).contains(&slot),
        PICKUP | SWAP | THROW => slot == RESULT as i32,
        _ => false,
    }
}

/// `moveItemStackTo`: to stacks of the same first, then to the first empty slot.
pub fn put(stack: &mut Stack, slots: &mut [Stack], order: &[usize], most: u32) -> bool {
    let mut moved = false;
    for &at in order.iter().filter(|_| most > 1) {
        let (Some(from), Some(to)) = (stack.as_ref(), slots[at].as_mut()) else { continue };
        if !to.is_stackable_with(from) || to.count() >= most {
            continue;
        }
        let more = from.count().min(most - to.count());
        if to.grow(more).is_ok() {
            take(stack, more as i32);
            moved = true;
        }
    }
    if let Some(&at) = order.iter().find(|at| slots[**at].is_none())
        && let Some(from) = stack.take()
    {
        let split = from.split(most);
        (slots[at], *stack) = (split.taken, split.remainder);
        return true;
    }
    moved
}

/// `quickMoveStack`. What it answers in Java: the kind of thing that moved, or `None` when nothing did.
fn quick_move(host: &dyn Host, window: &mut Window, hands: &mut Hands, slot: usize) -> Option<ItemKey> {
    let mut stack = hands.slots[slot].take();
    let before = stack.clone()?;
    let most = host.max_stack_size(before.item()).unwrap_or(64);
    let order: Vec<usize> = if slot < SLOTS {
        (SLOTS..ALL).rev().collect()
    } else if window.saw.value(before.item()) > 0 {
        vec![INPUT]
    } else {
        (INPUT + 1..=ADDITIVES).collect()
    };
    let moved = put(&mut stack, &mut hands.slots, &order, most);
    let left = count(&stack);
    hands.slots[slot] = stack;
    if !moved || left == before.count() {
        return None;
    }
    if slot == RESULT {
        window.use_up(host, &mut hands.slots);
    } else {
        hands.slots[RESULT] = window.look(host, &hands.slots[..RESULT]);
    }
    Some(before.item())
}

/// `AbstractContainerMenu.doClick`, for [`is_ours`]. What the player throws away comes back, and how many came out of the saw.
fn click(host: &dyn Host, window: &mut Window, hands: &mut Hands, (slot, button, kind): (usize, i32, i32)) -> (Vec<ItemStack>, u32) {
    let (mut thrown, mut made) = (Vec::new(), 0);
    let most = |stack: &ItemStack| host.max_stack_size(stack.item()).unwrap_or(64);
    match kind {
        QUICK_MOVE if (0..2).contains(&button) => {
            while let Some(item) = quick_move(host, window, hands, slot) {
                if hands.slots[slot].as_ref().map(ItemStack::item) != Some(item) {
                    break;
                }
            }
        }
        // Also with the right button it's everything: the result can't be split.
        PICKUP if (0..2).contains(&button) => {
            let Some(result) = &hands.slots[RESULT] else { return (thrown, made) };
            let count = result.count();
            let fits = match &mut hands.carried {
                None => {
                    hands.carried = Some(result.clone());
                    true
                }
                Some(carried) if carried.is_stackable_with(result) && carried.count() + count <= most(carried) => carried.grow(count).is_ok(),
                Some(_) => false,
            };
            if fits {
                made = count;
                window.use_up(host, &mut hands.slots);
            }
        }
        SWAP => {
            let Some(result) = hands.slots[RESULT].clone() else { return (thrown, made) };
            let to = match button {
                0..HOTBAR => &mut hands.slots[SLOTS + MIDDLE + button as usize],
                OFFHAND => &mut hands.offhand,
                _ => return (thrown, made),
            };
            if to.is_none() {
                made = result.count();
                *to = Some(result);
                window.use_up(host, &mut hands.slots);
            }
        }
        THROW if hands.carried.is_none() => {
            while let Some(result) = hands.slots[RESULT].take() {
                made += result.count();
                window.use_up(host, &mut hands.slots);
                let again = button == 1 && hands.slots[RESULT].as_ref().is_some_and(|next| next.item() == result.item());
                thrown.push(result);
                if !again {
                    break;
                }
            }
        }
        _ => {}
    }
    (thrown, made)
}

/// A click of a player who has the window open. `None`: they haven't, or not any more.
pub fn clicked(host: &mut dyn ServerHost, id: u128, hands: &mut Hands, what: (usize, i32, i32)) -> Option<Vec<ItemStack>> {
    let place = windows().get(&id)?.place;
    if !near(host, id, place) {
        return None;
    }
    let (thrown, made, item) = {
        let mut windows = windows();
        let window = windows.get_mut(&id)?;
        hands.slots[RESULT] = window.look(host, &hands.slots[..RESULT]);
        let item = hands.slots[RESULT].clone();
        let (thrown, made) = click(host, window, hands, what);
        (thrown, made, item)
    };
    // `onCraftedBy`. With shift the stack is empty by then, and nothing is counted.
    if let Some(name) = item.filter(|_| made > 0).map(|item| item.item().id(host))
        && let Some(player) = host.player(id)
    {
        player.award_stat(host, StatType::Crafted, &name, made as i32);
    }
    Some(thrown)
}

/// Whether a player wants a recipe from Just Enough Items in the slots.
pub fn waits(id: u128) -> bool {
    #[cfg(feature = "jei")]
    return crate::filling::waits(id);
    #[cfg(not(feature = "jei"))]
    {
        let _ = id;
        false
    }
}

/// Puts it there. What has no place comes back.
#[cfg_attr(not(feature = "jei"), allow(unused_variables))]
pub fn fill(host: &dyn Host, id: u128, hands: &mut Hands) -> Vec<ItemStack> {
    #[cfg(feature = "jei")]
    {
        let fallen = crate::filling::run(host, id, hands);
        if let Some(window) = windows().get_mut(&id) {
            hands.slots[RESULT] = window.look(host, &hands.slots[..RESULT]);
        }
        fallen
    }
    #[cfg(not(feature = "jei"))]
    Vec::new()
}

/// The recipe a player chose: the original's message.
#[derive(PayloadCodec, Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    /// The powered saw takes -1 for none.
    pub recipe: i32,
}

pub static CHOICES: OnceLock<ToServer<Choice>> = OnceLock::new();

fn chosen(host: &mut dyn ServerHost, player: PlayerRef, choice: Choice) {
    let _ = host;
    if let Some(window) = windows().get_mut(&player.uuid())
        && let Some(at) = usize::try_from(choice.recipe).ok().filter(|at| *at < window.saw.recipes.len())
    {
        (window.chosen, window.changed) = (at, true);
    }
}

pub struct Plain;

pub fn register(registrar: &mut dyn Registrar) {
    let block = registrar.block_key(SAW);
    registrar.block_part(block, Plain);
    registrar.menu_part(MENU, Plain);
    let mut payloads = registrar.payload_handlers();
    let said = |error: &dyn std::fmt::Debug| format!("{error:?}");
    let choices = payloads.registrar(crate::ID).play_to_server_typed::<Choice>(PayloadId("framedblocks:select_framing_saw_recipe".into()), move |choice, cx| {
        let player = cx.player().map_err(|e| said(&e))?;
        chosen(cx.server_host().map_err(|e| said(&e))?, player, choice);
        Ok(())
    });
    let _ = CHOICES.set(choices);
    #[cfg(feature = "jei")]
    crate::filling::register(registrar);
}

#[mod_api::horizon_part]
impl BlockPart for Plain {
    fn use_without_item(&self, host: &mut dyn ServerHost, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let id = event.click.player;
        let player = host.player(id)?;
        let level = player.entity().level(host)?;
        let menu = host.menu_keys().into_iter().find(|menu| menu.id(host) == MENU)?;
        opening().insert(id, (level, event.click.pos));
        let title = Text::translate("title.framedblocks.framing_saw", vec![]);
        let opened = player.open_mod_menu(host, menu, title, Vec::new(), Some(event.click.pos), MenuReplace::CloseFirst);
        opening().remove(&id);
        if let Err(error) = opened {
            say!("[{}] couldn't open a framing saw: {error:?}", crate::ID);
        }
        Some(swings(host, id))
    }
}

#[mod_api::horizon_part]
impl MenuPart for Plain {
    fn menu_slot_rules(&self, _: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        event.may_place &= !(event.container == MenuContainer::Main && event.slot == RESULT);
    }

    /// What comes out is taken by a click of our own, and never collected with the rest.
    fn menu_slot_pickup(&self, _: &dyn Host, event: &mut MenuSlotPickupEvent<'_>) {
        event.may_pickup &= !(event.container == MenuContainer::Main && event.slot == RESULT);
    }

    fn menu_screen(&self, _: &dyn ClientHost, _: &mut MenuScreenEvent<'_>) -> Option<Screen> {
        Some(saw_screen::layout())
    }

    fn menu_screen_draw(&self, host: &dyn ClientHost, event: &mut MenuScreenDrawEvent<'_>) {
        saw_screen::draw(host, event);
    }
}

/// The player's own game: a click on a saw opens it.
pub fn predict(host: &dyn ClientHost, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let state = host.player(click.player)?.entity().level(host)?.block_state(host, click.pos)?;
    let saw = [SAW, POWERED].into_iter().any(|saw| host.block_key(saw) == Some(state.block()));
    (saw && click.hand == Hand::Main).then_some(InteractionResult::Success)
}

#[cfg(test)]
#[path = "saw_window_tests.rs"]
mod tests;
