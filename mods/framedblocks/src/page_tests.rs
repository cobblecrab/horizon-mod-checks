use super::*;
use std::cell::RefCell;

struct One(RefCell<Option<String>>);

impl Folder for One {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        self.0.borrow().clone().map(String::into_bytes)
    }
    fn write(&self, _: &str, bytes: &[u8]) {
        *self.0.borrow_mut() = Some(String::from_utf8(bytes.to_vec()).unwrap());
    }
    fn delete(&self, _: &str) {}
}

#[test]
fn a_change_on_the_page_changes_that_line_and_nothing_else() {
    for (row, start) in first(ConfigKind::Client).chain(first(ConfigKind::Server)) {
        let picked = if let Kind::Number(least, _) = row.kind { least + 3 } else { i32::from(start == 0) };
        assert_eq!(from_page(row, &for_page(row, picked)), Some(picked));
        let folder = One(RefCell::new(None));
        let now = write(&folder, row, picked);
        let before = settings::text(row.file);
        let other: Vec<_> = before.lines().zip(now.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!((other.len(), before.lines().count()), (1, now.lines().count()), "{}", row.path);
        assert!(other[0].1.trim_start().starts_with(&format!("{} = ", row.name())));
    }
}

#[test]
fn every_heading_has_its_words() {
    let words = include_str!("../assets/framedblocks/lang/en_us.json");
    for row in ROWS {
        assert!(words.contains(&format!("\"{}\"", heading(row))), "{}", heading(row));
    }
}
