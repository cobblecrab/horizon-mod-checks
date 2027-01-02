//! The one setting, in the original's file: `config/justenoughrecipesharing-client.toml`.
use crate::config_file::{self, Checked, Verdict};
use std::sync::atomic::{AtomicBool, Ordering};
use toml_edit::Value;

/// The file as the original writes it the first time.
pub const TEXT: &str = include_str!("client.toml");
/// Its name in the file and on the settings page.
pub const SHOW: &str = "showSharedRecipesInChat";

static SHOWN: AtomicBool = AtomicBool::new(true);

/// Whether recipes that others share show in the chat.
pub fn show() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

/// Takes what the settings file says, and gives back the file as it should be.
pub fn load(text: &str) -> Checked {
    let (show, checked) = parse(text);
    SHOWN.store(show, Ordering::Relaxed);
    checked
}

/// `text` with the setting changed.
pub fn with(text: &str, show: bool) -> String {
    let mut checked = parse(text).1;
    checked.set(SHOW, show);
    checked.text
}

fn parse(text: &str) -> (bool, Checked) {
    let checked = config_file::check(TEXT, text, |_, value| match switch(value) {
        Some(_) => Verdict::Right,
        None => Verdict::Useless,
    });
    (checked.get(SHOW).and_then(switch).unwrap_or(true), checked)
}

/// A switch, also one in quotes. NeoForge takes that for right too and leaves the file as it is, but the original then stops on
/// it (map, D107: ours reads it).
fn switch(value: &Value) -> Option<bool> {
    let word = || value.as_str()?.to_ascii_lowercase().parse().ok();
    value.as_bool().or_else(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_and_put_right() {
        assert!(parse(TEXT).0 && parse(TEXT).1.right);
        let off = TEXT.replace("true", "false");
        assert!(!parse(&off).0 && parse(&off).1.right);
        for (written, show) in [("\"False\"", false), ("\"true\"", true)] {
            let (now, checked) = parse(&TEXT.replace("true", written));
            assert_eq!((now, checked.right), (show, true), "{written}");
        }
        for text in ["", "showSharedRecipesInChat = 3\n", "showSharedRecipesInChat = \"no\"\n", "= ="] {
            let (show, checked) = parse(text);
            assert!(show && !checked.right, "{text}");
            assert_eq!(checked.text, TEXT, "{text}");
        }
    }

    #[test]
    fn a_change_on_the_page_goes_in_the_file() {
        let off = with(TEXT, false);
        assert_eq!(off, TEXT.replace("true", "false"));
        assert_eq!(with(&off, true), TEXT);
    }
}
