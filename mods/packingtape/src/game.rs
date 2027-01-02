//! The rules of `rules.rs`, in the game.
use std::cell::RefCell;
use std::collections::BTreeMap;

use mod_api::{
    BlockEntityRef, BlockKey, BlockState, BlockUpdateFlags, Compound, Hand, Host, HostBlockStates, Identifier, ItemKey,
    ItemStack, LevelRef, MenuRef, MenuSlotBacking, PlayerRef, ServerHost, Tag, Text,
};

use crate::contents::{Block, Package};
use crate::rules::{self, OFF_HAND, PACKAGE, Packed, Pos, World};
use crate::{apart, settings};

/// A level the server plays now.
pub struct Level<'a> {
    pub host: &'a mut dyn ServerHost,
    pub level: LevelRef,
}

pub fn state_of(host: &dyn Host, block: &Block) -> Option<BlockState> {
    let Tag::Compound(nbt) = block.write() else { return None };
    host.block_state_from_nbt(&nbt)
}

pub fn block_of(host: &dyn Host, state: BlockState) -> Option<Block> {
    Block::read(&host.block_state_nbt(state)?)
}

/// A saved block as the game saves it, with all its properties. None when the game doesn't know it.
///
/// Asked for every package that a player carries, every tick, and for thousands at once when a command makes them. So
/// each thread remembers the last few. Which blocks there are never changes while the game runs.
pub fn whole(host: &dyn Host, block: &Compound) -> Option<Compound> {
    const MOST: usize = 16;
    thread_local! {
        static KNOWN: RefCell<Vec<(Compound, Option<Compound>)>> = const { RefCell::new(Vec::new()) };
    }
    if let Some(known) = KNOWN.with_borrow(|all| all.iter().find(|(of, _)| of == block).map(|(_, whole)| whole.clone())) {
        return known;
    }
    let whole = host.block_state_from_nbt(block).and_then(|state| host.block_state_nbt(state));
    KNOWN.with_borrow_mut(|all| {
        if all.len() == MOST {
            all.remove(0);
        }
        all.push((block.clone(), whole.clone()));
    });
    whole
}

pub fn item(host: &dyn Host, id: &str) -> Option<ItemKey> {
    host.item_key(&Identifier::parse(id).ok()?)
}

fn warn(what: &str, error: impl std::fmt::Debug) {
    say!("[{}] {what}: {error:?}", crate::MOD_ID);
}

impl Level<'_> {
    fn state(&self, block: &Block) -> Option<BlockState> {
        state_of(self.host, block)
    }
    fn key(&self, block: &Block) -> Option<BlockKey> {
        Some(self.state(block)?.block())
    }
    fn entity(&self, pos: Pos) -> Option<BlockEntityRef> {
        self.host.block_entity(self.level, pos)
    }
    fn put(&mut self, pos: Pos, block: &Block, flags: BlockUpdateFlags) {
        let Some(state) = self.state(block) else { return };
        let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS | flags;
        if let Err(error) = self.level.set_block(self.host, pos, state, flags) {
            warn("couldn't set a block", error);
        }
    }
    /// The menus that players have open on the block here. Horizon 0342a42 leaves them open when another block that keeps
    /// something takes its place. Java closes them.
    fn open_menus(&self, pos: Pos) -> Vec<MenuRef> {
        let host = &*self.host;
        let is_here = |menu: &MenuRef| {
            (0..menu.slot_count(host).unwrap_or(0)).any(|slot| {
                let of = menu.slot_backing(host, slot);
                matches!(of, Some(MenuSlotBacking::BlockEntity { level, pos: at, .. }) if level == self.level && at == pos)
            })
        };
        let menus = host.players().server_players().into_iter().filter_map(|player| player.container_menu(host));
        menus.filter(is_here).collect()
    }
    /// Puts a package's contents in the block entity here.
    pub fn keep(&mut self, pos: Pos, package: Package) -> bool {
        let Some(entity) = self.entity(pos) else { return false };
        let mut saved = entity.data(self.host).unwrap_or_default();
        package.put_in(&mut saved);
        entity.replace_data_quiet(self.host, saved).inspect_err(|error| warn("couldn't fill a package", error)).is_ok()
    }
}

