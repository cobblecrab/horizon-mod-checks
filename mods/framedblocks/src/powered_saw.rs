//! The powered framing saw: `PoweredFramingSawBlockEntity` and `PoweredFramingSawMenu` of the original. What it makes stays chosen, and it
//! makes that for as long as there is something to make it of.
use crate::powered_screen;
use crate::saw::{self, ADDITIVES, Fit, INPUT, RESULT, Recipe, SLOTS, Saw, Stack};
use crate::saw_window::{POWERED, put, take};
use crate::settings;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use mod_api::{
    BlockEntityPart, BlockEntityTickEvent, BlockEntityTickReply, BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockPart, BlockUpdateFlags, CanPlaceItemEvent, Capability,
    Compound, EnergyHandler, Flow, Host, HostBlockStates, HostSide, ItemStack, LevelRef, LoopContext, MenuButtonEvent, MenuButtonValidEvent, MenuContainer, MenuPart,
    MenuQuickMoveEvent, MenuSlotRulesEvent, MenuStillValidEvent, ModContainer, ModEnergyBuffer, OnChunkUnloadedEvent, Registrar, Screen,
    ScreenDrawEvent, ScreenEvent, ServerHost, Tag, ClientHost, Transaction,
};

/// How many ticks after it stopped it can start again.
const REST: i64 = 40;
/// How far a player can be from its middle.
const FAR: f64 = 8.0;
const UP: usize = 1;
/// The numbers its window shows.
pub const PROGRESS: usize = 0;
pub const CHOSEN: usize = 1;
pub const STATUS: usize = 2;
pub const ENERGY: usize = 3;
pub const CAPACITY: usize = 4;
pub const DURATION: usize = 5;

type Place = (&'static str, [i32; 3]);

/// What it knows only while its chunk is loaded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Run {
    active: bool,
    /// When it last stopped.
    stopped: i64,
    progress: i32,
    /// Nothing can come of the next tick until something touches it: it stands still.
    still: bool,
    /// That tick made something. What is in it now nobody has looked at yet.
    made: bool,
    /// How its block entity was right after its last tick.
    after: Option<Seen>,
}

/// Which block entity it was, how often it had been written to, and which list of recipes was known then.
type Seen = (u64, u64, usize);

/// What a tick does with a saw that nobody touched since its last one.
pub enum Next {
    Nothing,
    /// It only works on: how far it is, and the energy that is left.
    Works(i32, i32),
}

/// The tick of a saw that nobody touched since its last one, as [`BlockEntityPart::block_entity_tick`] below would do it. `None`: that one has to.
/// Horizon hands a mod a copy of a block entity for each tick, which takes longer than all that a saw does.
pub fn goes_on(place: Place, (which, times): (u64, u64), data: &[i32]) -> Option<Next> {
    let list = Arc::as_ptr(&saw::last(false)?).addr();
    let mut runs = runs();
    let run = runs.get_mut(&place).filter(|run| run.after == Some((which, times, list)))?;
    let set = settings::server();
    if data.len() <= DURATION || data[CAPACITY] != set.saw_capacity || data[DURATION] != set.saw_time {
        return None;
    }
    if run.still {
        return Some(Next::Nothing);
    }
    if !run.active || run.progress + 1 >= set.saw_time || data[ENERGY] < set.saw_use {
        return None;
    }
    run.progress += 1;
    // The caller writes both numbers down, which counts as one time more.
    run.after = Some((which, times + 1, list));
    Some(Next::Works(run.progress, data[ENERGY] - set.saw_use))
}

/// A saw had its tick: so it is now.
pub fn ticked(place: Place, (which, times): (u64, u64)) {
    if let Some(saw) = saw::last(false)
        && let Some(run) = runs().get_mut(&place)
    {
        run.after = (!run.made).then(|| (which, times, Arc::as_ptr(&saw).addr()));
    }
}

static RUNS: LazyLock<Mutex<HashMap<Place, Run>>> = LazyLock::new(Default::default);

fn runs() -> MutexGuard<'static, HashMap<Place, Run>> {
    RUNS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn forget() {
    runs().clear();
    feet().clear();
}

/// Where each player stands: what asks whether a window may stay open only knows their eyes.
static FEET: LazyLock<Mutex<HashMap<u128, [f64; 3]>>> = LazyLock::new(Default::default);

fn feet() -> MutexGuard<'static, HashMap<u128, [f64; 3]>> {
    FEET.lock().unwrap_or_else(|e| e.into_inner())
}

