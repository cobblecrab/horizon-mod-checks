//! Numbers and dates, read the way Java reads them.

use super::Yaml;

/// The first digit of each row of ten decimal digits in Unicode 16.
const ZEROS: [u32; 76] = [
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0,
    0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50, 0x11D50,
    0x11DA0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1D7CE, 0x1D7D8,
    0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
];

/// `Character.digit`: digits of every script count, and wide letters too.
pub fn digit(c: char, radix: u32) -> Option<u32> {
    let at = c as u32;
    let value = match c {
        '0'..='9' | 'a'..='z' | 'A'..='Z' => c.to_digit(36)?,
        '\u{ff21}'..='\u{ff3a}' => at - 0xff21 + 10,
        '\u{ff41}'..='\u{ff5a}' => at - 0xff41 + 10,
        _ => ZEROS
            .iter()
            .map(|zero| at.wrapping_sub(*zero))
            .find(|value| *value < 10)?,
    };
    (value < radix).then_some(value)
}

/// A whole number of any size: its sign, and its size in pieces of 32 bits, the smallest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whole {
    negative: bool,
    size: Vec<u32>,
}

/// `new BigInteger(text, radix)`, and `Integer.parseInt` when it fits.
pub fn whole(text: &str, radix: u32) -> Option<Whole> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if digits.is_empty() {
        return None;
    }
    let mut size: Vec<u32> = Vec::new();
    for c in digits.chars() {
        let mut carry = u64::from(digit(c, radix)?);
        for piece in &mut size {
            carry += u64::from(*piece) * u64::from(radix);
            *piece = carry as u32;
            carry >>= 32;
        }
        if carry > 0 {
            size.push(carry as u32);
        }
    }
    Some(Whole {
        negative: negative && !size.is_empty(),
        size,
    })
}

impl Whole {
    fn as_long(&self) -> Option<i64> {
        if self.size.len() > 2 {
            return None;
        }
        let piece = |at: usize| i128::from(self.size.get(at).copied().unwrap_or(0));
        let size = piece(0) | (piece(1) << 32);
        i64::try_from(if self.negative { -size } else { size }).ok()
    }

    pub fn as_int(&self) -> Option<i32> {
        i32::try_from(self.as_long()?).ok()
    }

    /// `BigInteger.intValue`: only the lowest 32 bits.
    pub fn low_int(&self) -> i32 {
        let low = self.size.first().copied().unwrap_or(0) as i32;
        if self.negative {
            low.wrapping_neg()
        } else {
            low
        }
    }

    pub fn as_double(&self) -> f64 {
        self.to_string().parse().unwrap_or(f64::NAN)
    }
}

impl std::fmt::Display for Whole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut left = self.size.clone();
        let mut groups = Vec::new();
        while !left.is_empty() {
            let mut rest = 0u64;
            for piece in left.iter_mut().rev() {
                let whole = (rest << 32) | u64::from(*piece);
                *piece = (whole / 1_000_000_000) as u32;
                rest = whole % 1_000_000_000;
            }
            while left.last() == Some(&0) {
                left.pop();
            }
            groups.push(rest);
        }
        if self.negative {
            f.write_str("-")?;
        }
        write!(f, "{}", groups.pop().unwrap_or(0))?;
        groups
            .iter()
            .rev()
            .try_for_each(|group| write!(f, "{group:09}"))
    }
}

/// Whether a text without a tag is a whole number.
pub fn looks_whole(text: &str) -> bool {
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let run = |rest: &str, first: fn(&u8) -> bool| {
        let rest = rest.trim_start_matches('_').as_bytes();
        rest.first().is_some_and(first) && rest.iter().all(|c| first(c) || *c == b'_')
    };
    if let Some(rest) = text.strip_prefix("0b") {
        return run(rest, |c| matches!(c, b'0' | b'1'));
    }
    if let Some(rest) = text.strip_prefix("0x") {
        return run(rest, u8::is_ascii_hexdigit);
    }
    if let Some(rest) = text.strip_prefix('0') {
        return rest.is_empty() || run(rest, |c| matches!(c, b'0'..=b'7'));
    }
    let Some(after) = digits_and_lines(text) else {
        return false;
    };
    after.is_empty() || sixties(after) == Some("")
}