impl World for Level<'_> {
    fn block(&self, pos: Pos) -> Option<Block> {
        block_of(self.host, self.level.block_state(self.host, pos)?)
    }
    fn known(&self, saved: &Compound) -> Option<Block> {
        block_of(self.host, self.host.block_state_from_nbt(saved)?)
    }
    fn kind(&self, block: &Block) -> Option<String> {
        let kind = self.host.block_states().block_entity_type(self.state(block)?);
        // Horizon says that a pot and a comparator have none. Theirs are called like the block.
        kind.or_else(|| apart::is(&block.id).then(|| block.id.clone()))
    }
    fn is_air(&self, block: &Block) -> bool {
        self.state(block).and_then(|state| self.host.block_states().is_air(state)) == Some(true)
    }
    fn values(&self, block: &Block, property: &str) -> Vec<String> {
        let properties = self.key(block).and_then(|block| self.host.block_states().definition(block));
        let found = properties.into_iter().flatten().find(|other| other.name == property);
        found.map(|property| property.values).unwrap_or_default()
    }
    /// Asked from the block's side: in a region `host.block_in_tag` doesn't know what packs and mods put in a tag.
    fn block_in_tag(&self, block: &Block, tag: &str) -> bool {
        let tags = self.host.tags();
        let tag = Identifier::parse(tag).ok().and_then(|tag| tags.key(&tag));
        let all = self.key(block).and_then(|block| tags.block_tags(block)).unwrap_or_default();
        tag.is_some_and(|tag| all.contains(&tag))
    }
    fn kind_in_tag(&self, kind: &str, tag: &str) -> bool {
        let tags = self.host.tags();
        let tag = Identifier::parse(tag).ok().and_then(|tag| tags.key(&tag));
        tag.is_some_and(|tag| tags.block_entity_type_tags(kind).is_some_and(|all| all.contains(&tag)))
    }
    fn saved(&self, pos: Pos) -> Compound {
        let mut saved = self.entity(pos).and_then(|entity| entity.data(self.host)).unwrap_or_default();
        for (name, tag) in apart::saved(pos).unwrap_or_default() {
            saved.entry(name).or_insert(tag);
        }
        saved
    }
    fn wrap(&mut self, pos: Pos, package: Package) -> bool {
        let open = self.open_menus(pos);
        self.put(pos, &Block { id: PACKAGE.into(), ..Block::default() }, BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS);
        for menu in open {
            menu.close_container(self.host);
        }
        self.block(pos).is_some_and(|block| block.id == PACKAGE) && self.keep(pos, package)
    }
    fn set(&mut self, pos: Pos, block: &Block) {
        self.put(pos, block, BlockUpdateFlags::NONE);
    }
    fn unwrap(&mut self, pos: Pos, block: &Block) {
        let flags = BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS | BlockUpdateFlags::SUPPRESS_DROPS;
        self.put(pos, block, flags);
    }
    fn clear(&mut self, pos: Pos) {
        self.set(pos, &Block { id: "minecraft:air".into(), ..Block::default() });
    }
    fn fill(&mut self, pos: Pos, kept: Compound) {
        let is_apart = self.block(pos).is_some_and(|block| apart::is(&block.id));
        if is_apart {
            apart::fill(pos, kept.clone());
        }
        match self.entity(pos) {
            Some(entity) => {
                if let Err(error) = entity.merge_data(self.host, kept) {
                    warn("couldn't fill what was unpacked", error);
                }
            }
            None if is_apart => {}
            None => warn("nothing to fill at", pos),
        }
    }
}

/// How a try to pack something ended.
pub enum Used {
    Done,
    Nothing,
    Failed,
}

pub fn needs_paper() -> Text {
    Text::translate("text.packingtape.tape.requires_paper", vec![])
}

pub fn is_paper(host: &dyn Host, stack: &ItemStack) -> bool {
    Some(stack.item()) == item(host, "minecraft:paper")
}

