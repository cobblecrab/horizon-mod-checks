//! The + button of Just Enough Items in the framing saw's window. JEI moves the ingredients itself where Horizon lets a mod change
//! the slots of a window. This window's slots lie nowhere in the world (`game/applicator.rs`), so there we do it, by JEI's own rules.
use crate::saw::{ADDITIVES, INPUT, SLOTS};
use crate::saw_window::{ALL, Hands};

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard};

use jei::api::*;
use jei::transfer::fill::{Window, fill};
use jei::transfer::{Operation, Request};
use mod_api::{Host, ItemStack, PayloadBytes, PayloadCodec, PayloadId, PlayerRef, Registrar, VarInt, encode_payload};

/// What goes where. The slots are always the same, so they aren't sent.
#[derive(PayloadCodec, Clone, Debug, PartialEq)]
pub struct Ask {
    moves: Vec<Move>,
    max: bool,
    complete_sets: bool,
    id: VarInt,
}

#[derive(PayloadCodec, Clone, Copy, Debug, PartialEq)]
struct Move {
    from: VarInt,
    to: VarInt,
    count: VarInt,
}

const FILL: &str = "framedblocks:fill_framing_saw";
/// What players asked for since the last tick.
static ASKED: LazyLock<Mutex<HashMap<u128, (PlayerRef, Ask)>>> = LazyLock::new(Default::default);

fn asked() -> MutexGuard<'static, HashMap<u128, (PlayerRef, Ask)>> {
    ASKED.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn register(registrar: &mut dyn Registrar) {
    let said = |error: &dyn std::fmt::Debug| format!("{error:?}");
    let mut payloads = registrar.payload_handlers();
    payloads.registrar(crate::ID).play_to_server_typed::<Ask>(PayloadId(FILL.into()), move |ask, cx| {
        let player = cx.player().map_err(|e| said(&e))?;
        asked().insert(player.uuid(), (player, ask));
        Ok(())
    });
}

impl Ask {
    fn new(id: i32, request: &Request) -> Self {
        let number = |number: u32| VarInt(i32::try_from(number).unwrap_or(i32::MAX));
        let moves = request.operations.iter().map(|one| Move { from: number(one.from), to: number(one.to), count: number(one.count) });
        Self { moves: moves.collect(), max: request.max, complete_sets: request.complete_sets, id: VarInt(id) }
    }

    /// `None` for what no player's game sends.
    fn request(&self) -> Option<Request> {
        if self.moves.len() > ALL {
            return None;
        }
        let number = |number: VarInt| u32::try_from(number.0).ok();
        let one = |one: &Move| Some(Operation { from: number(one.from)?, to: number(one.to)?, count: number(one.count)? });
        Some(Request {
            operations: self.moves.iter().map(one).collect::<Option<_>>()?,
            crafting: (INPUT as u32..(INPUT + 1 + ADDITIVES) as u32).collect(),
            inventory: (SLOTS as u32..ALL as u32).collect(),
            max: self.max,
            complete_sets: self.complete_sets,
        })
    }
}

/// On the player's own game: what JEI would ask of the server, asked of us.
pub struct Fills(pub InfoHandler<BasicTransfer>);

impl TransferHandler for Fills {
    fn menu(&self) -> MenuKind {
        self.0.menu()
    }

    fn transfer(&self, cx: &Context, transfer: &Transfer, act: bool) -> TransferResult {
        self.0.transfer(cx, transfer, false)?;
        if act {
            let ask = Ask::new(transfer.id, &self.0.plan(cx, transfer)?);
            let sent = encode_payload(&ask, 32767).map_err(|error| format!("{error:?}"));
            let sent = sent.and_then(|ask| cx.host.queue_payload_to_server(&PayloadId(FILL.into()), PayloadBytes(ask)).map_err(|error| format!("{error:?}")));
            if let Err(error) = sent {
                say!("[{}] the server didn't get what to put in the saw: {error}", crate::ID);
            }
        }
        Ok(())
    }
}

/// The window's slots, the player's own after them.
struct Slots<'a> {
    host: &'a dyn Host,
    slots: &'a mut [Option<ItemStack>],
    fallen: Vec<ItemStack>,
}

impl Window for Slots<'_> {
    type Stack = ItemStack;
    fn slots(&self) -> usize {
        self.slots.len()
    }
    fn get(&self, slot: usize) -> Option<ItemStack> {
        self.slots[slot].clone()
    }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) {
        self.slots[slot] = stack;
    }
    fn is_fake(&self, _: usize) -> bool {
        false
    }
    fn gives(&self, _: usize) -> bool {
        true
    }
    fn takes(&self, _: usize, _: &ItemStack) -> bool {
        true
    }
    fn room(&self, _: usize, stack: &ItemStack) -> u32 {
        self.host.max_stack_size(stack.item()).unwrap_or(64)
    }
    fn stackable(&self, stack: &ItemStack) -> bool {
        self.room(0, stack) > 1
    }
    fn give_or_drop(&mut self, stack: ItemStack) {
        self.fallen.push(stack);
    }
    fn count(stack: &ItemStack) -> u32 {
        stack.count()
    }
    fn with_count(stack: &ItemStack, count: u32) -> ItemStack {
        let mut stack = stack.clone();
        let _ = stack.set_count(count);
        stack
    }
    fn same(one: &ItemStack, other: &ItemStack) -> bool {
        one.is_stackable_with(other)
    }
}

pub fn waits(player: u128) -> bool {
    asked().contains_key(&player)
}

/// Does what the player asked for. What has no place any more comes back.
pub fn run(host: &dyn Host, player: u128, hands: &mut Hands) -> Vec<ItemStack> {
    let Some((player, ask)) = asked().remove(&player) else { return Vec::new() };
    let mut window = Slots { host, slots: &mut hands.slots, fallen: Vec::new() };
    let done = ask.request().ok_or_else(|| "a wrong message".to_owned()).and_then(|request| fill(&mut window, &request));
    if let Err(why) = &done {
        say!("[{}] couldn't put a recipe in the saw: {why}", crate::ID);
    }
    jei::net::answer(player, ask.id.0, done.is_ok());
    window.fallen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_arrives_as_it_was_sent() {
        let ask = |from, to, count| Request { operations: vec![Operation { from, to, count }], max: true, ..Default::default() };
        let read = Ask::new(3, &ask(12, 0, 2)).request().unwrap();
        assert_eq!((read.operations, read.max, read.complete_sets), (vec![Operation { from: 12, to: 0, count: 2 }], true, false));
        assert_eq!((read.crafting, read.inventory.len()), (vec![0, 1, 2, 3], 36));
        let mut wrong = Ask::new(3, &ask(12, 0, 2));
        wrong.moves[0].count = VarInt(-1);
        assert!(wrong.request().is_none());
    }
}
