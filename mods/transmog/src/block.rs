//! The transmogrification table in the world: its name, its fuel, opening it, and the void fragment that turns above it.
use std::collections::BTreeMap;
use std::sync::Mutex;

use mod_api::{
    BlockEntityClientTickEvent, BlockEntityClientTicksEvent, BlockEntityCollectComponentsEvent, BlockEntityEvent,
    BlockEntityPart, BlockEntityRef, BlockEntitySubmitEvent, BlockPart, ClientHost, Compound, Identifier, InteractionResult,
    ItemDisplayContext, ItemKey, ItemPart, ItemStack, LevelSide, MenuPart, MenuReplace, MenuScreenEvent,
    MenuSlotRulesEvent, OnBlockPlacedByEvent, Screen, ServerHost, Tag, Text, UseWithoutItemEvent,
};

use crate::MENU;
use crate::spin::Spin;
use crate::table::{FUEL, LOOK, OUTPUT};

const FUELS: &str = "transmog:transmog_fuels";
const NAME: &str = "CustomName";
const NAMED: &str = "minecraft:custom_name";

/// How much fuel saved data holds: `getByteOr("Fuel", 0)`.
pub fn fuel_in(saved: &Compound) -> i32 {
    match saved.get(&"Fuel".into()) {
        Some(&Tag::Byte(fuel)) => i32::from(fuel),
        Some(&Tag::Short(fuel)) => i32::from(fuel as i8),
        Some(&Tag::Int(fuel)) => i32::from(fuel as i8),
        Some(&Tag::Long(fuel)) => i32::from(fuel as i8),
        Some(&Tag::Float(fuel)) => i32::from(f32::from_bits(fuel).floor() as i32 as i8),
        Some(&Tag::Double(fuel)) => i32::from(f64::from_bits(fuel).floor() as i32 as i8),
        _ => 0,
    }
}

/// What the original keeps of saved data that a command or an item gives a table: its fuel as one byte, and its name.
/// `components` is the game's own part.
pub fn tidy(saved: &mut Compound) {
    saved.retain(|key, _| ["id", "x", "y", "z", "components", "Fuel", NAME].iter().any(|kept| *key == (*kept).into()));
    saved.insert("Fuel".into(), Tag::Byte(fuel_in(saved) as i8));
}

pub struct Table {
    pub fragment: ItemKey,
}

#[mod_api::horizon_part]
impl BlockPart for Table {
    fn use_without_item(&self, host: &mut dyn ServerHost, event: &mut UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        if let Some(player) = host.player(click.player) {
            let table = player.level(host).and_then(|level| host.block_entity(level, click.pos));
            let name = table.and_then(|table| table.data(host)).and_then(|saved| saved.get(&NAME.into()).cloned());
            let title = name.and_then(|name| host.text_from_nbt(&name).ok().flatten());
            let title = title.unwrap_or_else(|| Text::translate("transmog.transmog_container", Vec::new()));
            let menu = host.menu_keys().into_iter().find(|menu| menu.id(host) == MENU)?;
            let _ = player.open_mod_menu(host, menu, title, Vec::new(), Some(click.pos), MenuReplace::CloseFirst);
        }
        Some(InteractionResult::Consume)
    }
}

/// A renamed table keeps its name when it is placed: `applyImplicitComponents`.
pub struct TableItem;

#[mod_api::horizon_part]
impl ItemPart for TableItem {
    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        let name = event.stack.components().and_then(|own| own.as_nbt().get(&NAMED.into()).cloned());
        let Some(level) = event.placer.and_then(|placer| placer.level(host)) else { return };
        let Some(table) = host.block_entity(level, event.pos) else { return };
        let Some(before) = table.data(host) else { return };
        let mut saved = before.clone();
        tidy(&mut saved);
        // Without a name of its own the item takes away the one in its `block_entity_data` too.
        match name {
            Some(name) => saved.insert(NAME.into(), name),
            None => saved.remove(&NAME.into()),
        };
        if let Some(Tag::Compound(others)) = saved.get_mut(&"components".into()) {
            others.remove(&NAMED.into());
            if others.is_empty() {
                saved.remove(&"components".into());
            }
        }
        if saved == before {
            return;
        }
        let _ = table.replace_data_quiet(host, saved);
    }
}

type Spins = BTreeMap<[i32; 3], (BlockEntityRef, Spin, bool)>;
static SPINS: Mutex<Spins> = Mutex::new(BTreeMap::new());