/// What follows a digit and any digits and underscores after it.
fn digits_and_lines(text: &str) -> Option<&str> {
    text.starts_with(|c: char| c.is_ascii_digit())
        .then(|| text.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_'))
}

/// What follows one or more groups like `:59`.
fn sixties(mut text: &str) -> Option<&str> {
    let mut found = false;
    while let Some(rest) = text.strip_prefix(':') {
        let digits = rest.bytes().take(2).take_while(u8::is_ascii_digit).count();
        let first = rest.as_bytes().first().copied().unwrap_or(0);
        let taken = match digits {
            0 => break,
            2 if first <= b'5' => 2,
            _ => 1,
        };
        text = &rest[taken..];
        found = true;
    }
    found.then_some(text)
}

/// Whether a text without a tag is a number with a point.
pub fn looks_float(text: &str) -> bool {
    if matches!(text, ".nan" | ".NaN" | ".NAN") {
        return true;
    }
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let exponent = |rest: &str| {
        rest.strip_prefix(['e', 'E']).is_some_and(|rest| {
            let rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
            !rest.is_empty() && rest.bytes().all(|c| c.is_ascii_digit())
        })
    };
    let lines = |rest: &'_ str| {
        rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_')
            .len()
    };
    if let Some(rest) = text.strip_prefix('.') {
        let after = &rest[rest.len() - lines(rest)..];
        return matches!(rest, "inf" | "Inf" | "INF")
            || (after.len() < rest.len() && (after.is_empty() || exponent(after)));
    }
    let Some(after) = digits_and_lines(text) else {
        return false;
    };
    if let Some(rest) = after.strip_prefix('.') {
        let after = &rest[rest.len() - lines(rest)..];
        return after.is_empty() || exponent(after);
    }
    exponent(after)
        || sixties(after)
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|rest| lines(rest) == 0)
}

/// Java's `split(":")`: nothing empty at the end.
fn parts(text: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = text.split(':').collect();
    if parts.len() > 1 {
        while parts.last() == Some(&"") {
            parts.pop();
        }
    }
    parts
}

fn sign(text: &str) -> (bool, &str) {
    match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    }
}

/// A value with the tag of a whole number.
pub fn make_whole(text: &str) -> Option<Yaml> {
    let text = text.replace('_', "");
    let (negative, value) = sign(&text);
    if text.is_empty() {
        return None;
    }
    let (value, radix, longest_int, longest_long) = if value == "0" {
        return Some(Yaml::Int(0));
    } else if let Some(rest) = value.strip_prefix("0b") {
        (rest.to_owned(), 2, 31, 63)
    } else if let Some(rest) = value.strip_prefix("0x") {
        (rest.to_owned(), 16, 8, 16)
    } else if let Some(rest) = value.strip_prefix('0') {
        (rest.to_owned(), 8, 11, 21)
    } else if value.contains(':') {
        let mut unit = 1i32;
        let mut sum = 0i32;
        for part in parts(value).iter().rev() {
            let part = whole(part, 10)?.as_long()?;
            sum = i64::from(sum).wrapping_add(part.wrapping_mul(i64::from(unit))) as i32;
            unit = unit.wrapping_mul(60);
        }
        (sum.to_string(), 10, 10, 19)
    } else {
        (value.to_owned(), 10, 10, 19)
    };
    let length = value.encode_utf16().count();
    let number = whole(&if negative { format!("-{value}") } else { value }, radix)?;
    Some(match (number.as_int(), number.as_long()) {
        (Some(int), _) if length <= longest_int => Yaml::Int(int),
        (_, Some(long)) if length <= longest_long => Yaml::Long(long),
        _ => Yaml::Big(number),
    })
}

/// A value with the tag of a number with a point.
pub fn make_float(text: &str) -> Option<f64> {
    let text = text.replace('_', "");
    if text.is_empty() {
        return None;
    }
    let (negative, value) = sign(&text);
    let by = if negative { -1.0 } else { 1.0 };
    match value.to_lowercase().as_str() {
        ".inf" => return Some(f64::INFINITY * by),
        ".nan" => return Some(f64::NAN),
        _ => {}
    }
    if value.contains(':') {
        let mut unit = 1i32;
        let mut sum = 0.0;
        for part in parts(value).iter().rev() {
            sum += double(part)? * f64::from(unit);
            unit = unit.wrapping_mul(60);
        }
        return Some(by * sum);
    }
    Some(double(value)? * by)
}

