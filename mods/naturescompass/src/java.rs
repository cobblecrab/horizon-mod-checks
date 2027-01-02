//! Small things that Java does in its own way and that a player can see.

/// `String.hashCode`.
pub fn hash(text: &str) -> i32 {
    text.encode_utf16().fold(0_i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// The order in which a `HashMap` or `HashSet` of texts gives back what was put in one by one. Something put in twice keeps
/// its first place.
pub fn hash_order(texts: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for text in texts {
        if !kept.contains(&text) {
            kept.push(text);
        }
    }
    let mut table = 16_usize;
    while kept.len() * 4 > table * 3 {
        table *= 2;
    }
    kept.sort_by_key(|text| {
        let hash = hash(text) as u32;
        (hash ^ (hash >> 16)) as usize & (table - 1)
    });
    kept
}

/// `String.compareTo`.
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `Float.toString`.
pub fn float(value: f32) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let size = value.abs();
    if size == 0.0 || (1e-3..1e7).contains(&size) {
        return format!("{value:?}");
    }
    let text = format!("{value:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let point = if digits.contains('.') { "" } else { ".0" };
    format!("{digits}{point}E{power}")
}

/// `WordUtils.capitalize`: the first letter of every word.
pub fn capitalize(text: &str) -> String {
    let mut first = true;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if first {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        first = c.is_whitespace();
    }
    out
}

/// `Mth.positiveModulo` by one.
pub fn turn(value: f32) -> f32 {
    (value % 1.0 + 1.0) % 1.0
}

/// Java's `Random`, which `RandomSource.create()` works the same as.
pub struct Random(u64);

impl Random {
    const MASK: u64 = (1 << 48) - 1;

    pub fn new(seed: u64) -> Self {
        Self((seed ^ 0x5_DEEC_E66D) & Self::MASK)
    }

    /// `nextFloat`.
    pub fn next_float(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x5_DEEC_E66D).wrapping_add(0xB) & Self::MASK;
        (self.0 >> 24) as f32 / (1 << 24) as f32
    }
}

impl Default for Random {
    /// Another one each time.
    fn default() -> Self {
        use std::hash::{BuildHasher, RandomState};
        Self::new(RandomState::new().hash_one(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_come_back_in_javas_order() {
        assert_eq!(hash("hello"), 99_162_322);
        // What Java 21 itself printed for a `HashSet` they were added to in this order.
        let order = |texts: &str| hash_order(texts.split(", ").map(String::from)).join(", ");
        assert_eq!(order("Overworld, The Nether, The End"), "The Nether, Overworld, The End");
        assert_eq!(
            order("minecraft:deep_dark, minecraft:end*, minecraft:*caves, minecraft:plains, a, b, c, d, e, f, g, h, i, j, k, l, m"),
            "minecraft:end*, a, b, c, d, e, f, g, h, i, j, k, l, m, minecraft:*caves, minecraft:deep_dark, minecraft:plains"
        );
    }

    #[test]
    fn numbers_look_as_in_java() {
        for (value, text) in [(0.5, "0.5"), (2.0, "2.0"), (0.0, "0.0"), (-0.7, "-0.7"), (0.95, "0.95"), (1e-4, "1.0E-4"), (1.5e7, "1.5E7"), (1e10, "1.0E10"), (f32::MAX, "3.4028235E38")] {
            assert_eq!(float(value), text);
        }
    }

    #[test]
    fn words_get_a_capital() {
        assert_eq!(capitalize("dense vegetation"), "Dense Vegetation");
        assert_eq!(capitalize(""), "");
    }

    #[test]
    fn random_numbers_come_in_javas_order() {
        // new java.util.Random(42): asked Java 21.
        let mut random = Random::new(42);
        assert_eq!([random.next_float(), random.next_float(), random.next_float()], [0.7275637, 0.054665208, 0.6832234]);
    }
}