/// After each tick, tables that are gone are forgotten. While the game stands still no table ticks, and none is forgotten.
pub fn forget_gone() {
    let mut spins = SPINS.lock().unwrap();
    if spins.values().any(|(_, _, ticked)| *ticked) {
        spins.retain(|_, (_, _, ticked)| std::mem::take(ticked));
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Table {
    fn block_entity(&self, _: LevelSide, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(Compound::from([("Fuel".into(), Tag::Byte(0))]))
    }

    fn block_entity_collect_components(&self, event: &mut BlockEntityCollectComponentsEvent<'_>) -> Option<Compound> {
        let name = event.entity.nbt.get(&NAME.into())?.clone();
        Some(Compound::from([(NAMED.into(), name)]))
    }

    fn block_entity_client_ticks(&self, _: &dyn ClientHost, event: &mut BlockEntityClientTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_client_tick(&self, _: &mut dyn ClientHost, event: &mut BlockEntityClientTickEvent<'_>) {
        let mut spins = SPINS.lock().unwrap();
        let spin = spins.entry(event.pos).or_insert((event.block_entity, Spin::default(), true));
        if spin.0 != event.block_entity {
            *spin = (event.block_entity, Spin::default(), true);
        }
        spin.1.tick();
        spin.2 = true;
    }

    fn block_entity_submit(&self, _: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let spin = SPINS.lock().unwrap().get(&event.pos).map_or_else(Spin::default, |(_, spin, _)| *spin);
        let Some(mut fragment) = ItemStack::new(self.fragment, 1) else { return };
        let dull = Compound::from([("minecraft:enchantment_glint_override".into(), Tag::Byte(0))]);
        let _ = fragment.apply_components(&dull);
        let draw = &mut *event.draw;
        let partial = draw.partial();
        draw.push();
        draw.translate([0.5, 0.9625 + spin.height(partial), 0.5]);
        draw.scale([0.5; 3]);
        draw.rotate_about([0.0, 1.0, 0.0], -spin.angle(partial).to_degrees(), [0.0; 3]);
        draw.item(&fragment, ItemDisplayContext::None, None, 0);
        draw.pop();
    }
}

/// The window. The game asks here what fits in a slot, on both sides.
pub struct Window;

#[mod_api::horizon_part]
impl MenuPart for Window {
    fn menu_slot_rules(&self, host: &dyn mod_api::Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != mod_api::MenuContainer::Main {
            return;
        }
        match event.slot {
            LOOK => event.max_stack = 1,
            FUEL => {
                let tags = host.tags();
                let fuels = Identifier::try_from(FUELS.to_owned()).ok().and_then(|id| tags.key(&id));
                event.may_place = fuels.and_then(|fuels| tags.is_in_tag(event.stack.item(), fuels)) == Some(true);
            }
            OUTPUT => event.may_place = false,
            _ => {}
        }
    }

    fn menu_screen(&self, _: &dyn ClientHost, _: &mut MenuScreenEvent<'_>) -> Option<Screen> {
        Some(Screen {
            width: 176.0,
            height: 166.0,
            slots: [[38.0, 41.0], [87.0, 41.0], [11.0, 17.0], [145.0, 41.0]].map(Some).to_vec(),
            inventory_y: 84.0,
            inventory_x: 8.0,
            own_labels: true,
            own_background: true,
            recipe_book: None,
            recipe_book_toggle: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_fuel_and_the_name_are_kept() {
        let mut saved = Compound::from([("Fuel".into(), Tag::Int(300)), ("Other".into(), Tag::Byte(1)), (NAME.into(), Tag::String("Mine".into()))]);
        tidy(&mut saved);
        assert_eq!(saved, Compound::from([("Fuel".into(), Tag::Byte(44)), (NAME.into(), Tag::String("Mine".into()))]));
        let mut nothing = Compound::new();
        tidy(&mut nothing);
        assert_eq!(nothing, Compound::from([("Fuel".into(), Tag::Byte(0))]));
    }

    #[test]
    fn fuel_is_read_as_minecraft_does() {
        let fuel = |tag| fuel_in(&Compound::from([("Fuel".into(), tag)]));
        assert_eq!(fuel(Tag::Byte(3)), 3);
        assert_eq!(fuel(Tag::Int(300)), 44);
        assert_eq!(fuel(Tag::Double((-1.5_f64).to_bits())), -2);
        assert_eq!(fuel(Tag::String("3".into())), 0);
        assert_eq!(fuel_in(&Compound::new()), 0);
    }
}