/// `Double.parseDouble`.
pub fn double(text: &str) -> Option<f64> {
    let (negative, text) = sign(text.trim_matches(|c| c <= ' '));
    let by = if negative { -1.0 } else { 1.0 };
    match text {
        "NaN" => return Some(f64::NAN),
        "Infinity" => return Some(f64::INFINITY * by),
        _ => {}
    }
    let bare = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        // A number of base 16 needs a power of two behind it: 0x1.8p3 is 12.
        let (size, power) = rest.split_once(['p', 'P'])?;
        let power = power.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(power);
        let power: i32 = power.strip_prefix('+').unwrap_or(power).parse().ok()?;
        let (before, after) = size.split_once('.').unwrap_or((size, ""));
        let digits = format!("{before}{after}");
        let size = whole(&digits, 16).filter(|_| digits.bytes().all(|c| c.is_ascii_hexdigit()))?;
        return Some(size.as_double() * 2f64.powi(power - 4 * after.len() as i32) * by);
    }
    let plain = bare
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-'));
    let number: f64 = bare
        .parse()
        .ok()
        .filter(|_| plain && !bare.starts_with(['+', '-']))?;
    Some(number * by)
}

/// Takes between `least` and `most` digits from the front.
fn digits<'a>(text: &mut &'a str, least: usize, most: usize) -> Option<&'a str> {
    let count = text
        .bytes()
        .take(most)
        .take_while(u8::is_ascii_digit)
        .count();
    let (found, rest) = text.split_at_checked(count).filter(|_| count >= least)?;
    *text = rest;
    Some(found)
}

fn skip(text: &mut &str, sign: &str) -> Option<()> {
    *text = text.strip_prefix(sign)?;
    Some(())
}

/// A date, in milliseconds since 1970. `strict` is for a text without a tag: a date alone needs two digits each.
pub fn date(text: &str, strict: bool) -> Option<i64> {
    let mut rest = text;
    let year: i64 = digits(&mut rest, 4, 4)?.parse().ok()?;
    skip(&mut rest, "-")?;
    let month = digits(&mut rest, 1, 2)?;
    skip(&mut rest, "-")?;
    let day = digits(&mut rest, 1, 2)?;
    let days = days_since_1970(year, month.parse().ok()?, day.parse().ok()?);
    if rest.is_empty() {
        return (!strict || (month.len() == 2 && day.len() == 2)).then_some(days * 86_400_000);
    }
    let blanks = |text: &mut &str| {
        let before = text.len();
        *text = text.trim_start_matches([' ', '\t']);
        before > text.len()
    };
    if !blanks(&mut rest) {
        rest = rest.strip_prefix(['T', 't'])?;
    }
    let hour: i64 = digits(&mut rest, 1, 2)?.parse().ok()?;
    skip(&mut rest, ":")?;
    let minute: i64 = digits(&mut rest, 2, 2)?.parse().ok()?;
    skip(&mut rest, ":")?;
    let second: i64 = digits(&mut rest, 2, 2)?.parse().ok()?;
    let mut part = 0;
    if skip(&mut rest, ".").is_some() {
        let after = digits(&mut rest, 0, usize::MAX)?;
        let seconds: f64 = format!("{second}.{after}").parse().ok()?;
        part = ((seconds - second as f64) * 1000.0 + 0.5).floor() as i64;
    }
    let mut zone = 0;
    if !rest.is_empty() {
        blanks(&mut rest);
        if rest != "Z" {
            let west = rest.starts_with('-');
            rest = rest.strip_prefix(['+', '-'])?;
            let hours: i64 = digits(&mut rest, 1, 2)?.parse().ok()?;
            let mut minutes = 0;
            if !rest.is_empty() {
                skip(&mut rest, ":")?;
                minutes = digits(&mut rest, 2, 2)?.parse().ok()?;
            }
            if !rest.is_empty() {
                return None;
            }
            // Java takes GMT for a zone that can't be.
            if hours <= 23 && minutes <= 59 {
                zone = (hours * 60 + minutes) * if west { -1 } else { 1 };
            }
        }
    }
    Some((((days * 24 + hour) * 60 + minute - zone) * 60 + second) * 1000 + part)
}

/// Java's calendar: the old way of counting leap years until 4 October 1582.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let (year, month) = (
        year + (month - 1).div_euclid(12),
        (month - 1).rem_euclid(12) + 1,
    );
    // Years that start in March, so that a leap day is the last one.
    let (year, month) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let days = 365 * year + year.div_euclid(4) + (153 * month + 2) / 5 + day - 1 - 719_468;
    let new = days - year.div_euclid(100) + year.div_euclid(400);
    // 15 October 1582, the first day of the new way.
    if new >= -141_427 { new } else { days - 2 }
}
