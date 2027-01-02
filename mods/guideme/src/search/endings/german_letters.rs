//! `GermanNormalizationFilter`: "ae" and "ä" both become "a", and "ß" becomes "ss".
#[derive(Clone, Copy, PartialEq)]
enum Before {
    Nothing,
    /// After a vowel an "e" belongs to nothing.
    Vowel,
    /// After this one an "e" makes an umlaut.
    Umlaut,
}

pub fn normalize(word: &mut Vec<u16>) {
    let mut before = Before::Nothing;
    let mut out = Vec::with_capacity(word.len() + 1);
    for &unit in &*word {
        let mut unit = unit;
        before = match unit {
            0x61 | 0x6F => Before::Umlaut,
            0x75 if before == Before::Nothing => Before::Umlaut,
            0x65 if before == Before::Umlaut => {
                before = Before::Vowel;
                continue;
            }
            0x75 | 0x65 | 0x69 | 0x71 | 0x79 => Before::Vowel,
            0xE4 | 0xF6 | 0xFC => {
                unit = match unit {
                    0xE4 => 0x61,
                    0xF6 => 0x6F,
                    _ => 0x75,
                };
                Before::Vowel
            }
            0xDF => {
                out.push(0x73);
                unit = 0x73;
                Before::Nothing
            }
            _ => Before::Nothing,
        };
        out.push(unit);
    }
    *word = out;
}
