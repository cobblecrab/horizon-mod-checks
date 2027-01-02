//! The camo applicator: `CamoApplicatorItem`, `CamoApplicatorImpl`, `CamoApplicatorContent`, `CamoApplicatorConfig` and
//! `CamoApplicatorMenu` of the original. Its window is in `applicator_screen.rs`, and what the server's own menus do for it in
//! `game/applicator.rs`.
use crate::entity::{self, is};
use crate::tools::{colored, line, reads, swings};

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};

use mod_api::text::TextStyle;
use mod_api::{
    CanFitInsideContainerItemsEvent, ClientHost, Component, Compound, Hand, Host, HostSide, InteractionResult, ItemPart, ItemStack, LoopContext, MenuContainer,
    MenuPart, MenuReplace, MenuScreenDrawEvent, MenuScreenEvent, MenuSlotPickupEvent, MenuSlotRulesEvent, PayloadCodec, PayloadId, PlayerRef,
    Registrar, Screen, ServerHost, ShouldCauseReequipAnimationEvent, Tag, Text, ToServer, TooltipEvent, UseItemEvent,
};

pub const APPLICATOR: &str = "framedblocks:camo_applicator";
pub const MENU: &str = "framedblocks:camo_applicator";
/// How many blocks there is room for, and the slot after them, for what can be put on a frame.
pub const CAMOS: usize = 16;
pub const SLOTS: usize = CAMOS + 1;
/// How much of each of the four things for a frame.
pub const MOST: i32 = 1024;
/// Every second tick up to eight of what lies in the last slot go in.
const EVERY: i64 = 2;
const AT_ONCE: i32 = 8;

pub const MODES: [&str; 4] = ["fixed", "auto_increment", "cycling", "random"];
/// As they are saved; the last one is written like that in the original.
const APPLIES: [&str; 4] = ["apply_glowstone", "apply_phantom_paste", "apply_reinforcement", "apply_glowPaste"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Which of [`MODES`].
    pub mode: usize,
    pub slot: usize,
    pub applies: [bool; 4],
}

impl Default for Config {
    fn default() -> Self {
        Self { mode: 1, slot: 0, applies: [false; 4] }
    }
}

struct Configured;

fn int(tag: &Tag) -> Option<i32> {
    Some(match tag {
        Tag::Byte(v) => i32::from(*v),
        Tag::Short(v) => i32::from(*v),
        Tag::Int(v) => *v,
        _ => return None,
    })
}

impl Component for Configured {
    type Value = Config;
    fn id(&self) -> &str {
        "framedblocks:applicator_config"
    }
    fn decode(&self, value: &Tag) -> Option<Config> {
        let Tag::String(mode) = value.get("mode")? else { return None };
        let mode = MODES.iter().position(|name| *name == mode.to_string_lossy())?;
        let slot = usize::try_from(int(value.get("selected_slot")?)?).ok()?;
        let mut applies = [false; 4];
        for (name, on) in APPLIES.iter().zip(&mut applies) {
            *on = int(value.get(name)?)? != 0;
        }
        Some(Config { mode, slot, applies })
    }
    fn encode(&self, value: Config) -> Tag {
        let mut tag = Compound::new();
        tag.insert("mode".into(), Tag::String(MODES[value.mode].into()));
        tag.insert("selected_slot".into(), Tag::Int(value.slot as i32));
        for (name, on) in APPLIES.iter().zip(value.applies) {
            tag.insert((*name).into(), Tag::Byte(on.into()));
        }
        Tag::Compound(tag)
    }
}

/// `framedblocks:applicator_content`, as it is saved.
struct Saved;

