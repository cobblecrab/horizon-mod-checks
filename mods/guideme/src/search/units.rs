//! Texts as Java keeps them: a row of 16-bit numbers. The search works with those, so every place and every length is the same.

/// How many numbers a text takes.
pub const fn size(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut at, mut size) = (0, 0);
    while at < bytes.len() {
        // Every byte but the inner ones of a letter begins one. Letters of four bytes take two numbers.
        if bytes[at] & 0xC0 != 0x80 {
            size += if bytes[at] >= 0xF0 { 2 } else { 1 };
        }
        at += 1;
    }
    size
}

/// The numbers themselves, for letters of at most three bytes.
pub const fn of<const SIZE: usize>(text: &str) -> [u16; SIZE] {
    let bytes = text.as_bytes();
    let mut units = [0; SIZE];
    let (mut at, mut unit) = (0, 0);
    while at < bytes.len() {
        let first = bytes[at] as u16;
        assert!(first < 0xF0, "a letter that takes two numbers");
        let (value, long) = if first < 0x80 {
            (first, 1)
        } else if first < 0xE0 {
            ((first & 0x1F) << 6 | (bytes[at + 1] as u16 & 0x3F), 2)
        } else {
            let middle = (bytes[at + 1] as u16 & 0x3F) << 6;
            (
                (first & 0x0F) << 12 | middle | (bytes[at + 2] as u16 & 0x3F),
                3,
            )
        };
        units[unit] = value;
        unit += 1;
        at += long;
    }
    units
}
