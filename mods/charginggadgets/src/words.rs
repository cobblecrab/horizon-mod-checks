//! How the screen and the item write their numbers.
use std::sync::OnceLock;

use crate::computer;
use crate::numbers::Style;

fn style() -> Style {
    static STYLE: OnceLock<Style> = OnceLock::new();
    *STYLE.get_or_init(|| computer::style(&computer::place()))
}

/// `MagicHelpers.withSuffix`: 1.3k, 20.0M.
pub fn with_suffix(count: i32) -> String {
    suffix(count, style())
}

fn suffix(count: i32, (zero, point): Style) -> String {
    if count < 1000 {
        return count.to_string();
    }
    let count = f64::from(count);
    let exp = (count.ln() / 1000f64.ln()) as i32;
    let mark = b"kMGTPE"[(exp - 1).clamp(0, 5) as usize];
    let digits = tenths(count / 1000f64.powi(exp));
    let there = |one: char| match one.to_digit(10) {
        Some(digit) => char::from_u32(zero as u32 + digit).unwrap_or(one),
        None => point,
    };
    digits.chars().map(there).chain([char::from(mark)]).collect()
}

/// Java's `%.1f`: it rounds the number as it's written out, a 5 always up. Rust looks at the number behind it.
fn tenths(number: f64) -> String {
    let written = format!("{number:?}");
    let (whole, after) = written.split_once('.').unwrap_or((&written, "0"));
    let mut after = after.bytes().map(|digit| u64::from(digit - b'0'));
    let tenth = after.next().unwrap_or(0);
    let up = u64::from(after.next().unwrap_or(0) >= 5);
    let all = whole.parse::<u64>().unwrap_or(0) * 10 + tenth + up;
    format!("{}.{}", all / 10, all % 10)
}

/// `MagicHelpers.ticksInSeconds`, always with a point. Only asked for more than 0 ticks.
pub fn seconds(ticks: i32) -> String {
    let tenths = (i64::from(ticks) + 1) / 2;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// Puts the words in a translated line, as `%s` or `%1$s`.
pub fn fill(line: &str, words: &[&str]) -> String {
    let (mut out, mut rest, mut next) = (String::new(), line, 0);
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let numbered = words.iter().enumerate().find_map(|(at, word)| Some((word, after.strip_prefix(&format!("{}$s", at + 1))?)));
        if let Some(after) = after.strip_prefix('%') {
            out.push('%');
            rest = after;
        } else if let Some(after) = after.strip_prefix('s') {
            out.push_str(words.get(next).copied().unwrap_or(""));
            next += 1;
            rest = after;
        } else if let Some((word, after)) = numbered {
            out.push_str(word);
            rest = after;
        } else {
            out.push('%');
            rest = after;
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numbers::USUAL;

    /// What `String.format` gave in Java 25: tools/charging-gadgets/Suffix.java.
    #[test]
    fn numbers_are_written_as_java_does() {
        for (count, written) in [
            (-5, "-5"),
            (0, "0"),
            (999, "999"),
            (1000, "1.0k"),
            (1050, "1.1k"),
            (1250, "1.3k"),
            (1449, "1.4k"),
            (1450, "1.5k"),
            (9950, "10.0k"),
            (99_949, "99.9k"),
            (999_949, "999.9k"),
            (999_950, "1000.0k"),
            (999_999, "1000.0k"),
            (1_000_000, "1.0M"),
            (1_050_000, "1.1M"),
            (999_949_999, "999.9M"),
            (999_950_000, "1000.0M"),
            (1_000_000_000, "1.0G"),
            (2_147_483_647, "2.1G"),
        ] {
            assert_eq!(suffix(count, USUAL), written, "{count}");
        }
    }

    /// Every number up to 2,100,000, added up as Java's `String.hashCode` does in Suffix.java.
    #[test]
    fn all_numbers_a_station_has_are_written_as_java_does() {
        let mut all = 0i64;
        for count in 0..2_100_000 {
            let one = suffix(count, USUAL).bytes().fold(0i32, |hash, letter| hash.wrapping_mul(31).wrapping_add(letter.into()));
            all = all.wrapping_mul(31).wrapping_add(one.into());
        }
        assert_eq!(all, -7952566786838733964);
    }

    #[test]
    fn a_german_computer_writes_a_comma() {
        assert_eq!(suffix(1250, computer::style("de_DE")), "1,3k");
        assert_eq!(suffix(1250, computer::style("ar_EG")), "١٫٣k");
        assert_eq!(suffix(1250, computer::style("en_US")), "1.3k");
    }

    #[test]
    fn seconds_have_one_tenth() {
        for (ticks, written) in [(1, "0.1"), (2, "0.1"), (3, "0.2"), (19, "1.0"), (20, "1.0"), (32, "1.6"), (400, "20.0")] {
            assert_eq!(seconds(ticks), written);
        }
        assert_eq!(seconds(i32::MAX), "107374182.4");
    }

    #[test]
    fn words_go_in_their_places() {
        assert_eq!(fill("Energy: %s/%s FE", &["1.0k", "1.0M"]), "Energy: 1.0k/1.0M FE");
        assert_eq!(fill("%2$s von %1$s, 100%%", &["a", "b"]), "b von a, 100%");
    }
}
