//! What a click in the table's window does, as `TransmogMenu` has it. The game's own stacks and slots come in through
//! [`Slots`], so the server, the player's own screen and the tests all run this same code.

/// What goes in, what it should look like, the shards, and what comes out.
pub const ITEM: usize = 0;
pub const LOOK: usize = 1;
pub const FUEL: usize = 2;
pub const OUTPUT: usize = 3;
/// The player's own slots come after the table's: the bag, then the hotbar.
pub const BAG: usize = 4;
pub const HOTBAR: usize = 31;
pub const END: usize = 40;
/// How many times one shard works.
pub const PER_SHARD: i32 = 3;

/// The kinds of click the table treats in its own way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// A normal click, with either button.
    Pickup,
    /// A click with Shift held.
    QuickMove,
    /// Throwing out of the window. `all` is with Ctrl held.
    Throw { all: bool },
    /// A double click, which gathers. `backwards` begins at the last slot.
    PickupAll { backwards: bool },
    /// The end of a drag over exactly this one slot, which Minecraft treats as a normal click on it.
    DragOverOne(usize),
    /// Everything else: a number key, a drag, a copy in creative.
    Other,
}

/// The window's slots, what the player holds, and the table's fuel.
pub trait Slots {
    type Stack: Clone;

    fn get(&self, slot: usize) -> Option<Self::Stack>;
    /// Puts a stack in a slot, without a question. An empty one is `None`.
    fn set(&mut self, slot: usize, stack: Option<Self::Stack>);
    /// How many of this stack a slot takes, 0 when it takes none of it.
    fn holds(&self, slot: usize, stack: &Self::Stack) -> u32;
    /// Whether a slot gives up what it holds.
    fn gives(&self, slot: usize) -> bool;
    fn carried(&self) -> Option<Self::Stack>;
    fn set_carried(&mut self, stack: Option<Self::Stack>);
    /// Throws a stack in front of the player.
    fn throw(&mut self, stack: Self::Stack);
    /// The click as every other window has it.
    fn plain(&mut self);

    fn fuel(&self) -> i32;
    fn set_fuel(&mut self, fuel: i32);
    /// Whether this is where the table really is. A player's own copy of the window doesn't make results: it waits for the
    /// server's.
    fn makes_results(&self) -> bool;

    fn count(stack: &Self::Stack) -> u32;
    fn with_count(stack: &Self::Stack, count: u32) -> Self::Stack;
    /// How many of it fit on one pile.
    fn most(&self, stack: &Self::Stack) -> u32;
    fn same_item(one: &Self::Stack, other: &Self::Stack) -> bool;
    fn stacks_with(one: &Self::Stack, other: &Self::Stack) -> bool;
    fn is_fuel(&self, stack: &Self::Stack) -> bool;
    /// One of `item` that looks like `look`, or without a look when there is none. None when nothing would change.
    fn changed(&self, item: &Self::Stack, look: Option<&Self::Stack>) -> Option<Self::Stack>;
}

/// `stack` with `count` of it, or nothing.
fn some<S: Slots>(stack: &S::Stack, count: u32) -> Option<S::Stack> {
    (count > 0).then(|| S::with_count(stack, count))
}

fn remove_one<S: Slots>(slots: &mut S, slot: usize) {
    if let Some(stack) = slots.get(slot) {
        slots.set(slot, some::<S>(&stack, S::count(&stack) - 1));
    }
}

/// `TransmogMenu.slotsChanged`: a new shard burns when the last one is used up, and the output follows the rest.
pub fn settle<S: Slots>(slots: &mut S) {
    if slots.fuel() == 0 && slots.get(FUEL).is_some() {
        slots.set_fuel(PER_SHARD);
        remove_one(slots, FUEL);
    }
    let item = slots.get(ITEM).filter(|_| slots.fuel() > 0);
    if let Some(item) = item {
        if slots.makes_results() {
            let made = slots.changed(&item, slots.get(LOOK).as_ref());
            slots.set(OUTPUT, made);
        }
    } else {
        slots.set(OUTPUT, None);
    }
}

/// The output was taken. When somebody else used up the fuel in the meantime, it's free, as in the original.
fn taken<S: Slots>(slots: &mut S) {
    settle(slots);
    if slots.fuel() > 0 {
        slots.set_fuel(slots.fuel() - 1);
    }
    remove_one(slots, ITEM);
    settle(slots);
}

/// A slot was changed. Only the table's own have a say in the output.
fn touched<S: Slots>(slots: &mut S, slot: usize) {
    if slot < BAG {
        settle(slots);
    }
}

/// `AbstractContainerMenu.moveItemStackTo`: `from` into the slots in `range`, first onto the same piles, then into the first
/// empty slot that takes it. `from` itself holds the rest afterwards.
fn move_into<S: Slots>(slots: &mut S, from: usize, range: std::ops::Range<usize>, backwards: bool) -> bool {
    let order: Vec<usize> = if backwards { range.rev().collect() } else { range.collect() };
    let mut moved = false;
    if slots.get(from).is_some_and(|stack| slots.most(&stack) > 1) {
        for &slot in &order {
            let Some(stack) = slots.get(from) else { break };
            let Some(there) = slots.get(slot).filter(|there| S::stacks_with(&stack, there)) else { continue };
            let room = slots.holds(slot, &there).saturating_sub(S::count(&there));
            let goes = room.min(S::count(&stack));
            if goes > 0 {
                slots.set(from, some::<S>(&stack, S::count(&stack) - goes));
                slots.set(slot, some::<S>(&there, S::count(&there) + goes));
                touched(slots, slot);
                moved = true;
            }
        }
    }
    if let Some(stack) = slots.get(from) {
        for &slot in &order {
            let most = if slots.get(slot).is_none() { slots.holds(slot, &stack) } else { 0 };
            if most > 0 {
                let goes = most.min(S::count(&stack));
                slots.set(from, some::<S>(&stack, S::count(&stack) - goes));
                slots.set(slot, some::<S>(&stack, goes));
                touched(slots, slot);
                moved = true;
                break;
            }
        }
    }
    moved
}