/// `BlockState.hasBlockEntity`. For a mod's block Horizon answers what the block it was made from does, so its type is asked
/// too. The game's own pot and comparator have none that Horizon names.
pub fn keeps_something(host: &dyn Host, state: BlockState) -> bool {
    let states = host.block_states();
    states.has_block_entity(state) == Some(true) || states.block_entity_type(state).is_some()
}

/// A player uses tape on a block that keeps something (`TapeItem.useOn`, on the server).
pub fn use_tape(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, tape: &ItemStack, pos: Pos) -> Used {
    let Some(level) = player.entity().level(host) else { return Used::Nothing };
    let settings = settings::get();
    let free = player.has_infinite_materials(host).unwrap_or(false);
    let mut slots: BTreeMap<u32, ItemStack> = player.inventory_slots(host).unwrap_or_default().into_iter().collect();
    let mut paper: BTreeMap<u32, u32> = BTreeMap::new();
    if !free && settings.paper {
        paper.extend(slots.iter().filter(|(_, stack)| is_paper(host, stack)).map(|(slot, stack)| (*slot, stack.count())));
        if paper.is_empty() {
            say(host, player, needs_paper());
            return Used::Failed;
        }
    }
    match rules::pack(&mut Level { host, level }, pos, settings) {
        Packed::Refused => return Used::Nothing,
        Packed::TooBig(bytes) => {
            let numbers = [bytes.to_string(), settings.size.to_string()].map(Text::literal);
            let mut text = Text::translate("text.packingtape.tape.too_big", numbers.into());
            text.style.color = Some("red".into());
            say(host, player, text);
            return Used::Failed;
        }
        Packed::Done => {}
    }
    if free {
        return Used::Done;
    }
    if !paper.is_empty() {
        rules::use_paper(&mut paper);
    }
    for (slot, count) in paper {
        let Some(old) = slots.get(&slot) else { continue };
        if old.count() != count {
            let left = old.clone().shrink(old.count() - count);
            put(host, player, slot, left.clone());
            match left {
                Some(left) => slots.insert(slot, left),
                None => slots.remove(&slot),
            };
        }
    }
    let held = match hand {
        Hand::Off => OFF_HAND,
        Hand::Main => player.selected_slot(host).unwrap_or_default() as u32,
    };
    let used = rules::after_use(tape.damage(), settings.uses).and_then(|damage| worn(tape, damage, settings.uses));
    if tape.count() > 1 {
        // The used one looks for a place while the rest is still in the hand.
        if let Some(used) = used {
            match (0..36).find(|slot| !slots.contains_key(slot)) {
                Some(slot) => put(host, player, slot, Some(used)),
                None => {
                    let dropped = host.living(player.entity()).map(|living| living.drop(host, used, false, false));
                    if let Some(Err(error)) = dropped {
                        warn("couldn't drop a used roll", error);
                    }
                }
            }
        }
        put(host, player, held, tape.clone().shrink(1));
    } else {
        put(host, player, held, used);
    }
    Used::Done
}

/// One roll with this damage. Horizon refuses a stack that wears out and can hold more than one, so a used roll says
/// that it can't.
fn worn(tape: &ItemStack, damage: u32, uses: i32) -> Option<ItemStack> {
    let mut one = tape.clone();
    one.set_count(1).ok()?;
    let patch = [
        ("minecraft:max_stack_size", Tag::Int(1)),
        ("minecraft:max_damage", Tag::Int(uses)),
        ("minecraft:damage", Tag::Int(damage as i32)),
    ];
    let patch: Compound = patch.into_iter().map(|(name, tag)| (name.into(), tag)).collect();
    one.apply_components(&patch).inspect_err(|error| warn("couldn't wear a roll", error)).ok()?;
    Some(one)
}

fn put(host: &mut dyn ServerHost, player: PlayerRef, slot: u32, stack: Option<ItemStack>) {
    let done = match stack {
        Some(stack) => player.update_inventory_slot(host, slot, stack),
        None => player.set_inventory_slot(host, slot, None),
    };
    if let Err(error) = done {
        warn("couldn't change a slot", error);
    }
}

fn say(host: &mut dyn ServerHost, player: PlayerRef, text: Text) {
    if let Err(error) = player.action_bar(host, text) {
        warn("couldn't tell a player", error);
    }
}
