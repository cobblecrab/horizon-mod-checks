//! The order in which Java's HashMap hands back its entries. Two modifiers with the same priority run in this order, so
//! it decides which of them has the last word.

/// `String.hashCode`.
pub fn string_hash(text: &str) -> i32 {
    text.encode_utf16()
        .fold(0i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

/// `Identifier.hashCode` of `namespace:path`.
pub fn identifier_hash(id: &str) -> i32 {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    string_hash(namespace).wrapping_mul(31).wrapping_add(string_hash(path))
}

/// The entries as a `HashMap` that grew from its default size gives them back. A bucket keeps the order in which its
/// entries came in, also when the table grows.
pub fn hash_map_order<T>(entries: Vec<T>, hash: impl Fn(&T) -> i32) -> Vec<T> {
    let mut size = 16usize;
    while entries.len() * 4 > size * 3 {
        size *= 2;
    }
    let mut slots: Vec<(usize, T)> = entries
        .into_iter()
        .map(|entry| {
            let hash = hash(&entry) as u32;
            (((hash ^ (hash >> 16)) as usize) & (size - 1), entry)
        })
        .collect();
    slots.sort_by_key(|(slot, _)| *slot);
    slots.into_iter().map(|(_, entry)| entry).collect()
}

/// `Identifier.compareTo`: the path first, then the namespace.
pub fn identifier_order(a: &str, b: &str) -> std::cmp::Ordering {
    let split = |id: &str| {
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        (path.to_owned(), namespace.to_owned())
    };
    split(a).cmp(&split(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_javas() {
        // "hello".hashCode() and "Aa"/"BB", the well-known pair with one hash.
        assert_eq!(string_hash("hello"), 99_162_322);
        assert_eq!(string_hash("Aa"), string_hash("BB"));
        assert_eq!(identifier_hash("a:b"), 97 * 31 + 98);
    }

    #[test]
    fn a_bucket_keeps_its_order_and_the_table_grows() {
        let numbers = vec![17, 1, 33, 2, 0];
        assert_eq!(hash_map_order(numbers, |n| *n), [0, 17, 1, 33, 2]);
        // Thirteen entries don't fit in sixteen slots: 17 is no longer beside 1.
        let mut many: Vec<i32> = vec![17, 1];
        many.extend(2..13);
        assert_eq!(*hash_map_order(many, |n| *n).last().unwrap(), 17);
    }
}
