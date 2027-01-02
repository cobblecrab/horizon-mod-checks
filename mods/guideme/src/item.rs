//! `GuideItem`: an item that opens the guide it names, and looks as that guide wants.
use crate::client::ui::Ui;
use crate::lenient;
use crate::page::ids;
use crate::page::tags::words;
use mod_api::{
    Component, HostSide, InteractionResult, ItemKey, ItemNameEvent, ItemPart, ItemStack,
    ServerHost, Tag, Text, TooltipEvent, UseItemEvent,
};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

pub const ITEM: &str = "guideme:guide";
/// The item's look, which the guide decides about (`GuideItemDispatchUnbaked`).
pub const LOOK: &str = "guideme:guide";
/// The name of the usual look in `items/guide.json`.
pub const BASE: &str = "base";

/// `GUIDE_ID_COMPONENT`.
pub struct GuideId;

pub const GUIDE_ID: GuideId = GuideId;

impl Component for GuideId {
    type Value = String;
    fn id(&self) -> &str {
        "guideme:guide_id"
    }
    fn decode(&self, value: &Tag) -> Option<String> {
        match value {
            Tag::String(id) => ids::read(&id.to_string_lossy()).ok(),
            _ => None,
        }
    }
    fn encode(&self, value: String) -> Tag {
        Tag::String(value.as_str().into())
    }
}

/// For the mixin: how `Identifier.CODEC` keeps the guide that a command names, or what is wrong with it.
pub fn kept(guide: &Tag) -> Result<Tag, String> {
    let Tag::String(guide) = guide else {
        return Err("Not a string".to_owned());
    };
    let guide = guide.to_string_lossy();
    match ids::read(&guide) {
        Ok(guide) => Ok(Tag::String(guide.as_str().into())),
        Err(_) => {
            // `Identifier.read` and the two errors of `Identifier` itself.
            let (space, path) = guide.split_once(':').unwrap_or(("minecraft", &guide));
            let space = if space.is_empty() { "minecraft" } else { space };
            let fits = |c: char| c.is_ascii_digit() || c.is_ascii_lowercase() || "_.-".contains(c);
            let wrong = match space != ".." && space.chars().all(fits) {
                true => "[a-z0-9/._-] character in path of location",
                false => "[a-z0-9_.-] character in namespace of identifier",
            };
            Err(format!(
                "Not a valid resource location: {guide} Non {wrong}: {space}:{path}"
            ))
        }
    }
}

/// `Guides.createGuideItem`.
pub fn of(item: ItemKey, guide: &str) -> ItemStack {
    let mut stack = ItemStack::of(item);
    if stack.set(&GUIDE_ID, guide.to_owned()).is_err() {
        say!("[guideme] couldn't keep {guide} in an item");
    }
    stack
}

/// `ItemInvalidGuideId` with the name in it.
pub fn unknown(guide: &str) -> Text {
    Text::translate(
        "guideme.guidebook.ItemInvalidGuideId",
        vec![Text::literal(guide)],
    )
}

/// `placeItemBackInInventory` for one of an item. The same item with room for it comes first, held, in the other hand and
/// then anywhere, after that an empty place, and else it lands before the player's feet.
pub fn give(host: &mut dyn ServerHost, player: mod_api::PlayerRef, stack: ItemStack) {
    const PLACES: u32 = 36;
    const OTHER_HAND: u32 = 40;
    let Some(slots) = player.inventory_slots(host) else {
        return;
    };
    let most = host.max_stack_size(stack.item()).unwrap_or(1);
    let there: HashMap<u32, &ItemStack> =
        slots.iter().map(|(slot, stack)| (*slot, stack)).collect();
    let fits = |slot: &u32| {
        there.get(slot).is_some_and(|old| {
            old.same_item(&stack) && old.same_components(&stack) && most > 1 && old.count() < most
        })
    };
    let held = player.selected_slot(host).map(|slot| slot as u32);
    let room = held
        .into_iter()
        .chain([OTHER_HAND])
        .chain(0..PLACES)
        .find(fits);
    let slot = room.or_else(|| (0..PLACES).find(|slot| !there.contains_key(slot)));
    if let Some(slot) = slot {
        let count = there.get(&slot).map_or(0, |old| old.count()) + 1;
        let mut put = there
            .get(&slot)
            .map_or_else(|| stack.clone(), |old| (*old).clone());
        if put.set_count(count).is_ok() && player.set_inventory_slot(host, slot, Some(put)).is_ok()
        {
            return;
        }
    }
    if let Err(error) = player.drop_stack(host, stack, false) {
        say!("[guideme] couldn't drop a guide: {error:?}");
    }
}

/// What the item does.
pub struct GuideItem(pub Arc<Ui>);

#[mod_api::horizon_part]
impl ItemPart for GuideItem {
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let Some(guide) = event.stack.get(&GUIDE_ID) else {
            if let HostSide::Server(host) = host
                && let Some(player) = host.player(event.player)
                && let Err(error) = player.tell(host, words("ItemNoGuideId"))
            {
                say!("[guideme] a player wasn't told: {error:?}");
            }
            return Some(InteractionResult::Fail);
        };
        if let HostSide::Client(host) = host
            && self.0.open_by_name(host, &guide, None)
        {
            return Some(InteractionResult::Consume);
        }
        Some(InteractionResult::Success)
    }

    fn item_name(&self, _: &dyn mod_api::Host, event: &mut ItemNameEvent<'_>) {
        let Some(guide) = event.stack.get(&GUIDE_ID) else {
            return;
        };
        if let Some(name) = self
            .0
            .guides()
            .all
            .get(&*guide)
            .and_then(|guide| guide.item.name.clone())
        {
            *event.name = Some(name);
        }
    }

    fn tooltip(&self, _: &dyn mod_api::ClientHost, event: &mut TooltipEvent<'_>) {
        let Some(guide) = event.stack.get(&GUIDE_ID) else {
            return;
        };
        match self.0.guides().all.get(&*guide) {
            Some(guide) => event.lines.extend(
                guide
                    .item
                    .tooltip
                    .iter()
                    .cloned()
                    .map(|line| (line, u32::MAX)),
            ),
            None => {
                // The original forgets to say which name it is about, so the line ends in `%s`.
                let mut line = words("ItemInvalidGuideId");
                line.style.color = Some("red".to_owned());
                event.lines.push((line, u32::MAX));
            }
        }
    }
}

/// `GuideItemDispatchModel`: which of the looks in [`looks`] a guide has.
pub fn look(ui: &Ui, stack: &ItemStack) -> String {
    let guides = ui.guides();
    let guide = stack
        .get(&GUIDE_ID)
        .and_then(|guide| guides.all.get(&*guide));
    guide
        .and_then(|guide| guide.item.model.clone())
        .unwrap_or_else(|| BASE.to_owned())
}

/// For the mixin: the looks that the guides in these files want for their item.
pub fn looks<'a>(files: impl Iterator<Item = &'a [u8]>) -> BTreeSet<String> {
    let mut looks = BTreeSet::new();
    for file in files {
        // A file that can't be read is complained about when the guides are.
        let Ok(json) = lenient::read(file) else {
            continue;
        };
        for guide in [&json, &json["neoforge:value"]] {
            looks.extend(
                guide["item_settings"]["model"]
                    .as_str()
                    .and_then(|model| ids::read(model).ok()),
            );
        }
    }
    looks
}
