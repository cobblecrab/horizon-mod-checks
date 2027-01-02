// The table's window inside the game: `crate::game::lan_crafting::fnr_transmog_menu`. Horizon knows windows whose slots a
// block keeps, and windows of code whose slots can only be looked at. This one is neither: each player has their own three
// slots, as at an anvil, and all share the table's fuel. What a click does is in `table.rs`; here is what it does it to.
use ::horizon_client::items::{ItemStack, Items};
use ::horizon_client::lan::guest::Guest;
use ::horizon_client::menu::{Env, Input, Kind, Menu};
use ::horizon_core::nbt::{Compound, JavaString, Tag};
use ::horizon_protocol::packets::play::{self, Clientbound as C};
use ::mod_transmog::table::{self, Click, Slots};

use super::{BlockEntity, Game};

pub const TABLE: &str = "transmog:transmogrification_table";
pub const MENU: &str = "transmog:transmog";

/// One player's open table.
pub struct Open {
    window: i32,
    menu: Box<Menu>,
    /// The fuel the player was last told.
    told: i32,
}

/// The game's own window with the table's fuel.
struct Table<'a, 'e> {
    menu: &'a mut Menu,
    env: &'a Env<'e>,
    fuel: i32,
    server: bool,
    click: (i32, i32, Input),
    refused: bool,
}

impl Slots for Table<'_, '_> {
    type Stack = ItemStack;

    fn get(&self, slot: usize) -> Option<ItemStack> {
        self.menu.slot(slot).cloned()
    }
    fn set(&mut self, slot: usize, stack: Option<ItemStack>) {
        self.menu.load_slot(slot, stack);
    }
    fn holds(&self, slot: usize, stack: &ItemStack) -> u32 {
        self.menu.slot_holds(self.env, slot, stack)
    }
    fn gives(&self, slot: usize) -> bool {
        self.menu.slot_gives(self.env, slot)
    }
    fn carried(&self) -> Option<ItemStack> {
        self.menu.carried.clone()
    }
    fn set_carried(&mut self, stack: Option<ItemStack>) {
        self.menu.carried = stack;
    }
    fn throw(&mut self, stack: ItemStack) {
        self.menu.dropped.push(stack);
    }
    fn plain(&mut self) {
        let (slot, button, input) = self.click;
        self.refused = self.menu.click(self.env, slot, button, input).is_err();
    }
    fn fuel(&self) -> i32 {
        self.fuel
    }
    fn set_fuel(&mut self, fuel: i32) {
        self.fuel = fuel;
    }
    fn makes_results(&self) -> bool {
        self.server
    }
    fn count(stack: &ItemStack) -> u32 {
        stack.count
    }
    fn with_count(stack: &ItemStack, count: u32) -> ItemStack {
        ItemStack { count, ..stack.clone() }
    }
    fn most(&self, stack: &ItemStack) -> u32 {
        ::horizon_client::menu::item_max_stack(Some(self.env.loop_context), self.env.items, stack)
    }
    fn same_item(one: &ItemStack, other: &ItemStack) -> bool {
        one.item == other.item
    }
    fn stacks_with(one: &ItemStack, other: &ItemStack) -> bool {
        one.same_item_same_components(other)
    }
    fn is_fuel(&self, stack: &ItemStack) -> bool {
        self.menu.slot_holds(self.env, table::FUEL, stack) > 0
    }
    fn changed(&self, item: &ItemStack, look: Option<&ItemStack>) -> Option<ItemStack> {
        changed(self.env.items, item, look)
    }
}

/// What an item looks like, if it was changed: `TransmogAppearanceItem.itemStack`.
pub fn look(stack: &ItemStack) -> Option<ItemStack> {
    let kept = stack.data()?.other(::mod_transmog::LOOK)?;
    ::horizon_items::item_nbt::item_from_nbt(kept.get("itemStack")?)
}

/// A look that a command wrote down, as the original's codec keeps it, or why that refuses it. A number of things that can't
/// be is 1 there, as in `ItemStack.CODEC` of 26.1.2.
pub fn whole(game: &Game, look: &Tag) -> Result<Tag, String> {
    // The game's own component that is one item as well.
    read(look, &|item| ::horizon_command::item::decode_component("minecraft:use_remainder", item, &game.ui.registries).map(|_| ()))
}