/// Every tick of the server: who left it is forgotten.
pub fn on_server(host: &dyn ServerHost) {
    let left: Vec<u128> = feet().keys().copied().filter(|id| host.player(*id).is_none()).collect();
    if !left.is_empty() {
        feet().retain(|id, _| !left.contains(id));
    }
}

/// Every tick of a level, or of the region that has a part of it. The game is asked first: a region that waits for the list may be the one
/// it asks.
pub fn on_level(host: &dyn ServerHost, level: LevelRef) {
    let here = host.players().server_players().into_iter().filter(|player| crate::ticks_here(host, *player, level));
    let now: Vec<_> = here.filter_map(|player| Some((player.uuid(), player.entity().position(host)?))).collect();
    if !now.is_empty() {
        feet().extend(now);
    }
}

fn chosen<'a>(saw: &'a Saw, data: &Compound) -> Option<(usize, &'a Recipe)> {
    let Some(Tag::String(id)) = data.get(&"recipe".into()) else { return None };
    let at = saw.named(&id.to_string_lossy())?;
    Some((at, &saw.recipes[at]))
}

fn energy(data: &Compound) -> i32 {
    if let Some(Tag::Int(energy)) = data.get(&"energy".into()) { *energy } else { 0 }
}

/// `isValidItem`: what goes in a slot. What comes out only goes in the last one by itself.
fn fits(saw: &Saw, recipe: Option<&Recipe>, slot: usize, stack: &ItemStack) -> bool {
    match (slot, recipe) {
        (INPUT, _) => saw.value(stack.item()) > 0,
        (1..=ADDITIVES, None) => true,
        (1..=ADDITIVES, Some(recipe)) => recipe.additives.get(slot - 1).is_some_and(|additive| additive.items.contains(&stack.item())),
        _ => false,
    }
}

/// `canRun`, for a recipe that everything is there for: there is room for what comes out.
fn room(recipe: &Recipe, more: i32, result: &Stack) -> bool {
    result.as_ref().is_none_or(|there| there.is_stackable_with(&recipe.result) && there.count() as i32 + more <= recipe.most)
}

/// One turn: the additives and the block are used up, and the result comes out.
fn make(saw: &Saw, recipe: &Recipe, items: &mut [Stack]) {
    let Some(input) = &items[INPUT] else { return };
    let turn = saw.turn(recipe, input);
    for (slot, additive) in items[INPUT + 1..].iter_mut().zip(&recipe.additives) {
        take(slot, turn.additive(additive));
    }
    take(&mut items[INPUT], turn.input());
    let count = turn.output(recipe) + items[RESULT].as_ref().map_or(0, |there| there.count() as i32);
    items[RESULT] = recipe.result(count);
}

pub struct Powered;

thread_local! {
    static BENEATH: Cell<bool> = const { Cell::new(false) };
}

/// The power of a saw as others see it: `EntityAwareEnergyHandler`.
struct Limited(Capability<dyn EnergyHandler>);

/// What goes in of `amount` in one go. More than fits, such as after the setting went down, stays, and nothing is added to it.
fn goes_in(held: u32, amount: u32, set: &settings::Server) -> u32 {
    let whole = |number: i32| u32::try_from(number).unwrap_or(0);
    amount.min(whole(set.saw_input)).min(whole(set.saw_capacity).saturating_sub(held))
}

impl EnergyHandler for Limited {
    fn amount(&self, host: &mut dyn ServerHost) -> u32 {
        self.0.amount(host)
    }
    fn capacity(&self, _: &mut dyn ServerHost) -> u32 {
        u32::try_from(settings::server().saw_capacity).unwrap_or(0)
    }
    fn insert(&self, host: &mut dyn ServerHost, tx: &Transaction, amount: u32) -> u32 {
        match goes_in(self.0.amount(host), amount, &settings::server()) {
            0 => 0,
            fits => self.0.insert(host, tx, fits),
        }
    }
    fn extract(&self, _: &mut dyn ServerHost, _: &Transaction, _: u32) -> u32 {
        0
    }
}

