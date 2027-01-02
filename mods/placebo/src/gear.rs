//! `GearSetRegistry`: what mobs wear and hold, in the data packs' `placebo/gear_sets`.
use std::sync::Arc;

use mod_api::{EquipmentSlot, Identifier, ItemStack, LivingRef, ServerHost, serde_json::Value};

use crate::{
    registry::{Facts, Registry, Set, field, full, whole, within},
    weighted::{self, Chance, Lucky},
};

/// `WeightedItemStack`.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// What an item is made of, in Minecraft's own words. `None` takes away what's there.
    pub stack: Option<Value>,
    pub weight: i32,
    /// Below 0 it stays what it was.
    pub drop_chance: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GearSet {
    pub weight: i32,
    pub quality: f32,
    /// In the order of [`SLOTS`].
    pieces: [Vec<Piece>; 6],
}

/// The slots, what they're called in a file, and in a mob's saved data.
const SLOTS: [(EquipmentSlot, &str, &str); 6] = [
    (EquipmentSlot::MainHand, "mainhands", "mainhand"),
    (EquipmentSlot::OffHand, "offhands", "offhand"),
    (EquipmentSlot::Feet, "boots", "feet"),
    (EquipmentSlot::Legs, "leggings", "legs"),
    (EquipmentSlot::Chest, "chestplates", "chest"),
    (EquipmentSlot::Head, "helmets", "head"),
];

pub static GEAR_SETS: Registry<GearSet> = Registry::new("placebo:gear_sets", GearSet::read).checked(weighted::check);

fn weight(value: &Value) -> Result<i32, String> {
    let weight = field(value, "weight").ok_or_else(|| format!("No key weight in {value}"))?;
    let weight = whole(weight).ok_or_else(|| format!("Not a number: {weight}"))?;
    if weight < 0 { Err(format!("Value must be non-negative: {weight}")) } else { Ok(weight) }
}

fn number(value: &Value, key: &str, usual: f32) -> Result<f32, String> {
    field(value, key).map_or(Ok(usual), |number| number.as_f64().map(|number| number as f32).ok_or_else(|| format!("Not a number: {number}")))
}

/// `OptionalTemplateCodec`: an item that may also be nothing, or one that isn't there, when the file says so.
pub fn optional_stack(value: &Value, facts: &dyn Facts) -> Result<Option<Value>, String> {
    let id = value.get("id").and_then(Value::as_str).ok_or_else(|| format!("No key id in {value}"))?;
    let id = full(id);
    let optional = match field(value, "optional") {
        None => false,
        Some(optional) => optional.as_bool().ok_or_else(|| format!("Not a boolean: {optional}"))?,
    };
    if id == "minecraft:air" || !facts.item(&id) {
        // Its parts must be right all the same.
        if let Some(parts) = field(value, "components")
            && !facts.parts(&"minecraft:stone".into(), parts)
        {
            return Err(format!("Not an item: {value}"));
        }
        return if optional { Ok(None) } else { Err(format!("Failed to read non-optional item id {id}")) };
    }
    let mut stack = value.clone();
    if let Some(fields) = stack.as_object_mut() {
        fields.retain(|key, value| key == "components" && !value.is_null());
        fields.insert("id".into(), id.into());
        // A count that isn't right counts as 1.
        let count = value.get("count").and_then(whole).unwrap_or(1);
        fields.insert("count".into(), if (1..=99).contains(&count) { count } else { 1 }.into());
    }
    if facts.stack(&stack) { Ok(Some(stack)) } else { Err(format!("Not an item: {value}")) }
}

impl Piece {
    pub fn read(value: &Value, facts: &dyn Facts) -> Result<Self, String> {
        let stack = field(value, "stack").ok_or_else(|| format!("No key stack in {value}"))?;
        Ok(Self { stack: optional_stack(stack, facts)?, weight: weight(value)?, drop_chance: number(value, "drop_chance", -1.0)? })
    }

    /// Puts it on somebody who is in the world already: that's how the chance to drop it can be set.
    pub fn apply(&self, host: &mut dyn ServerHost, living: LivingRef, slot: EquipmentSlot) {
        let stack: Option<ItemStack> = self.stack.as_ref().and_then(|stack| {
            host.item_from_json(&stack.to_string()).unwrap_or_else(|error| {
                log::error!("Couldn't make {stack}: {error:?}");
                None
            })
        });
        if let Err(error) = living.set_equipment(host, slot, stack) {
            log::error!("Couldn't put on {:?}: {error:?}", self.stack);
        }
        let name = SLOTS.iter().find(|(one, ..)| *one == slot).map(|(.., name)| name);
        // `Mob.setDropChance`. Nobody else has such a chance.
        let kind = living.entity().kind(host).map(|kind| kind.id(host).to_string()).unwrap_or_default();
        if self.drop_chance >= 0.0
            && !["minecraft:player", "minecraft:armor_stand", "minecraft:mannequin"].contains(&&*kind)
            && let Some(name) = name
            && let Some(uuid) = living.entity().uuid(host)
        {
            let uuid = uuid_text(uuid);
            host.commands().run_command(&format!("data modify entity {uuid} drop_chances.{name} set value {:?}f", self.drop_chance));
        }
    }
}