impl Component for Saved {
    type Value = Compound;
    fn id(&self) -> &str {
        "framedblocks:applicator_content"
    }
    fn decode(&self, value: &Tag) -> Option<Compound> {
        if let Tag::Compound(value) = value { Some(value.clone()) } else { None }
    }
    fn encode(&self, value: Compound) -> Tag {
        Tag::Compound(value)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    pub camos: [Option<ItemStack>; CAMOS],
    /// Glowstone dust, phantom paste, reinforcement and glow paste.
    pub stores: [i32; 4],
}

pub fn config(stack: &ItemStack) -> Config {
    stack.get(&Configured).unwrap_or_default()
}

pub fn content(host: &dyn Host, stack: &ItemStack) -> Content {
    let Some(saved) = stack.get(&Saved) else { return Content::default() };
    let mut content = Content::default();
    if let Some(Tag::List(entries)) = saved.get(&"camo_stacks".into()) {
        for entry in entries.iter() {
            let at = entry.get("index").and_then(int).and_then(|at| usize::try_from(at).ok()).filter(|at| *at < CAMOS);
            if let (Some(at), Some(Tag::Compound(stack))) = (at, entry.get("stack")) {
                content.camos[at] = ItemStack::from_saved_nbt(host, stack);
            }
        }
    }
    content.stores = stores(&saved);
    content
}

fn stores(saved: &Compound) -> [i32; 4] {
    let mut stores = [0; 4];
    match saved.get(&"modifier_stacks".into()) {
        Some(Tag::IntArray(saved)) => stores.iter_mut().zip(saved.iter()).for_each(|(to, from)| *to = *from),
        Some(Tag::List(saved)) => stores.iter_mut().zip(saved.iter()).for_each(|(to, from)| *to = int(from).unwrap_or(0)),
        _ => {}
    }
    stores
}

fn set_config(stack: &mut ItemStack, config: Config) {
    if config == Config::default() {
        stack.remove(&Configured);
    } else {
        let _ = stack.set(&Configured, config);
    }
}

fn set_content(host: &dyn Host, stack: &mut ItemStack, content: &Content) {
    if *content == Content::default() {
        stack.remove(&Saved);
        return;
    }
    let camos = content.camos.iter().enumerate().filter_map(|(at, stack)| {
        let mut entry = Compound::new();
        entry.insert("index".into(), Tag::Int(at as i32));
        entry.insert("stack".into(), Tag::Compound(stack.as_ref()?.to_saved_nbt(host)?));
        Some(Tag::Compound(entry))
    });
    let mut saved = Compound::new();
    saved.insert("camo_stacks".into(), Tag::List(camos.collect::<Vec<_>>()));
    saved.insert("modifier_stacks".into(), Tag::List(content.stores.map(Tag::Int).to_vec()));
    let _ = stack.set(&Saved, saved);
}

impl Content {
    /// `findFirstNonEmptyCamoSlotAfter`.
    fn next(&self, slot: usize) -> usize {
        (1..CAMOS).map(|by| (slot + by) % CAMOS).find(|at| self.camos[*at].is_some()).unwrap_or(slot)
    }

