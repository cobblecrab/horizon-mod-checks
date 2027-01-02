//! What a compass remembers: the original's ten components, under its own names.
use mod_api::{Component, ItemStack, Tag};

use crate::search::Change;

/// The compass is empty, or was made so by using it while crouching.
pub const INACTIVE: i32 = 0;
pub const SEARCHING: i32 = 1;
pub const FOUND: i32 = 2;
pub const NOT_FOUND: i32 = 3;

pub struct Text(&'static str);
pub struct Number(&'static str);
pub struct Switch(&'static str);
pub struct Places(&'static str);

pub const STRUCTURE_ID: Text = Text("explorerscompass:structure_id");
pub const COMPASS_STATE: Number = Number("explorerscompass:compass_state");
pub const FOUND_X: Number = Number("explorerscompass:found_x");
pub const FOUND_Z: Number = Number("explorerscompass:found_z");
pub const SEARCH_RADIUS: Number = Number("explorerscompass:search_radius");
pub const SAMPLES: Number = Number("explorerscompass:samples");
pub const DISPLAY_COORDS: Switch = Switch("explorerscompass:display_coords");
pub const IS_GROUP: Switch = Switch("explorerscompass:is_group");
pub const PREV_POS: Places = Places("explorerscompass:prev_pos");
pub const DAMAGE: Number = Number("explorerscompass:damage");

/// Every name, for the game's registry.
pub const ALL: [&str; 10] = [
    STRUCTURE_ID.0,
    COMPASS_STATE.0,
    FOUND_X.0,
    FOUND_Z.0,
    SEARCH_RADIUS.0,
    SAMPLES.0,
    DISPLAY_COORDS.0,
    IS_GROUP.0,
    PREV_POS.0,
    DAMAGE.0,
];

impl Component for Text {
    type Value = String;
    fn id(&self) -> &str {
        self.0
    }
    fn decode(&self, value: &Tag) -> Option<String> {
        match value {
            Tag::String(text) => Some(text.to_string_lossy()),
            _ => None,
        }
    }
    fn encode(&self, value: String) -> Tag {
        Tag::String(value.as_str().into())
    }
}

/// `Codec.INT` takes any number and cuts it off.
fn whole(tag: &Tag) -> Option<i32> {
    match *tag {
        Tag::Byte(n) => Some(n.into()),
        Tag::Short(n) => Some(n.into()),
        Tag::Int(n) => Some(n),
        Tag::Long(n) => Some(n as i32),
        Tag::Float(bits) => Some(f32::from_bits(bits) as i32),
        Tag::Double(bits) => Some(f64::from_bits(bits) as i32),
        _ => None,
    }
}

impl Component for Number {
    type Value = i32;
    fn id(&self) -> &str {
        self.0
    }
    fn decode(&self, value: &Tag) -> Option<i32> {
        whole(value)
    }
    fn encode(&self, value: i32) -> Tag {
        Tag::Int(value)
    }
}

impl Component for Switch {
    type Value = bool;
    fn id(&self) -> &str {
        self.0
    }
    fn decode(&self, value: &Tag) -> Option<bool> {
        whole(value).map(|n| n as i8 != 0)
    }
    fn encode(&self, value: bool) -> Tag {
        Tag::Byte(value.into())
    }
}

impl Component for Places {
    type Value = Vec<[i32; 3]>;
    fn id(&self) -> &str {
        self.0
    }
    fn decode(&self, value: &Tag) -> Option<Vec<[i32; 3]>> {
        let place = |tag: &Tag| match tag {
            Tag::IntArray(at) => <[i32; 3]>::try_from(&at[..]).ok(),
            Tag::List(at) => {
                let at: Vec<i32> = at.iter().filter_map(whole).collect();
                <[i32; 3]>::try_from(at).ok()
            }
            _ => None,
        };
        match value {
            Tag::List(places) => places.iter().map(place).collect(),
            _ => None,
        }
    }
    fn encode(&self, value: Vec<[i32; 3]>) -> Tag {
        Tag::List(value.into_iter().map(|at| Tag::IntArray(at.to_vec())).collect())
    }
}

/// `getCompassState`: none for a compass that has no state, such as one that was emptied.
pub fn state(stack: &ItemStack) -> Option<i32> {
    stack.get(&COMPASS_STATE).filter(|state| (INACTIVE..=NOT_FOUND).contains(state))
}

pub fn number(stack: &ItemStack, which: &Number) -> i32 {
    stack.get(which).unwrap_or(0)
}

fn put<C: Component>(stack: &mut ItemStack, component: &C, value: C::Value) {
    // Only a value that is too big is refused, and none of these can be.
    if stack.set(component, value).is_err() {
        say!("[explorerscompass] couldn't keep {} in a compass", component.id());
    }
}

/// `clearSearchData`: everything but the wear.
pub fn clear(stack: &mut ItemStack) {
    for number in [COMPASS_STATE, FOUND_X, FOUND_Z, SEARCH_RADIUS, SAMPLES] {
        stack.remove(&number);
    }
    for switch in [IS_GROUP, DISPLAY_COORDS] {
        stack.remove(&switch);
    }
    stack.remove(&STRUCTURE_ID);
    stack.remove(&PREV_POS);
}

/// `search`.
pub fn searching(stack: &mut ItemStack, structure: &str, is_group: bool) {
    clear(stack);
    put(stack, &COMPASS_STATE, SEARCHING);
    put(stack, &STRUCTURE_ID, structure.to_owned());
    put(stack, &IS_GROUP, is_group);
    put(stack, &SEARCH_RADIUS, 0);
    put(stack, &SAMPLES, 0);
}

/// What the search does to its compass (`doWork`, `succeed`, `fail`).
pub fn change(stack: &mut ItemStack, change: &Change) {
    match change {
        Change::Radius(radius) => put(stack, &SEARCH_RADIUS, *radius),
        Change::Found { structure, is_group, x, z, before, samples, display, durability } => {
            clear(stack);
            put(stack, &COMPASS_STATE, FOUND);
            put(stack, &STRUCTURE_ID, structure.clone());
            put(stack, &IS_GROUP, *is_group);
            put(stack, &FOUND_X, *x);
            put(stack, &FOUND_Z, *z);
            put(stack, &PREV_POS, before.clone());
            put(stack, &SAMPLES, *samples);
            put(stack, &DISPLAY_COORDS, *display);
            if *durability > 0 {
                let damage = number(stack, &DAMAGE).wrapping_add(1);
                put(stack, &DAMAGE, damage);
            }
        }
        Change::NotFound { structure, radius, samples } => {
            clear(stack);
            put(stack, &COMPASS_STATE, NOT_FOUND);
            put(stack, &STRUCTURE_ID, structure.clone());
            put(stack, &SEARCH_RADIUS, *radius);
            put(stack, &SAMPLES, *samples);
        }
    }
}

/// `isBroken`. `durability` is `compassDurability`.
pub fn is_broken(stack: &ItemStack, durability: i32) -> bool {
    durability > 0 && number(stack, &DAMAGE) >= durability
}

/// The bar under a worn compass: its width and colour.
pub fn bar(damage: i32, durability: i32) -> Option<(i32, u32)> {
    if durability <= 0 || damage <= 0 {
        return None;
    }
    let left = 1.0 - damage as f32 / durability as f32;
    let width = ((13.0 * left + 0.5).floor() as i32).clamp(0, 13);
    // `Mth.hsvToRgb` between red and green.
    let hue = (left / 3.0).max(0.0) * 6.0;
    let part = hue - hue.floor();
    let [red, green] = if hue < 1.0 { [1.0, 1.0 - (1.0 - part)] } else { [1.0 - part, 1.0] };
    let [red, green] = [red, green].map(|colour: f32| ((colour * 255.0) as u32).min(255));
    Some((width, red << 16 | green << 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Java said for the original's own sums.
    #[test]
    fn the_bar_is_the_originals() {
        let java = [
            (1, 100, 13, 0x05ff00), (10, 100, 12, 0x33ff00), (33, 100, 9, 0xa8ff00), (49, 100, 7, 0xf9ff00), (50, 100, 7, 0xffff00),
            (51, 100, 6, 0xfff900), (66, 100, 4, 0xffad00), (90, 100, 1, 0xff3300), (99, 100, 0, 0xff0500), (100, 100, 0, 0xff0000),
            (150, 100, 0, 0xff0000), (1, 3, 9, 0xaaff00), (2, 3, 4, 0xffa900), (1, 1, 0, 0xff0000), (7, 13, 6, 0xffeb00),
            (1, 26, 13, 0x13ff00), (3, 26, 12, 0x3aff00),
        ];
        for (damage, durability, width, colour) in java {
            assert_eq!(bar(damage, durability), Some((width, colour)), "{damage} of {durability}");
        }
        assert_eq!([bar(0, 100), bar(5, 0)], [None, None]);
    }

    #[test]
    fn a_compass_keeps_what_it_is_told() {
        let mut stack = crate::tests::compass();
        assert_eq!((state(&stack), number(&stack, &FOUND_X)), (None, 0));
        let places = vec![[1, 0, -2], [30_000_000, 0, 7]];
        stack.set(&PREV_POS, places.clone()).unwrap();
        stack.set(&DAMAGE, 3).unwrap();
        stack.set(&DISPLAY_COORDS, true).unwrap();
        stack.set(&COMPASS_STATE, FOUND).unwrap();
        assert_eq!((stack.get(&PREV_POS), stack.get(&DISPLAY_COORDS), state(&stack)), (Some(places), Some(true), Some(FOUND)));
        assert!(!is_broken(&stack, 0) && !is_broken(&stack, 4) && is_broken(&stack, 3));
        clear(&mut stack);
        assert_eq!((stack.get(&PREV_POS), stack.get(&DISPLAY_COORDS), state(&stack)), (None, None, None));
        assert_eq!(number(&stack, &DAMAGE), 3, "the wear stays");
        stack.set(&COMPASS_STATE, 9).unwrap();
        assert_eq!(state(&stack), None);
    }
}
