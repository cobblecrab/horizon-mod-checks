//! What a compass remembers: the original's nine components, under its own names.
use mod_api::{Component, ItemStack, Tag};

/// The compass is empty, or was made so by using it while crouching.
pub const INACTIVE: i32 = 0;
pub const SEARCHING: i32 = 1;
pub const FOUND: i32 = 2;
pub const NOT_FOUND: i32 = 3;

pub struct Text(&'static str);
pub struct Number(&'static str);
pub struct Switch(&'static str);
pub struct Places(&'static str);

pub const BIOME_ID: Text = Text("naturescompass:biome_id");
pub const COMPASS_STATE: Number = Number("naturescompass:compass_state");
pub const FOUND_X: Number = Number("naturescompass:found_x");
pub const FOUND_Z: Number = Number("naturescompass:found_z");
pub const SEARCH_RADIUS: Number = Number("naturescompass:search_radius");
pub const SAMPLES: Number = Number("naturescompass:samples");
pub const DISPLAY_COORDS: Switch = Switch("naturescompass:display_coords");
pub const PREV_POS: Places = Places("naturescompass:prev_pos");
pub const DAMAGE: Number = Number("naturescompass:damage");

/// Every name, for the game's registry.
pub const ALL: [&str; 9] = [
    BIOME_ID.0,
    COMPASS_STATE.0,
    FOUND_X.0,
    FOUND_Z.0,
    SEARCH_RADIUS.0,
    SAMPLES.0,
    DISPLAY_COORDS.0,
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

/// `getCompassState`: none for a compass that was never used.
pub fn state(stack: &ItemStack) -> Option<i32> {
    stack.get(&COMPASS_STATE).filter(|state| (INACTIVE..=NOT_FOUND).contains(state))
}

pub fn number(stack: &ItemStack, which: &Number) -> i32 {
    stack.get(which).unwrap_or(0)
}

/// `clearSearchData`: everything but the wear.
fn clear(stack: &mut ItemStack) {
    for number in [COMPASS_STATE, FOUND_X, FOUND_Z, SAMPLES, SEARCH_RADIUS] {
        stack.remove(&number);
    }
    stack.remove(&BIOME_ID);
    stack.remove(&PREV_POS);
    stack.remove(&DISPLAY_COORDS);
}

fn put<C: Component>(stack: &mut ItemStack, component: &C, value: C::Value) {
    // Only a value that is too big is refused, and none of these can be.
    if stack.set(component, value).is_err() {
        say!("[naturescompass] couldn't keep {} in a compass", component.id());
    }
}

/// Used while crouching.
pub fn empty(stack: &mut ItemStack) {
    clear(stack);
    put(stack, &COMPASS_STATE, INACTIVE);
}

/// `search`.
pub fn searching(stack: &mut ItemStack, biome: &str) {
    clear(stack);
    put(stack, &COMPASS_STATE, SEARCHING);
    put(stack, &BIOME_ID, biome.to_owned());
    put(stack, &SAMPLES, 0);
    put(stack, &SEARCH_RADIUS, 0);
}

pub fn radius(stack: &mut ItemStack, radius: i32) {
    put(stack, &SEARCH_RADIUS, radius);
}

/// What a search ended with.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Found { x: i32, z: i32, places: Vec<[i32; 3]>, samples: i32 },
    NotFound { radius: i32, samples: i32 },
}

/// `succeed` and `fail`. `durability` is `compassDurability`.
pub fn ended(stack: &mut ItemStack, biome: &str, outcome: Outcome, coordinates: bool, durability: i32) {
    clear(stack);
    match outcome {
        Outcome::Found { x, z, places, samples } => {
            put(stack, &COMPASS_STATE, FOUND);
            put(stack, &BIOME_ID, biome.to_owned());
            put(stack, &FOUND_X, x);
            put(stack, &FOUND_Z, z);
            put(stack, &PREV_POS, places);
            put(stack, &SAMPLES, samples);
            put(stack, &DISPLAY_COORDS, coordinates);
            if durability > 0 {
                let damage = number(stack, &DAMAGE).wrapping_add(1);
                put(stack, &DAMAGE, damage);
            }
        }
        Outcome::NotFound { radius, samples } => {
            put(stack, &COMPASS_STATE, NOT_FOUND);
            put(stack, &BIOME_ID, biome.to_owned());
            put(stack, &SEARCH_RADIUS, radius);
            put(stack, &SAMPLES, samples);
        }
    }
}

/// Something a search has to say to its compass.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Radius(i32),
    /// With the settings as they were then.
    Ended { biome: String, outcome: Outcome, coordinates: bool, durability: i32 },
}

pub fn change(stack: &mut ItemStack, change: &Change) {
    match change {
        Change::Radius(far) => radius(stack, *far),
        Change::Ended { biome, outcome, coordinates, durability } => ended(stack, biome, outcome.clone(), *coordinates, *durability),
    }
}

/// `isBroken`.
pub fn broken(stack: &ItemStack, durability: i32) -> bool {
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
}