pub(crate) fn uuid_text(uuid: u128) -> String {
    let hex = format!("{uuid:032x}");
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

impl GearSet {
    fn read(value: &Value, facts: &dyn Facts) -> Result<Self, String> {
        let list = |key: &str| match field(value, key) {
            None => Ok(Vec::new()),
            Some(Value::Array(pieces)) => pieces.iter().map(|piece| Piece::read(piece, facts)).collect::<Result<_, _>>(),
            Some(other) => Err(format!("Not a list: {other}")),
        };
        let [mainhands, offhands, boots, leggings, chestplates, helmets] = SLOTS.map(|(_, name, _)| list(name));
        let quality = within(number(value, "quality", 0.0)?, 0.0, f32::MAX)?;
        Ok(Self { weight: weight(value)?, quality, pieces: [mainhands?, offhands?, boots?, leggings?, chestplates?, helmets?] })
    }

    /// What may go in a slot.
    pub fn pieces(&self, slot: EquipmentSlot) -> &[Piece] {
        SLOTS.iter().position(|(one, ..)| *one == slot).map_or(&[], |place| &self.pieces[place])
    }

    /// One piece in every slot that has any.
    pub fn apply(&self, host: &mut dyn ServerHost, living: LivingRef, random: &mut (impl Chance + ?Sized)) {
        for ((slot, ..), pieces) in SLOTS.iter().zip(&self.pieces) {
            if let Some(piece) = weighted::pick(random, pieces.iter().map(|piece| (piece, piece.weight))) {
                piece.apply(host, living, *slot);
            }
        }
    }
}

impl Lucky for GearSet {
    fn weight(&self) -> i32 {
        self.weight
    }

    fn quality(&self) -> f32 {
        self.quality
    }
}

/// `getRandomSet`: one of the sets in `only`, or of all when that's empty.
pub fn random_set(random: &mut (impl Chance + ?Sized), luck: f32, only: Option<&Set>) -> Option<Arc<GearSet>> {
    let sets = GEAR_SETS.now();
    match only.filter(|only| !only.ids(&sets).is_empty()) {
        Some(only) => weighted::pick_from_set(&sets, only, random, luck),
        None => weighted::pick_from(&sets, random, luck, |_: &Identifier, _| true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Trusted;
    use mod_api::serde_json::json;

    #[test]
    fn a_whole_set() {
        let set = GearSet::read(
            &json!({"weight": 5, "quality": 1.5, "helmets": [
                {"stack": {"id": "iron_helmet"}, "weight": 3, "drop_chance": 0.5},
                {"stack": {"id": "minecraft:air", "optional": true}, "weight": 1}]}),
            &Trusted,
        )
        .unwrap();
        assert_eq!(set.weight_with(2.0), 8);
        let helmets = set.pieces(EquipmentSlot::Head);
        assert_eq!(helmets[0].stack, Some(json!({"id": "minecraft:iron_helmet", "count": 1})));
        assert_eq!((helmets[1].stack.clone(), helmets[1].drop_chance), (None, -1.0));
        assert!(set.pieces(EquipmentSlot::Feet).is_empty());
    }

    #[test]
    fn what_a_set_may_not_say() {
        for wrong in [
            json!({}),
            json!({"weight": -1}),
            json!({"weight": 3000000000u32}),
            json!({"weight": 1, "quality": -1}),
            json!({"weight": 1, "quality": 1e40}),
            json!({"weight": 1, "quality": -0.0}),
            json!({"weight": 1, "boots": [{"stack": {"id": "air"}, "weight": 1}]}),
        ] {
            assert!(GearSet::read(&wrong, &Trusted).is_err(), "{wrong}");
        }
    }

    #[test]
    fn nothing_counts_as_not_there() {
        let set = json!({"weight": 1.9, "quality": null, "boots": null, "helmets": [{"stack": {"id": ":stone", "optional": null, "components": null}, "weight": 4294967297u64, "drop_chance": null}]});
        let set = GearSet::read(&set, &Trusted).unwrap();
        let helmet = &set.pieces(EquipmentSlot::Head)[0];
        assert_eq!((set.weight, set.quality, helmet.weight, helmet.drop_chance), (1, 0.0, 1, -1.0));
        assert_eq!(helmet.stack, Some(json!({"id": "minecraft:stone", "count": 1})));
    }

    #[test]
    fn ids_of_entities() {
        assert_eq!(uuid_text(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef), "01234567-89ab-cdef-0123-456789abcdef");
    }
}
