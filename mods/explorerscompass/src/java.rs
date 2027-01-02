//! What the original leaves to Java: the order of its hash maps, its random numbers and its text rules.

/// `String.hashCode`.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0u32, |hash, unit| hash.wrapping_mul(31).wrapping_add(u32::from(unit)))
}

/// The keys in the order in which a `HashMap` or `HashSet` that got them one after the other goes through them.
/// `keys` are all different.
pub fn hash_order<T>(keys: Vec<T>, text: impl Fn(&T) -> &str) -> Vec<T> {
    let mut size = 16;
    while keys.len() > size * 3 / 4 {
        size *= 2;
    }
    let place = |key: &T| {
        let hash = hash(text(key));
        (hash ^ (hash >> 16)) as usize & (size - 1)
    };
    let mut keys = keys;
    keys.sort_by_key(place);
    keys
}

/// `String.split(",")`: empty parts at the end are left out.
pub fn split_commas(text: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = text.split(',').collect();
    while parts.len() > 1 && parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

/// `WordUtils.capitalize`: the first letter of every word as a capital.
pub fn capitalize(text: &str) -> String {
    let mut starts = true;
    text.chars()
        .map(|letter| {
            let capital = std::mem::replace(&mut starts, letter.is_whitespace()) && !letter.is_whitespace();
            // Java turns one letter into one letter: `ß` stays as it is.
            let mut upper = letter.to_uppercase();
            match (capital, upper.next(), upper.next()) {
                (true, Some(upper), None) => upper,
                _ => letter,
            }
        })
        .collect()
}

/// `String.compareTo`.
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `Mth.positiveModulo` by one.
pub fn turn(value: f32) -> f32 {
    (value % 1.0 + 1.0) % 1.0
}

/// `java.util.Random`, which Minecraft places structures with (`LegacyRandomSource`).
pub struct Random(i64);

impl Random {
    const MULTIPLIER: i64 = 0x5DEE_CE66D;
    const MASK: i64 = (1 << 48) - 1;

    pub fn new(seed: i64) -> Self {
        Self((seed ^ Self::MULTIPLIER) & Self::MASK)
    }
    fn next(&mut self, bits: u32) -> i32 {
        self.0 = self.0.wrapping_mul(Self::MULTIPLIER).wrapping_add(0xB) & Self::MASK;
        (self.0 >> (48 - bits)) as i32
    }
    /// From 0 up to but not 1.
    pub fn next_float(&mut self) -> f32 {
        self.next(24) as f32 * (1.0 / (1 << 24) as f32)
    }
    /// From 0 up to but not `bound`, which is above 0.
    pub fn below(&mut self, bound: i32) -> i32 {
        if bound & (bound - 1) == 0 {
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_map_is_gone_through_in_javas_order() {
        // Printed by Java 25 for `new HashSet<>(List.of(..))`, put in one after the other.
        let order = |keys: &[&'static str]| hash_order(keys.to_vec(), |key| key);
        assert_eq!(order(&["Overworld", "The Nether", "The End"]), JAVA_DIMENSIONS);
        assert_eq!(order(&JAVA_MANY_PUT), JAVA_MANY);
    }
    const JAVA_DIMENSIONS: [&str; 3] = ["The Nether", "Overworld", "The End"];
    const JAVA_MANY_PUT: [&str; 17] = ["minecraft:village*", "minecraft:*", "*:mansion", "minecraft:end*", "a", "b", "q", "r", "Aa", "BB", "minecraft:igloo", "terralith:*", "ad:x?", "nova:*tower*", "zz", "minecraft:stronghold", "minecraft:trial_chambers"];
    const JAVA_MANY: [&str; 17] = ["minecraft:end*", "Aa", "BB", "zz", "a", "b", "minecraft:village*", "minecraft:*", "nova:*tower*", "terralith:*", "*:mansion", "q", "r", "minecraft:trial_chambers", "minecraft:igloo", "minecraft:stronghold", "ad:x?"];

    #[test]
    fn text_is_cut_and_written_as_java_does() {
        assert_eq!(split_commas("a,3"), ["a", "3"]);
        assert_eq!(split_commas("a,3,,"), ["a", "3"]);
        assert_eq!(split_commas(",3"), ["", "3"]);
        assert_eq!(split_commas(""), [""]);
        assert_eq!(capitalize("trial chambers"), "Trial Chambers");
        assert_eq!(capitalize("a/b  c.d"), "A/b  C.d");
    }
}
