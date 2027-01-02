//! How long a used roll lasts (`TapeItem.getMaxDamage`) is always the setting of now. Horizon reads the number that was
//! written on the roll at its last use, which is another one after somebody changed the setting. So where Horizon joins two
//! rolls, or tells how worn one is, it gets a copy with the number of now.
use super::*;
use crate::menu::Menu;
use ::horizon_core::nbt::Tag;
use ::horizon_client::crafting::Crafter;
use ::mod_packingtape::{TAPE, rules, settings};

const LASTS: &str = "minecraft:max_damage";
/// The place of what comes out of an anvil or a grindstone.
const MADE: usize = 2;

thread_local! {
    /// What the crafter that is at work gives, and where it stands.
    static AT_WORK: std::cell::RefCell<Option<([i32; 3], ItemStack)>> = const { std::cell::RefCell::new(None) };
}

fn lasts(roll: &ItemStack) -> Option<Tag> {
    roll.data().and_then(|data| data.other(LASTS)).cloned()
}

/// A roll that wears out, as Java sees it.
fn is_used(stack: &Option<ItemStack>) -> bool {
    stack.as_ref().is_some_and(|roll| {
        &*roll.item == TAPE && lasts(roll).is_some() && (roll.damage > 0 || roll.data().is_some_and(|data| data.explicit_zero_damage))
    })
}

/// A used roll with the setting of now on it. None when that is on it already, and for everything else.
pub fn now(stack: &ItemStack) -> Option<ItemStack> {
    if &*stack.item != TAPE {
        return None;
    }
    let uses = Tag::Int(settings::get().uses);
    if lasts(stack)? == uses {
        return None;
    }
    let mut roll = stack.clone();
    roll.data_mut().set_other(LASTS, Some(uses));
    Some(roll)
}

/// A roll as the text about it should see it, or none when it's right already. Horizon also doesn't tell a player's own game
/// that a roll is as new again, so the text with F3+H would count one component too few.
pub fn told(stack: &ItemStack) -> Option<ItemStack> {
    if &*stack.item != TAPE || lasts(stack).is_none() {
        return None;
    }
    let as_new = stack.damage == 0 && stack.data().is_some_and(|data| !data.explicit_zero_damage);
    let mut roll = now(stack).or_else(|| as_new.then(|| stack.clone()))?;
    say_zero(&mut roll);
    Some(roll)
}

/// All of these with the setting of now, or none when nothing has to change.
fn all_now(stacks: &[Option<ItemStack>]) -> Option<Vec<Option<ItemStack>>> {
    let mut changed = false;
    let all = stacks
        .iter()
        .map(|stack| match stack.as_ref().and_then(now) {
            Some(roll) => {
                changed = true;
                Some(roll)
            }
            None => stack.clone(),
        })
        .collect();
    changed.then_some(all)
}

/// Two used rolls in an anvil or a grindstone.
fn is_pair(kind: Kind, slots: &[Option<ItemStack>]) -> bool {
    matches!(kind, Kind::Anvil | Kind::Grindstone) && slots.len() == 2 && slots.iter().all(is_used)
}

/// A roll that is as new again says so in Java (`damage: 0`), and can be joined once more. Horizon only knows that after the
/// roll was saved and read again, so this does just that.
fn say_zero(roll: &mut ItemStack) {
    if roll.damage == 0 {
        roll.data_mut().explicit_zero_damage = true;
        let saved = ::horizon_client::item_data::encode_components(roll);
        (roll.damage, roll.extra) = ::horizon_client::item_data::decode_components(saved.as_ref());
    }
}

/// What came out of an anvil or a grindstone, as in Java. An anvil gives the left roll back, with the number that was on it.
fn as_java(kind: Kind, made: &mut Option<ItemStack>, left: &Option<ItemStack>) {
    let Some(made) = made.as_mut().filter(|made| &*made.item == TAPE) else {
        return;
    };
    say_zero(made);
    if let (Kind::Anvil, Some(left)) = (kind, left) {
        made.data_mut().set_other(LASTS, lasts(left));
    }
}