/// Puts right every look in saved data that a command or a structure writes into the world. One that can't be goes, and its item stays.
/// None when there is no look in it, which is nearly always.
pub fn tidied(game: &Game, saved: &Tag) -> Option<Tag> {
    fn mentioned(tag: &Tag) -> bool {
        match tag {
            Tag::Compound(map) => map.iter().any(|(key, value)| *key == ::mod_transmog::LOOK.into() || mentioned(value)),
            Tag::List(list) => list.iter().any(mentioned),
            _ => false,
        }
    }
    fn tidy(game: &Game, tag: &mut Tag) {
        match tag {
            Tag::Compound(map) => {
                for (key, value) in map.iter_mut() {
                    // What a data pack keeps there is its own, whatever it looks like.
                    if *key == "minecraft:custom_data".into() {
                        continue;
                    }
                    if *key == "components".into()
                        && let Tag::Compound(parts) = value
                        && let Some(look) = parts.remove(&::mod_transmog::LOOK.into())
                        && let Ok(look) = whole(game, &look)
                    {
                        parts.insert(::mod_transmog::LOOK.into(), look);
                    }
                    tidy(game, value);
                }
            }
            Tag::List(list) => list.iter_mut().for_each(|tag| tidy(game, tag)),
            _ => {}
        }
    }
    mentioned(saved).then(|| {
        let mut saved = saved.clone();
        tidy(game, &mut saved);
        saved
    })
}

fn read(look: &Tag, fits: &dyn Fn(&Tag) -> Result<(), String>) -> Result<Tag, String> {
    let Tag::Compound(fields) = look else { return Err("Not a map".to_owned()) };
    let item = fields.get(&JavaString::from("itemStack")).ok_or("No key itemStack")?;
    let Tag::Compound(mut item) = item.clone() else { return Err("Not a map".to_owned()) };
    let count = item.get(&JavaString::from("count")).and_then(::horizon_items::properties::component_int);
    item.insert("count".into(), Tag::Int(count.filter(|count| (1..=99).contains(count)).unwrap_or(1)));
    if let Some(Tag::Compound(own)) = item.get_mut(&JavaString::from("components"))
        && let Some(inner) = own.get_mut(&JavaString::from(::mod_transmog::LOOK))
    {
        *inner = read(inner, fits)?;
    }
    let item = Tag::Compound(item);
    fits(&item)?;
    let item = ::horizon_items::item_nbt::item_from_nbt(&item).ok_or("Not an item")?;
    Ok(Tag::compound([("itemStack", ::horizon_items::item_nbt::item_to_nbt(&item))]))
}

/// One of `item` that looks like `look`, or without a look: `TransmogMenu.createTransmoggedItem`. None when it is no
/// different from the item that went in.
fn changed(items: &Items, item: &ItemStack, look_like: Option<&ItemStack>) -> Option<ItemStack> {
    let mut made = ItemStack { count: 1, stack_id: Default::default(), ..item.clone() };
    let old = look(item);
    let Some(look_like) = look_like else {
        old?;
        made.data_mut().set_other(::mod_transmog::LOOK, None);
        made.tidy();
        return Some(made);
    };
    let mut new = look(look_like).unwrap_or_else(|| look_like.clone());
    new.count = 1;
    new.stack_id = Default::default();
    let display = new.data().and_then(|data| data.other("minecraft:tooltip_display")).cloned().or_else(|| {
        let own = items.component_defaults.get(&*new.item)?;
        own.get(&JavaString::from("minecraft:tooltip_display")).cloned()
    });
    let mut display = match display {
        Some(Tag::Compound(display)) => display,
        _ => Compound::new(),
    };
    let mut hidden = match display.remove(&JavaString::from("hidden_components")) {
        Some(Tag::List(hidden)) => hidden,
        _ => Vec::new(),
    };
    for id in ::mod_transmog::HIDDEN_IN_THE_TOOLTIP {
        let id = Tag::String(id.into());
        if !hidden.contains(&id) {
            hidden.push(id);
        }
    }
    display.insert("hidden_components".into(), Tag::List(hidden));
    new.data_mut().set_other("minecraft:tooltip_display", Some(Tag::Compound(display)));
    if old.is_some_and(|old| old.same_item_same_components(&new) || in_order(old).same_item_same_components(&in_order(new.clone()))) {
        return None;
    }
    let kept = ::horizon_items::item_nbt::item_to_nbt(&new);
    made.data_mut().set_other(::mod_transmog::LOOK, Some(Tag::compound([("itemStack", kept)])));
    Some(made)
}