pub fn register(registrar: &mut dyn Registrar) {
    let block = registrar.block_key(POWERED);
    let kind = registrar.block_entity_type(POWERED).blocks(&[POWERED]).build();
    registrar.block_entity_part(&kind, Powered).expect("the mod's own block entity");
    registrar.menu_part(POWERED, Powered);
    registrar.block_container(
        &block,
        ModContainer {
            slots: SLOTS,
            // Not from above: there is the saw. The order is that of `Direction`.
            faces: std::array::from_fn(|side| if side == UP { Vec::new() } else { (0..SLOTS).collect() }),
            inputs: (INPUT..RESULT).collect(),
            outputs: vec![RESULT],
            menu: Some(POWERED.into()),
        },
    );
    // Horizon's buffer has one capacity for as long as the game runs, and the settings are only read when a world opens. So it lies beneath,
    // without limits, and `Limited` keeps to the settings. The machine itself takes its power out of its own data.
    let sides = std::array::from_fn(|side| side != UP);
    registrar.block_energy(
        &block,
        ModEnergyBuffer { capacity: i32::MAX, max_insert: i32::MAX, max_extract: 0, insert_faces: sides, extract_faces: [false; 6] },
    );
    registrar.block_entity_capability_before_game(&mod_api::ENERGY, &kind, |host, at| {
        // Asked by `Limited`: the next one to answer is Horizon's buffer.
        if BENEATH.replace(false) {
            return None;
        }
        BENEATH.set(true);
        let beneath = at.level.capability(host, &mod_api::ENERGY, at.pos, at.side);
        BENEATH.set(false);
        Some(Box::new(Limited(beneath?)))
    });
}

#[mod_api::horizon_part]
impl BlockPart for Powered {}

#[mod_api::horizon_part]
impl BlockEntityPart for Powered {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        *event.reply = BlockEntityTickReply::Unchanged;
        let set = settings::server();
        let dimension = host.dimension();
        let Some(level) = host.level(dimension) else { return };
        let Some(now) = level.game_time(&*host) else { return };
        let saw = saw::saw(host, false);
        let place = (dimension, event.pos);
        // Without numbers it was just put down or loaded, and starts anew.
        let before = runs().get(&place).copied().filter(|_| !event.entity.data.is_empty()).unwrap_or_default();
        let mut run = before;
        let recipe = chosen(&saw, &event.entity.nbt);
        // What a command put in and a saw doesn't know is thrown away, as in Java.
        let known = ["energy", "recipe", "Items", "components", "NeoForgeData", "neoforge:attachments"];
        let strange = event.entity.nbt.keys().any(|name| !crate::entity::is_one_of(&name.0, &known));
        if strange {
            event.entity.nbt.retain(|name, _| crate::entity::is_one_of(&name.0, &known));
        }
        let fit = recipe.map(|(_, recipe)| saw.fit(host, recipe, &event.entity.items));
        // `checkRecipeSatisfied`, which Java calls for each change.
        let ready = recipe.filter(|_| fit == Some(Fit::Success)).map(|(_, recipe)| recipe);
        if ready.is_none() {
            run.progress = 0;
        }
        let power = energy(&event.entity.nbt);
        let runs_now = ready.filter(|recipe| {
            let output = event.entity.items[INPUT].as_ref().map_or(0, |input| saw.turn(recipe, input).output(recipe));
            power >= set.saw_use && room(recipe, output, &event.entity.items[RESULT])
        });
        let mut power_left = power;
        let mut made = false;
        if let Some(recipe) = runs_now.filter(|_| run.active || now - run.stopped > REST) {
            if !run.active {
                run.active = true;
                show(host, level, event.pos, true);
            }
            power_left -= set.saw_use;
            run.progress += 1;
            if run.progress >= set.saw_time {
                run.progress = 0;
                made = true;
                make(&saw, recipe, &mut event.entity.items);
            }
        } else if run.active {
            run.active = false;
            run.stopped = now;
            show(host, level, event.pos, false);
        }
        run.made = made;
        run.still = !run.active && runs_now.is_none();
        if run != before || event.entity.data.is_empty() {
            runs().insert(place, run);
        }
        if power_left != power {
            event.entity.nbt.insert("energy".into(), Tag::Int(power_left));
        }
        // What is in it can be another thing now.
        let fit = if made { recipe.map(|(_, recipe)| saw.fit(host, recipe, &event.entity.items)) } else { fit };
        let data = vec![
            run.progress,
            recipe.map_or(-1, |(at, _)| at as i32),
            fit.map_or(-1, Fit::number),
            power_left,
            set.saw_capacity,
            set.saw_time,
        ];
        let told = event.entity.data != data;
        if told {
            event.entity.data = data;
        }
        if told || made || strange || power_left != power {
            *event.reply = BlockEntityTickReply::Changed;
        }
    }

    /// The player's own game asks what goes in a slot too.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let recipe = event.entity.nbt.get(&"recipe".into()).cloned().unwrap_or_else(|| Tag::String("".into()));
        Some([("recipe".into(), recipe)].into())
    }

    fn can_place_item(&self, event: &mut CanPlaceItemEvent<'_>) -> Option<bool> {
        let saw = saw::last(false)?;
        Some(fits(&saw, chosen(&saw, &event.entity.nbt).map(|(_, recipe)| recipe), event.slot as usize, event.stack))
    }

    fn menu_button_valid(&self, host: &mut dyn ServerHost, event: &mut MenuButtonValidEvent<'_>) -> Flow {
        let all = saw::saw(host, false).recipes.len() as i32;
        if (-1..all).contains(&event.context.id) { Flow::Continue } else { Flow::Cancel }
    }

    /// `clickMenuButton`: -1 chooses nothing.
    fn menu_button(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        let saw = saw::saw(host, false);
        let recipe = usize::try_from(event.context.id).ok().and_then(|at| saw.recipes.get(at));
        // The window shows it at once, not only after the saw's next tick.
        let fit = recipe.map(|recipe| saw.fit(host, recipe, &event.entity.items).number());
        if let [_, chosen, fits, ..] = &mut event.entity.data[..] {
            (*chosen, *fits) = (if recipe.is_some() { event.context.id } else { -1 }, fit.unwrap_or(-1));
        }
        match recipe {
            Some(recipe) => event.entity.nbt.insert("recipe".into(), Tag::String(recipe.id.as_str().into())),
            None => event.entity.nbt.remove(&"recipe".into()),
        };
        host.block_entity_sync(event.context.pos);
    }

    /// `quickMoveStack` into the saw: a block that can be cut only goes where that belongs. The game does the way out.
    fn menu_quick_move(&self, host: &mut dyn ServerHost, event: &mut MenuQuickMoveEvent<'_>) -> Flow {
        if event.slot < event.container_slots {
            return Flow::Continue;
        }
        let saw = saw::saw(host, false);
        let recipe = chosen(&saw, &event.entity.nbt).map(|(_, recipe)| recipe);
        let slots = if saw.value(event.stack.item()) > 0 { INPUT..INPUT + 1 } else { INPUT + 1..RESULT };
        let order: Vec<usize> = slots.filter(|slot| fits(&saw, recipe, *slot, event.stack)).collect();
        let most = host.max_stack_size(event.stack.item()).unwrap_or(64);
        let mut stack = Some(event.stack.clone());
        put(&mut stack, &mut event.entity.items, &order, most);
        // Horizon can't be told that nothing is left. The game's own way then does the same: only what doesn't fit in the first slot could
        // end up in another one.
        let Some(left) = stack else { return Flow::Continue };
        *event.stack = left;
        Flow::Cancel
    }

    fn on_chunk_unloaded(&self, host: HostSide, event: &mut OnChunkUnloadedEvent<'_>) {
        if let HostSide::Server(host) = host {
            runs().remove(&(host.dimension(), event.pos));
        }
    }

    fn screen(&self, _: &dyn Host, _: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(powered_screen::layout())
    }

    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        powered_screen::draw(host, event);
    }
}