/// The server just made what an anvil or a grindstone gives: it makes it again, from rolls with the setting of now.
pub fn made(game: &Game<'_>, kind: Kind, menu: &mut Menu, changed: bool, cancelled: bool) {
    if !matches!(kind, Kind::Anvil | Kind::Grindstone) {
        return;
    }
    let before = [0, 1].map(|slot| menu.slot(slot).cloned());
    // Asking an anvil whether it made something takes the answer away. Making it again puts it back.
    if !is_pair(kind, &before) || cancelled || !(if kind == Kind::Anvil { menu.anvil_created() } else { changed }) {
        return;
    }
    let env = game.menu_env();
    for (slot, roll) in all_now(&before).unwrap_or_else(|| before.to_vec()).into_iter().enumerate() {
        menu.set_slot(&env, slot, roll);
    }
    let mut made = menu.slot(MADE).cloned();
    as_java(kind, &mut made, &before[0]);
    menu.load_slot(MADE, made);
    for (slot, roll) in before.into_iter().enumerate() {
        menu.load_slot(slot, roll);
    }
}

/// The same for what a player's own game shows until the server answers. False when nothing has to change.
pub fn shown(game: &mut Game<'_>) -> bool {
    let Some(station) = game.station.as_mut().filter(|station| is_pair(station.kind, &station.inputs)) else {
        return false;
    };
    let Some(rolls) = all_now(&station.inputs) else {
        return false;
    };
    let before = std::mem::replace(&mut station.inputs, rolls);
    // This comes here again, and then nothing has to change.
    game.station_changed();
    if let Some(station) = game.station.as_mut() {
        as_java(station.kind, &mut station.result, &before[0]);
        as_java(station.kind, &mut station.anvil.result, &before[0]);
        station.inputs = before;
    }
    true
}

/// Two used rolls and nothing else in a grid, and the roll that comes of them.
struct Joined {
    made: ItemStack,
    /// The grid with rolls that Horizon makes something of too, whatever is on them.
    grid: Vec<Option<ItemStack>>,
}

fn joined(game: &Game<'_>, crafter: Crafter, size: usize, grid: &[Option<ItemStack>]) -> Option<Joined> {
    let rolls: Vec<_> = grid.iter().filter(|slot| slot.is_some()).collect();
    if rolls.len() != 2 || !rolls.iter().all(|roll| is_used(roll) && roll.as_ref().is_some_and(|roll| roll.count == 1)) {
        return None;
    }
    let damages = [0, 1].map(|n| rolls[n].as_ref().map_or(0, |roll| roll.damage));
    let mut grid = grid.to_vec();
    for roll in grid.iter_mut().flatten() {
        roll.damage = 1;
        roll.data_mut().set_other(LASTS, Some(Tag::Int(100)));
    }
    let (_, mut made) = game.recipes().find_for(&game.loop_context, crafter, &grid, size, &|_| None)?;
    if &*made.item != TAPE || lasts(&made).is_none() {
        return None;
    }
    let uses = settings::get().uses;
    made.data_mut().set_other(LASTS, Some(Tag::Int(uses)));
    made.damage = rules::joined(damages, uses);
    say_zero(&mut made);
    Some(Joined { made, grid })
}

/// In a crafting table or the inventory. None when it isn't two used rolls.
pub fn by_hand(game: &Game<'_>, player: u128, grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let size = if grid.len() == 4 { 2 } else { 3 };
    if grid.len() != size * size {
        return None;
    }
    joined(game, Crafter::player(Some(player)), size, grid).map(|joined| joined.made)
}

/// What the window of a crafter shows.
pub fn in_crafter(game: &Game<'_>, pos: [i32; 3], items: &[Option<ItemStack>]) -> Option<ItemStack> {
    joined(game, Crafter::block(pos), 3, items).map(|joined| joined.made)
}

/// A crafter goes to work: the rolls to put in it, which it uses up right after this.
pub fn starts(game: &Game<'_>, pos: [i32; 3], items: &[Option<ItemStack>]) -> Option<Vec<Option<ItemStack>>> {
    let joined = joined(game, Crafter::block(pos), 3, items);
    let (made, grid) = joined.map(|joined| ((pos, joined.made), joined.grid)).unzip();
    AT_WORK.set(made);
    grid
}

/// What comes out of it.
pub fn gives(pos: [i32; 3], result: &mut Option<ItemStack>) {
    if let Some((_, made)) = AT_WORK.take().filter(|(there, _)| *there == pos) {
        *result = Some(made);
    }
}
