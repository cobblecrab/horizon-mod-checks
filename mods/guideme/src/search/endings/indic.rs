//! `IndicNormalizer`: signs of Indian scripts that belong together become one.
use super::indic_table::{SCRIPTS, TOGETHER};

fn script(unit: u16) -> Option<(u16, u16)> {
    let found = SCRIPTS.iter().find(|(_, base)| unit & 0xFF80 == *base);
    found.copied()
}

pub fn normalize(word: &mut Vec<u16>) {
    let mut at = 0;
    while at < word.len() {
        if let Some((flag, base)) = script(word[at])
            && let Some(&second) = word.get(at + 1)
            && script(second) == Some((flag, base))
        {
            let third = match word.get(at + 2) {
                Some(0x200D) => 0xFF,
                Some(&third) if script(third) == Some((flag, base)) => i32::from(third - base),
                _ => -1,
            };
            let found = TOGETHER.iter().find(|row| {
                row.4 & flag != 0
                    && row.0 == i32::from(word[at] - base)
                    && row.1 == i32::from(second - base)
                    && (row.2 < 0 || row.2 == third)
            });
            if let Some(row) = found {
                word[at] = base + row.3;
                word.drain(at + 1..at + if row.2 < 0 { 2 } else { 3 });
            }
        }
        at += 1;
    }
}