/// `TransmogMenu.quickMoveStack`. Says whether to go on while the slot holds the same item.
fn quick_move<S: Slots>(slots: &mut S, slot: usize) -> bool {
    let Some(before) = slots.get(slot) else { return false };
    if slot == OUTPUT {
        // The output is made again as soon as its slot is emptied, so what is on its way is kept apart until then.
        if !move_into_player(slots, &before) {
            return false;
        }
        slots.set(OUTPUT, None);
        taken(slots);
        return true;
    }
    if slot < BAG {
        if !move_into(slots, slot, BAG..END, false) {
            return false;
        }
    } else {
        let into_table = !slots.is_fuel(&before) || move_into(slots, slot, FUEL..FUEL + 1, false);
        if into_table && !move_into(slots, slot, ITEM..OUTPUT, false) {
            let elsewhere = if slot < HOTBAR { HOTBAR..END } else { BAG..HOTBAR };
            if !move_into(slots, slot, elsewhere, false) {
                return false;
            }
        }
    }
    touched(slots, slot);
    slots.get(slot).map_or(0, |stack| S::count(&stack)) != S::count(&before)
}

/// The output's one item to the player, from the last slot backwards.
fn move_into_player<S: Slots>(slots: &mut S, one: &S::Stack) -> bool {
    let to: Vec<usize> = (BAG..END).rev().collect();
    let pile = to.iter().copied().find(|&slot| {
        slots.most(one) > 1
            && slots.get(slot).is_some_and(|there| S::stacks_with(one, &there) && S::count(&there) < slots.holds(slot, &there))
    });
    if let Some(slot) = pile {
        let there = slots.get(slot).expect("found above");
        slots.set(slot, some::<S>(&there, S::count(&there) + 1));
        return true;
    }
    let empty = to.into_iter().find(|&slot| slots.get(slot).is_none() && slots.holds(slot, one) > 0);
    if let Some(slot) = empty {
        slots.set(slot, Some(one.clone()));
    }
    empty.is_some()
}

/// `Slot.safeTake` and what the table does after it.
fn take<S: Slots>(slots: &mut S, slot: usize, count: u32) -> Option<S::Stack> {
    let there = slots.get(slot).filter(|_| slots.gives(slot))?;
    let count = count.min(S::count(&there));
    if count == 0 {
        return None;
    }
    slots.set(slot, some::<S>(&there, S::count(&there) - count));
    if slot == OUTPUT {
        taken(slots);
    } else {
        touched(slots, slot);
    }
    Some(S::with_count(&there, count))
}

fn pickup_all<S: Slots>(slots: &mut S, slot: usize, backwards: bool) {
    let Some(mut held) = slots.carried() else { return };
    if slots.get(slot).is_some() && slots.gives(slot) {
        return;
    }
    let most = slots.most(&held);
    for pass in 0..2 {
        for at in 0..END {
            let at = if backwards { END - 1 - at } else { at };
            if S::count(&held) >= most {
                break;
            }
            let Some(there) = slots.get(at).filter(|there| S::stacks_with(there, &held)) else { continue };
            // `canItemQuickReplace`, and full piles only in the second round.
            if S::count(&there) > most || pass == 0 && S::count(&there) == most {
                continue;
            }
            if let Some(got) = take(slots, at, most - S::count(&held)) {
                held = S::with_count(&held, S::count(&held) + S::count(&got));
                slots.set_carried(Some(held.clone()));
            }
        }
    }
}

/// One click on `slot`, which is a slot of the window or `None` for outside it.
pub fn click<S: Slots>(slots: &mut S, slot: Option<usize>, click: Click) {
    match (click, slot.filter(|&slot| slot < END)) {
        (Click::QuickMove, Some(slot)) => {
            let Some(first) = slots.get(slot).filter(|_| slots.gives(slot)) else { return };
            while quick_move(slots, slot) && slots.get(slot).is_some_and(|now| S::same_item(&now, &first)) {}
        }
        (Click::Throw { all }, Some(slot)) => {
            if slots.carried().is_some() {
                return;
            }
            let count = if all { slots.get(slot).map_or(0, |stack| S::count(&stack)) } else { 1 };
            while let Some(thrown) = take(slots, slot, count) {
                let again = all && slots.get(slot).is_some_and(|now| S::same_item(&now, &thrown));
                slots.throw(thrown);
                if !again {
                    break;
                }
            }
        }
        (Click::PickupAll { backwards }, Some(slot)) => pickup_all(slots, slot, backwards),
        (other, slot) => {
            let before: [Option<S::Stack>; BAG] = std::array::from_fn(|slot| slots.get(slot));
            slots.plain();
            let clicked = match other {
                Click::Pickup => slot,
                Click::DragOverOne(slot) => Some(slot),
                _ => None,
            };
            let changed = (0..BAG).any(|slot| match (&before[slot], slots.get(slot)) {
                (None, None) => false,
                (Some(old), Some(new)) => S::count(old) != S::count(&new) || !S::stacks_with(old, &new),
                _ => true,
            });
            if before[OUTPUT].is_some() && slots.get(OUTPUT).is_none() {
                taken(slots);
            } else if changed || clicked.is_some_and(|slot| slot < BAG) {
                settle(slots);
            }
        }
    }
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