    /// `updateConfigAfterApplication`: the slot that is used after this one. `random`: from 0 to 1.
    fn after(&self, config: Config, random: f32) -> usize {
        let now = config.slot;
        match MODES[config.mode] {
            "cycling" => self.next(now),
            "auto_increment" if self.camos[now].is_none() => self.next(now),
            "random" => {
                let filled: Vec<usize> = (0..CAMOS).filter(|at| self.camos[*at].is_some()).collect();
                filled.get(((random * filled.len() as f32) as usize).min(filled.len().max(1) - 1)).copied().unwrap_or(now)
            }
            _ => now,
        }
    }
}

/// The block it puts in a frame next, when it has everything for it: `canApplyCamo` and `canApplyModifiers`.
pub fn ready(host: &dyn Host, stack: &ItemStack) -> Option<ItemStack> {
    if !is(host, stack, APPLICATOR) {
        return None;
    }
    let (config, content) = (config(stack), content(host, stack));
    let has = config.applies.iter().zip(content.stores).all(|(on, store)| !on || store != 0);
    content.camos.get(config.slot)?.clone().filter(|_| has)
}

/// It was used: `took` of the block that went in the frame, and `used` of the four things. Gives the applicator as it is now.
pub fn used(host: &mut dyn ServerHost, player: PlayerRef, stack: &ItemStack, took: bool, used: impl FnOnce([bool; 4]) -> [bool; 4]) -> ItemStack {
    let (mut config, mut content) = (config(stack), content(host, stack));
    if took {
        content.camos[config.slot] = content.camos[config.slot].take().and_then(|camo| camo.shrink(1));
    }
    let random = player.entity().level(host).map_or(0.5, |level| crate::acts::random(host, level));
    config.slot = content.after(config, random);
    let put = used([0, 1, 2, 3].map(|at| config.applies[at] && content.stores[at] != 0));
    if !player.has_infinite_materials(host).unwrap_or(false) {
        for (store, put) in content.stores.iter_mut().zip(put) {
            *store -= i32::from(put);
        }
    }
    let mut stack = stack.clone();
    set_config(&mut stack, config);
    set_content(host, &mut stack, &content);
    stack
}

// The window

/// A player who has the window open, on the server.
struct Window {
    /// The place in the hotbar the applicator is in, or [`OFF_HAND`].
    slot: usize,
    /// What it held when it was last looked at: another applicator isn't this one.
    saved: Option<Compound>,
    /// Since when something lies in the last slot, and what.
    since: Option<(i64, Option<usize>, mod_api::ItemKey)>,
}

static OPEN: LazyLock<Mutex<HashMap<u128, Window>>> = LazyLock::new(Default::default);

fn windows() -> MutexGuard<'static, HashMap<u128, Window>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// In place of a slot of the hotbar: the off hand, as the game counts it.
const OFF_HAND: usize = 40;

/// The applicator whose window is open. The original always takes what is in the main hand, so what goes in the window of one in the off
/// hand is lost there. Here it goes in the applicator that opened it: the pack owner said so (map, D106). With one in each hand the off
/// hand never gets its turn.
fn held(host: &dyn Host, player: PlayerRef) -> Option<(usize, ItemStack)> {
    let hand = |hand| host.living(player.entity())?.hand_item(host, hand).filter(|stack| is(host, stack, APPLICATOR));
    match hand(Hand::Main) {
        Some(stack) => Some((player.selected_slot(host)?, stack)),
        None => Some((OFF_HAND, hand(Hand::Off)?)),
    }
}

/// The applicator of an open window, while it is still the same.
fn mine(host: &dyn Host, id: u128) -> Option<(PlayerRef, usize, ItemStack)> {
    let player = host.player(id)?;
    let (slot, stack) = held(host, player)?;
    let same = windows().get(&id).is_some_and(|window| window.slot == slot && window.saved == stack.get(&Saved));
    same.then_some((player, slot, stack))
}

fn write(host: &mut dyn ServerHost, id: u128, player: PlayerRef, slot: usize, stack: ItemStack) {
    if let Some(window) = windows().get_mut(&id) {
        window.saved = stack.get(&Saved);
    }
    if slot == OFF_HAND {
        if let Some(living) = host.living(player.entity())
            && let Err(error) = living.set_hand_item(host, Hand::Off, Some(stack)) {
                say!("[{}] couldn't change a camo applicator: {error:?}", crate::ID);
            }
    } else if let Err(error) = player.set_inventory_slot(host, slot as u32, Some(stack)) {
        say!("[{}] couldn't change a camo applicator: {error:?}", crate::ID);
    }
}

/// The window opens: what its own slots show.
pub fn opened(host: &dyn Host, id: u128) -> Option<Vec<Option<ItemStack>>> {
    let (slot, stack) = held(host, host.player(id)?)?;
    windows().insert(id, Window { slot, saved: stack.get(&Saved), since: None });
    Some(content(host, &stack).camos.into_iter().chain([None]).collect())
}

pub fn closed(id: u128) {
    windows().remove(&id);
}

/// The player clicked: what is in the slots now goes in the applicator.
pub fn save(host: &mut dyn ServerHost, id: u128, slots: Vec<Option<ItemStack>>) {
    let Some((player, slot, mut stack)) = mine(host, id) else { return };
    let mut content = content(host, &stack);
    let before = content.clone();
    for (to, from) in content.camos.iter_mut().zip(slots) {
        *to = from;
    }
    if content != before {
        set_content(host, &mut stack, &content);
        write(host, id, player, slot, stack);
    }
}

/// Every tick of an open window: `tryIngestModifierItem`. `None`: it closes. Otherwise what is left in the last slot.
pub fn tick(host: &mut dyn ServerHost, id: u128, input: Option<ItemStack>) -> Option<Option<ItemStack>> {
    let (player, slot, mut stack) = mine(host, id)?;
    let Some(input) = input else {
        if let Some(window) = windows().get_mut(&id) {
            window.since = None;
        }
        return Some(None);
    };
    let now = player.entity().level(host).and_then(|level| level.game_time(host)).unwrap_or(0);
    let kind = entity::modifier_of(host, &input);
    let (since, kind) = {
        let mut windows = windows();
        let window = windows.get_mut(&id)?;
        let since = window.since.filter(|(_, _, item)| *item == input.item()).unwrap_or((now, kind, input.item()));
        window.since = Some(since);
        (since.0, since.1)
    };
    let Some(kind) = kind.filter(|_| (now - since) % EVERY == 0) else { return Some(Some(input)) };
    let mut content = content(host, &stack);
    let takes = (MOST - content.stores[kind]).min(AT_ONCE).min(input.count() as i32);
    if takes <= 0 {
        return Some(Some(input));
    }
    content.stores[kind] += takes;
    set_content(host, &mut stack, &content);
    write(host, id, player, slot, stack);
    let left = input.shrink(takes as u32);
    if left.is_none()
        && let Some(window) = windows().get_mut(&id)
    {
        window.since = None;
    }
    Some(left)
}

/// What a player changes beside the slots: the original's three messages.
#[derive(PayloadCodec, Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Mode(i32),
    Slot(i32),
    Apply { kind: i32, on: bool },
}

