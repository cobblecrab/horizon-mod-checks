//! The two config files, as the original's: `config/crafting_on_a_stick-common.toml` for what
//! the server does and `config/crafting_on_a_stick-client.toml` for the wheel.
use std::sync::RwLock;

use toml_edit::Value;

use crate::config_file::{Checked, Verdict, check};

pub const COMMON_TEXT: &str = "\
#Whether to store items in the crafting stations when they are closed
storeItems = true
";

pub const CLIENT_TEXT: &str = "\
#The kind of wheel to use, currently there are only \"round\" and \"list\"
wheelType = \"round\"
";

const STORE_ITEMS: &str = "storeItems";
const WHEEL_TYPE: &str = "wheelType";

/// The wheel's layouts (`WheelLayoutSupplier`); the polygonal one is unused in the original.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Layout {
    #[default]
    Round,
    List,
}

impl Layout {
    /// The one a right click switches to.
    pub fn next(self) -> Self {
        match self {
            Self::Round => Self::List,
            Self::List => Self::Round,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::List => "list",
        }
    }
}

/// Region threads read this while the config loader may be writing it.
static STORE: RwLock<Option<bool>> = RwLock::new(Some(true));
static LAYOUT: RwLock<Layout> = RwLock::new(Layout::Round);

/// `None` when it is written in quotes: the original lets that through as right, and fails when it wants to know.
pub fn store_items() -> Option<bool> {
    *STORE.read().unwrap_or_else(|e| e.into_inner())
}

pub fn wheel_layout() -> Layout {
    *LAYOUT.read().unwrap_or_else(|e| e.into_inner())
}

pub fn set_wheel_layout(layout: Layout) {
    *LAYOUT.write().unwrap_or_else(|e| e.into_inner()) = layout;
}

/// Takes what a config file says, and gives back the file as it should be. A missing or unusable
/// value becomes the default.
pub fn load_common(text: &str) -> Checked {
    let (store_items, checked) = parse_store_items(text);
    *STORE.write().unwrap_or_else(|e| e.into_inner()) = store_items;
    checked
}

pub fn load_client(text: &str) -> Checked {
    let (layout, checked) = parse_layout(text);
    set_wheel_layout(layout);
    checked
}

fn parse_store_items(text: &str) -> (Option<bool>, Checked) {
    let quoted = |value: &Value| {
        value.as_str().is_some_and(|word| word.to_ascii_lowercase().parse::<bool>().is_ok())
    };
    let checked = check(COMMON_TEXT, text, |_, value| right_if(value.is_bool() || quoted(value)));
    let store_items = match checked.get(STORE_ITEMS) {
        Some(value) if quoted(value) => None,
        value => Some(value.and_then(Value::as_bool).unwrap_or(true)),
    };
    (store_items, checked)
}

/// Any word is right for the file. In any case of letters, and an unknown one is the round wheel,
/// as in the original.
fn parse_layout(text: &str) -> (Layout, Checked) {
    let checked = check(CLIENT_TEXT, text, |_, value| right_if(value.is_str()));
    let name = checked.get(WHEEL_TYPE).and_then(Value::as_str).unwrap_or_default();
    let layout = [Layout::Round, Layout::List]
        .into_iter()
        .find(|layout| layout.name().eq_ignore_ascii_case(name))
        .unwrap_or_default();
    (layout, checked)
}

fn right_if(right: bool) -> Verdict {
    if right { Verdict::Right } else { Verdict::Useless }
}

/// `text` with the wheel's layout changed.
pub fn with_layout(text: &str, layout: Layout) -> String {
    let mut checked = parse_layout(text).1;
    checked.set(WHEEL_TYPE, layout.name());
    checked.text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_files_hold_the_originals_defaults() {
        let (store_items, checked) = parse_store_items(COMMON_TEXT);
        assert!(store_items == Some(true) && checked.right);
        let (layout, checked) = parse_layout(CLIENT_TEXT);
        assert!(layout == Layout::Round && checked.right);
    }

    #[test]
    fn values_are_read_and_unusable_ones_are_the_default() {
        assert_eq!(parse_store_items("storeItems = false # off").0, Some(false));
        for (quoted, read) in [("False", None), ("true", None), ("no", Some(true))] {
            let (store_items, checked) = parse_store_items(&format!("storeItems = \"{quoted}\""));
            assert_eq!((store_items, checked.text == COMMON_TEXT), (read, read.is_some()), "{quoted}");
        }
        let (store_items, checked) = parse_store_items("storeItems = 3");
        assert!(store_items == Some(true) && !checked.right);
        assert_eq!(checked.text, COMMON_TEXT);
        assert_eq!(parse_store_items("").0, Some(true));
        for (text, layout) in [
            ("wheelType = \"LIST\"", Layout::List),
            ("wheelType = \"square\"", Layout::Round),
            ("#wheelType = \"list\"", Layout::Round),
        ] {
            assert_eq!(parse_layout(text).0, layout, "{text}");
        }
    }

    #[test]
    fn a_changed_layout_is_all_that_changes() {
        let changed = with_layout(CLIENT_TEXT, Layout::List);
        assert_eq!(changed, CLIENT_TEXT.replace("= \"round\"", "= \"list\""));
        assert_eq!(with_layout(&changed, Layout::Round), CLIENT_TEXT);
        assert_eq!(with_layout("", Layout::List), changed);
    }
}
