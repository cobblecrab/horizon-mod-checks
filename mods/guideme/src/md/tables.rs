//! What kind of character something is, and the names of characters. Both lists come from the original and from Java
//! itself: see `tools/guideme/README.md`.

use super::engine::Code;
use std::collections::HashMap;
use std::sync::LazyLock;

type Ranges = Vec<(u16, u16)>;

struct Characters {
    space: Ranges,
    punctuation: Ranges,
    name: Ranges,
    more: Ranges,
}

static CHARACTERS: LazyLock<Characters> = LazyLock::new(|| {
    let ranges = |kind: &str| -> Ranges {
        let line = super::characters::TABLE
            .lines()
            .find_map(|line| line.strip_prefix(kind));
        let number = |hex: &str| u16::from_str_radix(hex, 16).unwrap_or(0);
        line.unwrap_or_default()
            .split_whitespace()
            .map(|range| range.split_once('-').unwrap_or((range, range)))
            .map(|(from, to)| (number(from), number(to)))
            .collect()
    };
    Characters {
        space: ranges("space "),
        punctuation: ranges("punctuation "),
        name: ranges("name "),
        more: ranges("more "),
    }
});

fn within(ranges: &Ranges, code: Code) -> bool {
    // Java keeps only the last 16 bits.
    let code = code as u16;
    let after = ranges.partition_point(|(from, _)| *from <= code);
    after > 0 && ranges[after - 1].1 >= code
}

/// `Character.isSpaceChar`
pub fn unicode_space(code: Code) -> bool {
    within(&CHARACTERS.space, code)
}

pub fn unicode_punctuation(code: Code) -> bool {
    within(&CHARACTERS.punctuation, code)
}

/// Can the name of a tag begin with it?
pub fn name_start(code: Code) -> bool {
    within(&CHARACTERS.name, code)
}

pub fn name_part(code: Code) -> bool {
    name_start(code) || within(&CHARACTERS.more, code)
}

static ENTITIES: LazyLock<HashMap<&str, String>> = LazyLock::new(|| {
    super::entities::TABLE
        .lines()
        .filter_map(|line| {
            let (name, codes) = line.split_once(' ')?;
            let text = codes
                .split(' ')
                .filter_map(|code| char::from_u32(u32::from_str_radix(code, 16).ok()?));
            Some((name, text.collect()))
        })
        .collect()
});

/// The text for `&name;`.
pub fn entity(name: &str) -> Option<&'static str> {
    ENTITIES.get(name).map(String::as_str)
}
