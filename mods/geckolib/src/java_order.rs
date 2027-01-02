//! The order in which the original goes through its maps. It's seldom visible, but formulas can set variables (`v.x = 1`), and then it
//! matters which bone comes first.

/// Entries in the order fastutil's `Object2ObjectOpenHashMap` gives them back, made with room for exactly this many.
pub(crate) fn java_order<T>(entries: Vec<(String, T)>) -> Vec<(String, T)> {
    if entries.len() < 2 {
        return entries;
    }
    // Three quarters full at most.
    let size = (entries.len() * 4).div_ceil(3).next_power_of_two().max(2);
    let mut table: Vec<Option<(String, T)>> = Vec::new();
    table.resize_with(size, || None);
    for entry in entries {
        let hash = entry.0.encode_utf16().fold(0_i32, |hash, c| hash.wrapping_mul(31).wrapping_add(i32::from(c)));
        let mixed = hash.wrapping_mul(0x9E37_79B9_u32 as i32) as u32;
        let mut at = (mixed ^ (mixed >> 16)) as usize & (size - 1);
        while table[at].is_some() {
            at = (at + 1) & (size - 1);
        }
        table[at] = Some(entry);
    }
    table.into_iter().rev().flatten().collect()
}
