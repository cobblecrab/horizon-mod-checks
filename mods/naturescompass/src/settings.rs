//! The settings: `config/naturescompass-common.toml` for what the server does and
//! `config/naturescompass-client.toml` for what a player sees, the original's files.
use std::sync::{Arc, LazyLock, RwLock};

use mod_api::ConfigKind;
use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

/// The files as the original writes them the first time. 
pub const COMMON_TEXT: &str = include_str!("common.toml");
pub const CLIENT_TEXT: &str = include_str!("client.toml");

/// NeoForge lets some values through as right that the original then can't use, such as a number among the
/// biomes. The original fails at the moment it wants to know, so this does too.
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
    pub radius_modifier: i32,
    pub sample_space_modifier: i32,
    pub biome_blacklist: Usable<Vec<String>>,
    pub default_xp_levels: i32,
    pub per_biome_xp_levels: Usable<Vec<String>>,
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
    pub fix_biome_names: bool,
    pub overlay_line_offset: i32,
    pub overlay_side: Side,
}

/// The whole numbers, and what each lies between.
const RANGES: [(&str, i32, i32); 7] = [
    ("General.maxNextSearches", 0, 10_000),
    ("General.radiusModifier", 0, 1_000_000),
    ("General.sampleSpaceModifier", 0, 1_000_000),
    ("General.defaultXpLevels", 0, 3),
    ("General.maxSamples", 0, 1_000_000),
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

/// A switch, also one in quotes. NeoForge takes that for right too and leaves the file as it is, but the original then stops
/// the game (map, D107: ours reads it).
fn switch(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| {
        let is = |word: &str| value.as_str().is_some_and(|written| written.eq_ignore_ascii_case(word));
        if is("true") { Some(true) } else { is("false").then_some(false) }
    })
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
        "General.biomeBlacklist" | "General.perBiomeXpLevels" => value.is_array(),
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
    /// Anything else was put right before, so there always is one.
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
        radius_modifier: values.whole("General.radiusModifier"),
        sample_space_modifier: values.whole("General.sampleSpaceModifier"),
        biome_blacklist: values.words("General.biomeBlacklist"),
        default_xp_levels: values.whole("General.defaultXpLevels"),
        per_biome_xp_levels: values.words("General.perBiomeXpLevels"),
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
        fix_biome_names: values.switch("Client.fixBiomeNames"),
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
                max_next_searches: 25,
                display_coordinates: true,
                radius_modifier: 2500,
                sample_space_modifier: 16,
                biome_blacklist: Ok(vec![]),
                default_xp_levels: 0,
                per_biome_xp_levels: Ok(vec![]),
                max_samples: 50_000,
                compass_durability: 0,
            }
        );
        let (client, checked) = parse_client(CLIENT_TEXT);
        assert!(checked.right);
        assert_eq!(
            client,
            Client {
                display_with_chat_open: true,
                fix_biome_names: true,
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
            ("radiusModifier", "2500", "-5", "0", 0),
            ("radiusModifier", "2500", "2000000", "1000000", 1_000_000),
            ("radiusModifier", "2500", "50.7", "50.7", 50),
            ("radiusModifier", "2500", "\"50\"", "2500", 2500),
            ("radiusModifier", "2500", "5000000000", "1000000", 1_000_000),
            ("radiusModifier", "2500", "true", "2500", 2500),
            ("radiusModifier", "2500", "nan", "nan", 0),
            ("radiusModifier", "2500", "inf", "1000000", 1_000_000),
        ];
        for (key, default, bad, good, used) in cases {
            let with = |value: &str| COMMON_TEXT.replace(&format!("{key} = {default}"), &format!("{key} = {value}"));
            let (common, checked) = parse_common(&with(bad));
            assert_eq!((checked.text, common.radius_modifier), (with(good), used), "{bad}");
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

    /// The pack owner's rule for all our mods (map, D107).
    #[test]
    fn a_switch_in_quotes_counts() {
        for (written, means) in [("\"true\"", true), ("\"false\"", false), ("\"FALSE\"", false)] {
            for name in ["allowTeleport", "displayCoordinates"] {
                let text = COMMON_TEXT.replace(&format!("{name} = true"), &format!("{name} = {written}"));
                let (common, checked) = parse_common(&text);
                let read = if name == "allowTeleport" { common.allow_teleport } else { common.display_coordinates };
                assert!(text != COMMON_TEXT && checked.right && checked.text == text, "the file stays");
                assert_eq!(read, means, "{name} = {written}");
            }
            for name in ["displayWithChatOpen", "fixBiomeNames"] {
                let text = CLIENT_TEXT.replace(&format!("{name} = true"), &format!("{name} = {written}"));
                let (client, checked) = parse_client(&text);
                let read = if name == "fixBiomeNames" { client.fix_biome_names } else { client.display_with_chat_open };
                assert!(text != CLIENT_TEXT && checked.right && checked.text == text, "the file stays");
                assert_eq!(read, means, "{name} = {written}");
            }
        }
        // Any other word is put right, as before.
        let (common, checked) = parse_common(&COMMON_TEXT.replace("allowTeleport = true", "allowTeleport = \"no\""));
        assert!(!checked.right && common.allow_teleport);
    }

    #[test]
    fn what_the_original_cannot_use_stays_and_cannot_be_used() {
        let text = COMMON_TEXT.replace("biomeBlacklist = []", "biomeBlacklist = [1, 2]");
        let (common, checked) = parse_common(&text);
        assert!(checked.right && checked.text == text && common.biome_blacklist.is_err());
        let (common, _) = parse_common(&COMMON_TEXT.replace("Blacklist = []", "Blacklist = [\"a:*\", 'b']"));
        assert_eq!(common.biome_blacklist, Ok(vec!["a:*".to_owned(), "b".to_owned()]));
    }
}