/// The hidden parts of a tooltip are a set for Java, so their order says nothing. Horizon keeps a list.
fn in_order(mut look: ItemStack) -> ItemStack {
    let display = look.data().and_then(|data| data.other("minecraft:tooltip_display")).cloned();
    if let Some(Tag::Compound(mut display)) = display
        && let Some(Tag::List(hidden)) = display.get_mut(&JavaString::from("hidden_components"))
    {
        hidden.sort_by_cached_key(|part| format!("{part:?}"));
        look.data_mut().set_other("minecraft:tooltip_display", Some(Tag::Compound(display)));
    }
    look
}

/// Whether the table would change nothing, for the cross in the window.
pub fn changes_nothing(items: &Items, item: &ItemStack, look_like: &ItemStack) -> bool {
    changed(items, item, Some(look_like)).is_none()
}

/// A click on `menu`, with the fuel before and after it. False when the game refuses it.
pub fn click(menu: &mut Menu, env: &Env, slot: i32, button: i32, input: Input, fuel: &mut i32, server: bool) -> bool {
    let at = usize::try_from(slot).ok().filter(|&slot| slot < table::END);
    // Any other click during a drag only ends the drag.
    let kind = match input {
        Input::QuickCraft if button & 3 == 2 && menu.quick_craft_slots().len() == 1 => {
            Click::DragOverOne(menu.quick_craft_slots()[0])
        }
        Input::QuickCraft => Click::Other,
        _ if menu.quick_crafting() => Click::Other,
        Input::Pickup => Click::Pickup,
        Input::QuickMove if button == 0 || button == 1 => Click::QuickMove,
        Input::Throw => Click::Throw { all: button != 0 },
        Input::PickupAll => Click::PickupAll { backwards: button != 0 },
        _ => Click::Other,
    };
    let mut table = Table { menu, env, fuel: *fuel, server, click: (slot, button, input), refused: false };
    table::click(&mut table, at, kind);
    *fuel = table.fuel;
    !table.refused
}

/// The fuel of the table at `pos`, `None` when there is none.
fn fuel_at(game: &Game, pos: (i32, i32, i32)) -> Option<i32> {
    match game.world.block_entities.get(&pos) {
        Some(BlockEntity::Mod(table)) => Some(::mod_transmog::fuel_in(&table.nbt)),
        _ => None,
    }
}

fn set_fuel_at(game: &mut Game, pos: (i32, i32, i32), fuel: i32) {
    if let Some(BlockEntity::Mod(table)) = game.world.block_entities.get_mut(&pos) {
        table.nbt.insert("Fuel".into(), Tag::Byte(fuel as i8));
        game.container_changed(pos);
    }
}

/// Where and in which window `guest` has a table open.
fn table_of(game: &Game, guest: &Guest) -> Option<(i32, (i32, i32, i32))> {
    let menu = guest.menu.as_ref()?;
    let host = game.lan.as_ref()?;
    (host.hub.registry_name("minecraft:menu", menu.kind) == Some(MENU)).then_some((menu.window, menu.pos?))
}

fn tell_fuel(game: &Game, conn: u32, window: i32, fuel: i32) {
    if let Some(host) = game.lan.as_ref() {
        let data = play::ContainerSetData { container: window, id: 0, value: fuel as i16 };
        host.hub.send_to(conn, &C::ContainerSetData(data));
    }
}

/// `TransmogMenu.stillValid`: the block is still there and in reach. `None` when `guest` has no table open.
pub fn still_valid(game: &Game, guest: &Guest) -> Option<bool> {
    let (_, pos) = table_of(game, guest)?;
    let host = game.lan.as_ref()?;
    let there = &*game.res.facts().get(game.world.block(pos.0, pos.1, pos.2)).name == TABLE;
    Some(there && guest.within_interaction_range(&host.hub.loop_context, [pos.0, pos.1, pos.2], 4.0))
}

/// A player opened a window. If it is a table, its slots are kept here from now on.
pub fn opened(game: &mut Game, conn: u32) {
    let Some(guest) = game.lan.as_ref().and_then(|host| host.hub.guest(conn)) else { return };
    let uuid = guest.uuid;
    let Some((window, pos)) = table_of(game, guest) else { return };
    let Some(kind) = ::horizon_client::containers::mod_menu_type(MENU) else { return };
    let mut menu = Box::new(Menu::new(Kind::Mod(kind)));
    menu.set_registry_id(Some(MENU));
    let told = fuel_at(game, pos).unwrap_or(0);
    tell_fuel(game, conn, window, told);
    ::mod_transmog::open::keep(uuid, Box::new(Open { window, menu, told }));
}