pub static CHANGES: OnceLock<ToServer<Change>> = OnceLock::new();

impl Change {
    fn change(self, config: &mut Config) -> Option<()> {
        let within = |at: i32, most: usize| usize::try_from(at).ok().filter(|at| *at < most);
        match self {
            // `Mode.BY_ID` and `FrameModifier.BY_ID` go round.
            Self::Mode(mode) => config.mode = mode.rem_euclid(MODES.len() as i32) as usize,
            Self::Slot(slot) => config.slot = within(slot, CAMOS)?,
            Self::Apply { kind, on } => config.applies[kind.rem_euclid(4) as usize] = on,
        }
        Some(())
    }
}

fn changed(host: &mut dyn ServerHost, id: u128, change: Change) {
    let Some((player, slot, mut stack)) = mine(host, id) else { return };
    let mut config = config(&stack);
    if change.change(&mut config).is_some() {
        set_config(&mut stack, config);
        write(host, id, player, slot, stack);
    }
}

pub struct Applicator;

pub fn register(registrar: &mut dyn Registrar) {
    let applicator = registrar.item_key(APPLICATOR);
    registrar.item_part(applicator, Applicator);
    registrar.menu_part(MENU, Applicator);
    let mut payloads = registrar.payload_handlers();
    let said = |error: &dyn std::fmt::Debug| format!("{error:?}");
    let changes = payloads.registrar(crate::ID).play_to_server_typed::<Change>(PayloadId(format!("{}:camo_applicator", crate::ID)), move |change, cx| {
        let player = cx.player().map_err(|e| said(&e))?;
        changed(cx.server_host().map_err(|e| said(&e))?, player.uuid(), change);
        Ok(())
    });
    let _ = CHANGES.set(changes);
}

/// `CamoApplicatorConfig.TRUE` and `FALSE`.
pub fn truth(on: bool) -> Text {
    let (word, color) = if on { ("true", "green") } else { ("false", "red") };
    colored(Text::translate(format!("value.framedblocks.camo_applicator.{word}"), vec![]), color)
}

#[mod_api::horizon_part]
impl ItemPart for Applicator {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let player = reads(&host).player(event.player)?;
        if player.entity().is_shift_key_down(reads(&host)) != Some(true) {
            return None;
        }
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let menu = host.menu_keys().into_iter().find(|menu| menu.id(host) == MENU)?;
        let title = Text::translate("title.framedblocks.camo_applicator", vec![]);
        if let Err(error) = player.open_mod_menu(host, menu, title, Vec::new(), None, MenuReplace::CloseFirst) {
            say!("[{}] couldn't open a camo applicator: {error:?}", crate::ID);
        }
        Some(swings(host, event.player))
    }

    fn should_cause_reequip_animation(&self, _: &dyn ClientHost, event: &mut ShouldCauseReequipAnimationEvent<'_>) {
        event.reequip = event.slot_changed || event.old.map(ItemStack::item) != Some(event.stack.item());
    }

    fn can_fit_inside_container_items(&self, _: &dyn LoopContext, event: &mut CanFitInsideContainerItemsEvent<'_>) {
        event.fits = event.stack.get(&Saved).is_none_or(|saved| {
            let camos = matches!(saved.get(&"camo_stacks".into()), Some(Tag::List(camos)) if !camos.is_empty());
            !camos && stores(&saved) == [0; 4]
        });
    }

    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let (config, content) = (config(event.stack), content(host, event.stack));
        let gold = |name: &str, value: Text| colored(Text::translate(format!("desc.framedblocks.camo_applicator.{name}"), vec![value]), "gold");
        let mode = Text::translate(format!("desc.framedblocks.camo_applicator.mode.{}", MODES[config.mode]), vec![]);
        line(event, gold("mode", colored(mode, "white")));
        let chosen = content.camos.get(config.slot).and_then(Option::as_ref).map(|stack| {
            let name = host.hover_name_text(&ItemStack::of(stack.item())).unwrap_or_else(|_| Text::literal(""));
            let count = Text::literal(stack.count().to_string());
            colored(Text::translate("desc.framedblocks.camo_applicator.selected.value", vec![count, name]), "white")
        });
        let chosen = chosen.unwrap_or_else(|| {
            let mut style = TextStyle::default();
            (style.color, style.italic) = (Some("red".into()), Some(true));
            Text::translate("desc.framedblocks.camo_applicator.selected.empty", vec![]).with_style(style)
        });
        line(event, gold("selected", chosen));
        for (name, on) in ["glowstone", "phantom_paste", "reinforcement", "glow_paste"].iter().zip(config.applies) {
            line(event, gold(&format!("modifier.{name}"), truth(on)));
        }
    }
}

