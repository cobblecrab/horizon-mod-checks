//! The settings: `config/explorerscompass-common.toml` for what the server does and
//! `config/explorerscompass-client.toml` for what a player sees, the original's files.
use std::sync::{Arc, LazyLock, RwLock};

use mod_api::ConfigKind;
use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

/// The files as the original writes them the first time. NeoForge's own code wrote these two.
pub const COMMON_TEXT: &str = include_str!("common.toml");
pub const CLIENT_TEXT: &str = include_str!("client.toml");

/// NeoForge lets some lists through as right that the original then can't use, such as one of numbers. The original fails at
/// the moment it wants to know, so this does too.
#[derive(Clone, Debug, PartialEq)]
pub struct Unusable(&'static str);

impl Unusable {
    /// Why it failed, for the log.
    pub fn told(&self) -> String {
        format!("{} in the settings file can't be used as it is written", self.0)
    }
}

type Usable<T> = Result<T, Unusable>;

#[derive(Clone, Debug, PartialEq)]
pub struct Common {
    pub allow_teleport: bool,
    pub max_next_searches: i32,
    pub display_coordinates: bool,
    pub max_radius: i32,
    pub structure_blacklist: Usable<Vec<String>>,
    pub default_xp_levels: i32,
    pub per_structure_xp_levels: Usable<Vec<String>>,
    pub max_samples: i32,
    pub compass_durability: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub display_with_chat_open: bool,
    pub translate_structure_names: bool,
    pub overlay_line_offset: i32,
    pub overlay_side: Side,
}

/// The whole numbers, and what each lies between.
const RANGES: [(&str, i32, i32); 6] = [
    ("General.maxNextSearches", 0, 10_000),
    ("General.maxRadius", 0, 1_000_000),
    ("General.defaultXpLevels", 0, 3),
    ("General.maxSamples", 0, 100_000_000),
    ("General.compassDurability", 0, 10_000),
    ("Client.overlayLineOffset", 0, 50),
];

static COMMON: LazyLock<RwLock<Arc<Common>>> = LazyLock::new(|| RwLock::new(Arc::new(parse_common(COMMON_TEXT).0)));
static CLIENT: LazyLock<RwLock<Arc<Client>>> = LazyLock::new(|| RwLock::new(Arc::new(parse_client(CLIENT_TEXT).0)));

pub fn common() -> Arc<Common> {
    COMMON.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn client() -> Arc<Client> {
    CLIENT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn default_text(kind: ConfigKind) -> &'static str {
    match kind {
        ConfigKind::Client => CLIENT_TEXT,
        _ => COMMON_TEXT,
    }
}

/// Takes what a settings file says, and gives back the file as it should be.
pub fn load(kind: ConfigKind, text: &str) -> Checked {
    if kind == ConfigKind::Client {
        let (values, checked) = parse_client(text);
        *CLIENT.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(values);
        checked
    } else {
        let (values, checked) = parse_common(text);
        *COMMON.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(values);
        checked
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64))
}

/// On or off. In quotes it is right for the file too, and then the original stops the game. Here it is read (D106).
fn switch(value: &Value) -> Option<bool> {
    let word = value.as_str().unwrap_or_default();
    value.as_bool().or_else(|| [true, false].into_iter().find(|on| word.eq_ignore_ascii_case(&on.to_string())))
}

fn side(value: &Value) -> Option<Side> {
    match value.as_str()?.to_ascii_uppercase().as_str() {
        "LEFT" => Some(Side::Left),
        "RIGHT" => Some(Side::Right),
        _ => None,
    }
}

fn judge(path: &str, value: &Value) -> Verdict {
    if let Some(&(_, min, max)) = RANGES.iter().find(|(name, ..)| *name == path) {
        return match number(value) {
            None => Verdict::Useless,
            // Any number between the two is right, also 50.7. What isn't a number at all stays, and is wrong each time.
            Some(number) if (f64::from(min)..=f64::from(max)).contains(&number) => Verdict::Right,
            Some(number) if number.is_nan() => Verdict::Instead(value.clone()),
            Some(number) => Verdict::Instead(i64::from(if number < f64::from(min) { min } else { max }).into()),
        };
    }
    let right = match path {
        "General.structureBlacklist" | "General.perStructureXpLevels" => value.is_array(),
        "Client.overlaySide" => side(value).is_some(),
        _ => switch(value).is_some(),
    };
    if right { Verdict::Right } else { Verdict::Useless }
}

/// The values of a file that was put right.
struct Values<'a>(&'a Checked);

impl Values<'_> {
    fn whole(&self, path: &str) -> i32 {
        // Java cuts off what is behind the point.
        self.0.get(path).and_then(number).unwrap_or_default() as i32
    }
    fn switch(&self, path: &str) -> bool {
        self.0.get(path).and_then(switch).unwrap_or(true)
    }
    fn words(&self, path: &'static str) -> Usable<Vec<String>> {
        let list = self.0.get(path).and_then(Value::as_array).ok_or(Unusable(path))?;
        list.iter().map(|word| word.as_str().map(str::to_owned).ok_or(Unusable(path))).collect()
    }
}

pub(crate) fn parse_common(text: &str) -> (Common, Checked) {
    let checked = config_file::check(COMMON_TEXT, text, judge);
    let values = Values(&checked);
    let common = Common {
        allow_teleport: values.switch("General.allowTeleport"),
        max_next_searches: values.whole("General.maxNextSearches"),
        display_coordinates: values.switch("General.displayCoordinates"),
        max_radius: values.whole("General.maxRadius"),
        structure_blacklist: values.words("General.structureBlacklist"),
        default_xp_levels: values.whole("General.defaultXpLevels"),
        per_structure_xp_levels: values.words("General.perStructureXpLevels"),
        max_samples: values.whole("General.maxSamples"),
        compass_durability: values.whole("General.compassDurability"),
    };
    (common, checked)
}

