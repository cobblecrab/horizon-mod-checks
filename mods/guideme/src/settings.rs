//! The settings: `config/guideme.toml`, the original's file.
use crate::config_file::{self, Checked, Verdict};
use std::sync::{LazyLock, RwLock};
use toml_edit::Value;

pub const FILE: &str = "guideme.toml";

pub const IGNORE_TRANSLATED: &str = "guides.ignoreTranslatedGuides";
pub const HIDE_MISSING_RECIPES: &str = "guides.hideMissingRecipeErrors";
pub const ADAPTIVE_SCALING: &str = "gui.adaptiveScaling";
pub const FULL_WIDTH: &str = "gui.fullWidthLayout";
pub const DEBUG: &str = "debug.showDebugGuiOverlays";

/// The file as the original writes it the first time.
pub const TEXT: &str = "\
[guides]
\t#Never load translated guide pages for your current language.
\tignoreTranslatedGuides = false
\t#Never show errors in guides when recipes can't be found (i.e. because they were hidden by a datapack).
\thideMissingRecipeErrors = false

[gui]
\t#Adapt GUI scaling for the Guide screen to fix Minecraft font issues at GUI scale 1 and 3.
\tadaptiveScaling = true
\t#Use the full width of the screen for the guide when it is opened.
\tfullWidthLayout = true

[debug]
\t#Show debugging overlays in GUI on mouse-over.
\tshowDebugGuiOverlays = false
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub ignore_translated: bool,
    pub hide_missing_recipes: bool,
    pub adaptive_scaling: bool,
    pub full_width: bool,
    pub debug: bool,
}

/// What counts now, and the file it stands in.
static NOW: LazyLock<RwLock<(Settings, String)>> = LazyLock::new(|| {
    let (settings, checked) = read(TEXT);
    RwLock::new((settings, checked.text))
});

pub fn now() -> Settings {
    NOW.read().unwrap_or_else(|e| e.into_inner()).0
}

/// Takes what the file says, and gives back the file as it should be.
pub fn load(text: &str) -> Checked {
    let (settings, checked) = read(text);
    *NOW.write().unwrap_or_else(|e| e.into_inner()) = (settings, checked.text.clone());
    checked
}

/// Turns one switch, and gives the file to save.
pub fn set(setting: &str, on: bool) -> String {
    let mut now = NOW.write().unwrap_or_else(|e| e.into_inner());
    let mut checked = read(&now.1).1;
    checked.set(setting, on);
    *now = (read(&checked.text).0, checked.text.clone());
    checked.text
}

pub fn is_on(setting: &str) -> bool {
    in_file(&NOW.read().unwrap_or_else(|e| e.into_inner()).1, setting)
}

/// How a switch stands in the original's first file.
pub fn first(setting: &str) -> bool {
    in_file(TEXT, setting)
}

fn in_file(text: &str, setting: &str) -> bool {
    read(text).1.get(setting).and_then(switch).unwrap_or(false)
}

/// A switch, also one in quotes. NeoForge takes that for right too and leaves the file as it is, but the original then
/// stops the game (map, D107: ours reads it).
fn switch(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| {
        let written = value.as_str()?;
        let is = |word: &str| written.eq_ignore_ascii_case(word);
        is("true").then_some(true).or(is("false").then_some(false))
    })
}

fn read(text: &str) -> (Settings, Checked) {
    let checked = config_file::check(TEXT, text, |_, value| {
        if switch(value).is_some() {
            Verdict::Right
        } else {
            Verdict::Useless
        }
    });
    // Whatever was no switch was put right before.
    let on = |path: &str| checked.get(path).and_then(switch).unwrap_or(false);
    let settings = Settings {
        ignore_translated: on(IGNORE_TRANSLATED),
        hide_missing_recipes: on(HIDE_MISSING_RECIPES),
        adaptive_scaling: on(ADAPTIVE_SCALING),
        full_width: on(FULL_WIDTH),
        debug: on(DEBUG),
    };
    (settings, checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Settings = Settings {
        ignore_translated: false,
        hide_missing_recipes: false,
        adaptive_scaling: true,
        full_width: true,
        debug: false,
    };

    #[test]
    fn the_default_file_holds_the_originals_defaults() {
        let (settings, checked) = read(TEXT);
        assert_eq!(settings, FIRST);
        assert!(checked.right);
        assert_eq!(checked.text, TEXT);
    }

    #[test]
    fn a_wrong_value_becomes_the_default() {
        let wrong = TEXT.replace("adaptiveScaling = true", "adaptiveScaling = 1");
        let (settings, checked) = read(&wrong);
        assert_eq!((settings, checked.right), (FIRST, false));
        assert_eq!(checked.text, TEXT);
        let quoted = TEXT.replace("Overlays = false", "Overlays = \"True\"");
        let (settings, checked) = read(&quoted);
        assert!(settings.debug && checked.right);
    }

    #[test]
    fn the_button_changes_only_its_own_line() {
        let saved = set(FULL_WIDTH, false);
        assert_eq!(
            saved,
            TEXT.replace("fullWidthLayout = true", "fullWidthLayout = false")
        );
        assert!(!now().full_width);
        load(TEXT);
        assert_eq!(now(), FIRST);
    }
}