#[mod_api::horizon_part]
impl MenuPart for Applicator {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        match event.container {
            MenuContainer::Main if event.slot < CAMOS => event.may_place = entity::makes_camo(host, event.stack),
            MenuContainer::Main => event.may_place = entity::modifier_of(host, event.stack).is_some(),
            MenuContainer::Player => event.may_place &= !locked(host, event.context.player, event.slot),
            _ => {}
        }
    }

    fn menu_slot_pickup(&self, host: &dyn Host, event: &mut MenuSlotPickupEvent<'_>) {
        event.may_pickup &= !(event.container == MenuContainer::Player && locked(host, event.context.player, event.slot));
    }

    fn menu_screen(&self, _: &dyn ClientHost, _: &mut MenuScreenEvent<'_>) -> Option<Screen> {
        Some(crate::applicator_screen::layout())
    }

    fn menu_screen_draw(&self, host: &dyn ClientHost, event: &mut MenuScreenDrawEvent<'_>) {
        crate::applicator_screen::draw(host, event);
    }
}

/// The applicator itself stays where it is.
fn locked(host: &dyn Host, player: Option<u128>, slot: usize) -> bool {
    let Some(id) = player else { return false };
    let known = windows().get(&id).map(|window| window.slot);
    known.or_else(|| held(host, host.player(id)?).map(|(slot, _)| slot)) == Some(slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_saved_as_the_original_does() {
        let config = Config { mode: 3, slot: 15, applies: [true, false, false, true] };
        assert_eq!(Configured.decode(&Configured.encode(config)), Some(config));
        let mut tag = Configured.encode(config);
        if let Tag::Compound(tag) = &mut tag {
            tag.remove(&"apply_glowPaste".into());
        }
        assert_eq!(Configured.decode(&tag), None);
    }

    #[test]
    fn the_next_slot() {
        let stone = ItemStack::new(mod_api::__private::parts_installation::item_key(1), 3);
        let mut content = Content::default();
        content.camos[2] = stone.clone();
        content.camos[9] = stone;
        let after = |mode, slot, random| content.after(Config { mode, slot, applies: [false; 4] }, random);
        assert_eq!([after(0, 2, 0.0), after(1, 2, 0.0), after(2, 2, 0.0), after(2, 9, 0.0)], [2, 2, 9, 2]);
        assert_eq!([after(0, 5, 0.0), after(1, 5, 0.0), after(1, 12, 0.0)], [5, 9, 2]);
        assert_eq!([after(3, 5, 0.0), after(3, 5, 0.99), after(3, 5, 1.0)], [2, 9, 9]);
        assert_eq!(Content::default().after(Config { mode: 3, slot: 5, applies: [false; 4] }, 0.5), 5);
        assert_eq!(Content::default().next(5), 5);
    }

    #[test]
    fn only_what_there_is_can_be_chosen() {
        let mut config = Config::default();
        assert_eq!(Change::Slot(16).change(&mut config), None);
        assert_eq!(Change::Slot(-1).change(&mut config), None);
        assert_eq!(config, Config::default());
        assert_eq!(Change::Apply { kind: 3, on: true }.change(&mut config), Some(()));
        assert_eq!(config.applies, [false, false, false, true]);
        // These two go round
        assert_eq!(Change::Mode(-1).change(&mut config), Some(()));
        assert_eq!(Change::Apply { kind: 4, on: true }.change(&mut config), Some(()));
        assert_eq!((config.mode, config.applies), (3, [true, false, false, true]));
    }
}