/// A player's click, if it is in a table's window.
pub fn clicked(game: &mut Game, conn: u32, p: &play::ContainerClick) -> bool {
    let Some(host) = game.lan.as_ref() else { return false };
    let Some(gi) = host.hub.guests.iter().position(|guest| guest.conn == conn) else { return false };
    let guest = &host.hub.guests[gi];
    let uuid = guest.uuid;
    let Some((window, pos)) = table_of(game, guest).filter(|(window, _)| *window == p.container) else { return false };
    if guest.spectator() {
        if let Some(host) = game.lan.as_mut() {
            host.hub.resend_menu(conn, window, &game.world);
        }
        return true;
    }
    if still_valid(game, guest) != Some(true) {
        return true;
    }
    let Some(mut open) = ::mod_transmog::open::take::<Open>(uuid) else { return true };
    if open.window != window {
        return true;
    }
    let before = fuel_at(game, pos).unwrap_or(0);
    let mut fuel = before;
    let changed = game.guest_menu_op(gi, &mut open.menu, |menu, env| {
        let was: Vec<_> = (0..menu.slot_count()).map(|slot| menu.slot(slot).cloned()).collect();
        let (slot, button, input) = (i32::from(p.slot), i32::from(p.button), super::input(p.input));
        click(menu, env, slot, button, input, &mut fuel, true);
        (0..menu.slot_count()).filter(|&slot| menu.slot(slot) != was[slot].as_ref()).collect::<Vec<_>>()
    });
    if fuel != before {
        set_fuel_at(game, pos, fuel);
    }
    if let (Some(changed), Some(host)) = (changed, game.lan.as_mut()) {
        if let Some(shown) = host.hub.guests.native_menu_mut(gi) {
            for (slot, stack) in shown.iter_mut().enumerate() {
                *stack = open.menu.slot(slot).cloned();
            }
        }
        host.hub.inventory_clicked(conn, p, &game.world, &changed);
    }
    if fuel != open.told {
        tell_fuel(game, conn, window, fuel);
        open.told = fuel;
    }
    ::mod_transmog::open::keep(uuid, open);
    true
}

/// Each tick: everybody at a table hears about the fuel that others used.
pub fn tick(game: &mut Game) {
    if ::mod_transmog::open::none() {
        return;
    }
    let Some(host) = game.lan.as_ref() else { return };
    let mut news = Vec::new();
    for guest in host.hub.guests.iter().filter(|guest| host.hub.here(guest)) {
        if let Some((window, pos)) = table_of(game, guest)
            && let Some(fuel) = fuel_at(game, pos)
        {
            news.push((guest.conn, guest.uuid, window, fuel));
        }
    }
    for (conn, uuid, window, fuel) in news {
        let told = ::mod_transmog::open::with::<Open, bool>(uuid, |open| std::mem::replace(&mut open.told, fuel) != fuel);
        if told == Some(true) {
            tell_fuel(game, conn, window, fuel);
        }
    }
}

/// What a player still had in the table goes back to them, or on the ground when they can't have it any more: they are dead,
/// they left (`gone`), or the server stops.
pub fn closed(game: &mut Game, conn: u32, gone: bool) {
    let Some(host) = game.lan.as_ref() else { return };
    let Some(gi) = host.hub.guests.iter().position(|guest| guest.conn == conn) else { return };
    let uuid = host.hub.guests[gi].uuid;
    let gone = gone || ::mod_transmog::stopping();
    // The game says that a player leaves before it closes the window, and tells about a closed window afterwards.
    let Some(mut open) = ::mod_transmog::open::take::<Open>(uuid) else { return };
    let mut inputs = open.menu.container_items();
    inputs.truncate(table::OUTPUT);
    open.menu.reset_quick_craft();
    if gone {
        game.guest_drop_carried(gi);
        game.retain_held_menu_inputs(gi, &mut inputs);
        game.drop_guest_items(gi, inputs.into_iter().flatten().collect());
    } else {
        game.lan_place_back(gi, inputs.into_iter().flatten().collect());
    }
}