fn parse_client(text: &str) -> (Client, Checked) {
    let checked = config_file::check(CLIENT_TEXT, text, judge);
    let values = Values(&checked);
    let client = Client {
        display_with_chat_open: values.switch("Client.displayWithChatOpen"),
        translate_structure_names: values.switch("Client.translateStructureNames"),
        overlay_line_offset: values.whole("Client.overlayLineOffset"),
        overlay_side: checked.get("Client.overlaySide").and_then(side).unwrap_or(Side::Left),
    };
    (client, checked)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// For the tests that change the settings, which are one for the whole game.
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ALONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn the_default_files_hold_the_originals_defaults() {
        let (common, checked) = parse_common(COMMON_TEXT);
        assert!(checked.right);
        assert_eq!(
            common,
            Common {
                allow_teleport: true,
                max_next_searches: 100,
                display_coordinates: true,
                max_radius: 10_000,
                structure_blacklist: Ok(vec![]),
                default_xp_levels: 0,
                per_structure_xp_levels: Ok(vec![]),
                max_samples: 100_000,
                compass_durability: 0,
            }
        );
        let (client, checked) = parse_client(CLIENT_TEXT);
        assert!(checked.right);
        assert_eq!(
            client,
            Client {
                display_with_chat_open: true,
                translate_structure_names: true,
                overlay_line_offset: 1,
                overlay_side: Side::Left,
            }
        );
        // An empty file gets the text written anew, which has to be the original's.
        assert_eq!(parse_common("").1.text, COMMON_TEXT);
        assert_eq!(parse_client("").1.text, CLIENT_TEXT);
    }

    /// What NeoForge's own code made of each of these, seen by running it (26.1.2.130).
    #[test]
    fn values_are_corrected_as_neoforge_does() {
        let cases = [
            ("maxRadius", "10000", "-5", "0", 0),
            ("maxRadius", "10000", "2000000", "1000000", 1_000_000),
            ("maxRadius", "10000", "50.7", "50.7", 50),
            ("maxRadius", "10000", "\"50\"", "10000", 10_000),
            ("maxRadius", "10000", "5000000000", "1000000", 1_000_000),
            ("maxRadius", "10000", "true", "10000", 10_000),
            ("maxRadius", "10000", "nan", "nan", 0),
            ("maxRadius", "10000", "inf", "1000000", 1_000_000),
        ];
        for (key, default, bad, good, used) in cases {
            let with = |value: &str| COMMON_TEXT.replace(&format!("{key} = {default}"), &format!("{key} = {value}"));
            let (common, checked) = parse_common(&with(bad));
            assert_eq!((checked.text, common.max_radius), (with(good), used), "{bad}");
        }
        let levels = |value: &str| {
            let text = COMMON_TEXT.replace("defaultXpLevels = 0", &format!("defaultXpLevels = {value}"));
            parse_common(&text).0.default_xp_levels
        };
        assert_eq!((levels("2.9"), levels("3.2"), levels("9")), (2, 3, 3));
        let sided = |value: &str| {
            let (client, checked) = parse_client(&CLIENT_TEXT.replace("\"LEFT\"\n", &format!("{value}\n")));
            (client.overlay_side, checked.right)
        };
        assert_eq!(sided("\"Right\""), (Side::Right, true));
        assert_eq!(sided("\"MIDDLE\""), (Side::Left, false));
        assert_eq!(sided("1"), (Side::Left, false));
    }

    #[test]
    fn a_switch_in_quotes_is_read() {
        for (written, on, right) in [
            ("\"true\"", true, true),
            ("\"FALSE\"", false, true),
            ("'false'", false, true),
            ("\"yes\"", true, false),
            ("\"\"", true, false),
            ("0", true, false),
        ] {
            let text = COMMON_TEXT.replace("allowTeleport = true", &format!("allowTeleport = {written}"));
            let text = text.replace("displayCoordinates = true", &format!("displayCoordinates = {written}"));
            let (common, checked) = parse_common(&text);
            assert_eq!((common.allow_teleport, common.display_coordinates, checked.right), (on, on, right), "{written}");
            // The file stays as it was written, unless the word means nothing.
            assert_eq!(checked.text, if right { text } else { COMMON_TEXT.to_owned() }, "{written}");
            let text = CLIENT_TEXT.replace("ChatOpen = true", &format!("ChatOpen = {written}"));
            let (client, checked) = parse_client(&text.replace("Names = true", &format!("Names = {written}")));
            assert_eq!((client.display_with_chat_open, client.translate_structure_names, checked.right), (on, on, right), "{written}");
        }
    }

    #[test]
    fn what_the_original_cannot_use_stays_and_cannot_be_used() {
        let text = COMMON_TEXT.replace("structureBlacklist = []", "structureBlacklist = [1, 2]");
        let (common, checked) = parse_common(&text);
        assert!(checked.right && checked.text == text && common.structure_blacklist.is_err());
        let (common, _) = parse_common(&COMMON_TEXT.replace("Blacklist = []", "Blacklist = [\"a:*\", 'b']"));
        assert_eq!(common.structure_blacklist, Ok(vec!["a:*".to_owned(), "b".to_owned()]));
    }
}