/// The block looks as if it runs, or stands still.
fn show(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], active: bool) {
    let state = level.block_state(host, pos);
    let changed = state.and_then(|state| state.with(&host.block_states(), "active", if active { "true" } else { "false" }).ok());
    if let Some(state) = changed
        && let Err(error) = level.set_block(host, pos, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS)
    {
        say!("[{}] couldn't start or stop a framing saw: {error:?}", crate::ID);
    }
}

#[mod_api::horizon_part]
impl MenuPart for Powered {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main {
            return;
        }
        let there = || {
            let level = host.player(event.context.player?)?.entity().level(host)?;
            host.block_entity(level, event.context.pos?)?.data(host)
        };
        let saw = saw::saw(host, false);
        let recipe = there().and_then(|data| chosen(&saw, &data).map(|(_, recipe)| recipe));
        event.may_place &= fits(&saw, recipe, event.slot, event.stack);
    }

    /// `isUsableByPlayer`: from the feet, not from the eyes.
    fn menu_still_valid(&self, context: &dyn LoopContext, event: &mut MenuStillValidEvent<'_>) {
        let _ = context;
        let from = feet().get(&event.player).copied().unwrap_or(event.eye);
        let away: f64 = from.iter().zip(event.pos).map(|(at, pos)| (at - f64::from(pos) - 0.5).powi(2)).sum();
        event.valid = away <= FAR * FAR;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_goes_in_as_the_settings_say() {
        let set = |saw_capacity, saw_input| settings::Server { saw_capacity, saw_input, ..settings::server() };
        for (held, amount, capacity, input, went) in
            [(0, 1000, 5000, 250, 250), (4900, 1000, 5000, 250, 100), (5000, 9, 5000, 250, 0), (5000, 9, 20000, 250, 9), (6000, 9, 5000, 250, 0)]
        {
            assert_eq!(goes_in(held, amount, &set(capacity, input)), went, "{held} of {capacity}");
        }
    }
}
