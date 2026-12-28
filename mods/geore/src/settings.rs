//! The settings: `config/geore-common.toml` and `config/geore-client.toml`, the original's files.
//!
//! Growing blocks and the threads that make the world read them while a player changes them, so each value stands on its
//! own and nobody waits for anybody.
use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use mod_api::ConfigKind;
use toml_edit::Value;

use crate::ID;
use crate::config_file::{self, Checked, Verdict};
use crate::ores::{ORES, SWITCHES};

/// The files as the original writes them the first time.
pub const COMMON_TEXT: &str = include_str!("common.toml");
pub const CLIENT_TEXT: &str = "\
#Client settings
[Client]
\t#The intensity of the spyglass color overlay (0.5 = 50%) [Default: 0.5]
\t# Default: 0.5
\t# Range: 0.01 ~ 1.0
\tspyglassIntensity = 0.5
";

/// The switches for the game's own ores come first, then the two for pistons, then the other mods' ores.
const OWN: usize = 11;
/// Budding blocks stop a piston instead of breaking.
pub const STOPS_PISTONS: usize = OWN;
/// Other mods may pick budding blocks up.
pub const MOVABLE: usize = OWN + 1;
const GROWTH: usize = SWITCHES.len() + 2;
const SPAWNS: usize = GROWTH + ORES.len();
/// How strongly a spyglass colours what is seen.
pub const INTENSITY: usize = SPAWNS + ORES.len();
const COUNT: usize = INTENSITY + 1;

/// The switch that lets something grow in new ground, by its place in [`SWITCHES`].
pub const fn switch(index: usize) -> usize {
    if index < OWN { index } else { index + 2 }
}
/// How fast an ore grows, by its place in [`ORES`].
pub const fn growth(ore: usize) -> usize {
    GROWTH + ore
}
/// How often an ore's geodes are found, by its place in [`ORES`].
pub const fn spawns(ore: usize) -> usize {
    SPAWNS + ore
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Switch { default: bool },
    Number { default: f64, min: f64, max: f64 },
}

pub struct Row {
    /// The table in the file, and the name in it.
    pub table: &'static str,
    pub key: &'static str,
    /// The name the game keeps it under for the page in Options > Mods.
    pub page: String,
    pub kind: Kind,
}

impl Row {
    /// The heading it is under on the page.
    pub fn heading(&self) -> &str {
        self.table.rsplit('.').next().unwrap_or(self.table)
    }
    /// What it is called in the language files.
    pub fn label(&self) -> String {
        let name = if self.table.contains('.') {
            format!("{}.{}", self.table, self.key)
        } else {
            self.key.to_owned()
        };
        format!("geore.configuration.{name}")
    }
    fn default(&self) -> f64 {
        match self.kind {
            Kind::Switch { default } => f64::from(default),
            Kind::Number { default, .. } => default,
        }
    }
    /// Where it is in the file.
    pub fn path(&self) -> String {
        format!("{}.{}", self.table, self.key)
    }
    /// What a value in the file means; `None` for one it can't have.
    fn read(&self, value: &Value) -> Option<f64> {
        match self.kind {
            // The original lets "true" and "false" in quotes through as right, and then can't use them: see `is_on`.
            Kind::Switch { .. } => {
                let word = || value.as_str()?.to_ascii_lowercase().parse::<bool>().ok();
                value.as_bool().map(f64::from).or_else(|| word().map(|_| UNREADABLE))
            }
            Kind::Number { .. } => value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64)),
        }
    }
    fn judge(&self, value: &Value) -> Verdict {
        match (self.kind, self.read(value)) {
            (_, None) => Verdict::Useless,
            (Kind::Number { min, max, .. }, Some(number)) if !(min..=max).contains(&number) => {
                Verdict::Instead(number.clamp(min, max).into())
            }
            _ => Verdict::Right,
        }
    }
    /// What the page in Options > Mods says.
    pub fn read_page(&self, text: &str) -> Option<f64> {
        match self.kind {
            Kind::Switch { .. } => text.trim().parse().ok().map(|on: bool| f64::from(on)),
            Kind::Number { min, max, .. } => {
                text.trim().parse().ok().filter(|number: &f64| !number.is_nan()).map(|number| number.clamp(min, max))
            }
        }
    }
    pub fn write_page(&self, value: f64) -> String {
        match self.kind {
            Kind::Switch { .. } => (value != 0.0).to_string(),
            Kind::Number { .. } => format!("{value:?}"),
        }
    }
    /// The value for the file.
    pub fn value(&self, value: f64) -> Value {
        match self.kind {
            Kind::Switch { .. } => (value != 0.0).into(),
            Kind::Number { .. } => value.into(),
        }
    }
    fn file(&self) -> ConfigKind {
        match self.table {
            "Client" => ConfigKind::Client,
            _ => ConfigKind::Common,
        }
    }
}

/// Every setting, in the order of the files.
pub static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let toggle = |table, key, page: String, default| Row {
        table,
        key,
        page,
        kind: Kind::Switch { default },
    };
    let grow = |&(name, key, modded): &(&str, &'static str, bool)| {
        let table = if modded { "ModdedGeneration" } else { "General" };
        toggle(table, key, format!("generate.{name}"), !modded)
    };
    let (own, modded) = SWITCHES.split_at(OWN);
    let mut rows: Vec<Row> = own.iter().map(grow).collect();
    let pistons = "disablePistonPushForBuddingGeOre";
    rows.push(toggle("General", pistons, "stops_pistons".into(), false));
    rows.push(toggle("General", "disableImmovability", "movable".into(), false));
    rows.extend(modded.iter().map(grow));
    for (table, page) in [("Balancing.Growth", "growth"), ("Balancing.GeOreSpawnRate", "spawns")] {
        rows.extend(ORES.iter().map(|&(ore, _)| Row {
            table,
            key: ore,
            page: format!("{page}.{ore}"),
            kind: Kind::Number { default: 1.0, min: 0.01, max: 5.0 },
        }));
    }
    rows.push(Row {
        table: "Client",
        key: "spyglassIntensity",
        page: "spyglass".into(),
        kind: Kind::Number { default: 0.5, min: 0.01, max: 1.0 },
    });
    assert_eq!(rows.len(), COUNT);
    rows
});

static VALUES: LazyLock<[AtomicU64; COUNT]> =
    LazyLock::new(|| std::array::from_fn(|i| AtomicU64::new(ROWS[i].default().to_bits())));

pub fn number(setting: usize) -> f64 {
    f64::from_bits(VALUES[setting].load(Ordering::Relaxed))
}
/// What a switch says that is written in quotes.
const UNREADABLE: f64 = f64::NAN;

/// Whether it can be used at all. No number says what a switch in quotes does.
pub fn is_readable(setting: usize) -> bool {
    !matches!(ROWS[setting].kind, Kind::Switch { .. }) || !number(setting).is_nan()
}
/// Why the game stops, for the crash report.
pub fn told(setting: usize) -> String {
    let key = ROWS[setting].key;
    format!("[{ID}] {key} in geore-common.toml is written in quotes, which the mod can't read. Take the quotes away.")
}
/// Asked about a switch in quotes, the original fails with a ClassCastException, which stops the game. So does this.
pub fn is_on(setting: usize) -> bool {
    assert!(is_readable(setting), "{}", told(setting));
    number(setting) != 0.0
}
pub fn set(setting: usize, value: f64) {
    let before = VALUES[setting].swap(value.to_bits(), Ordering::Relaxed);
    if setting == STOPS_PISTONS && before != value.to_bits() {
        PISTONS_CHANGED.store(true, Ordering::Release);
    }
}

/// Whether how budding blocks take a piston changed since the last question.
static PISTONS_CHANGED: AtomicBool = AtomicBool::new(false);

pub fn pistons_changed() -> bool {
    PISTONS_CHANGED.swap(false, Ordering::AcqRel)
}

pub fn default_text(file: ConfigKind) -> &'static str {
    match file {
        ConfigKind::Client => CLIENT_TEXT,
        _ => COMMON_TEXT,
    }
}

/// Reads one file: every setting in it, and the file as it should be. A missing or unusable value becomes the default and
/// one outside its range the nearest end, as in the original.
pub fn parse(file: ConfigKind, text: &str) -> (Vec<(usize, f64)>, Checked) {
    static PLACES: LazyLock<HashMap<String, usize>> =
        LazyLock::new(|| ROWS.iter().enumerate().map(|(setting, row)| (row.path(), setting)).collect());
    let judge = |path: &str, value: &Value| match PLACES.get(path) {
        Some(&setting) => ROWS[setting].judge(value),
        None => Verdict::Useless,
    };
    let checked = config_file::check(default_text(file), text, judge);
    let of_file = ROWS.iter().enumerate().filter(|(_, row)| row.file() == file);
    let value = |row: &Row| checked.get(&row.path()).and_then(|value| row.read(value));
    let values = of_file.map(|(setting, row)| (setting, value(row).unwrap_or(row.default()))).collect();
    (values, checked)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// For the tests that change the settings, which are one for the whole game.
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ALONE.lock().unwrap_or_else(|e| e.into_inner())
    }
    const COMMON: ConfigKind = ConfigKind::Common;

    fn value(text: &str, setting: usize) -> f64 {
        let (values, _) = parse(COMMON, text);
        values.iter().find(|(other, _)| *other == setting).unwrap().1
    }

    /// The files are the original's own, so this also compares every default with it.
    #[test]
    fn the_files_hold_every_setting_with_its_default() {
        for (file, count) in [(COMMON, COUNT - 1), (ConfigKind::Client, 1)] {
            let (values, checked) = parse(file, default_text(file));
            assert_eq!((values.len(), checked.right), (count, true));
            // An empty file gets the text written anew, which has to be the original's.
            assert_eq!(parse(file, "").1.text, default_text(file));
            for (setting, value) in values {
                assert!(checked.get(&ROWS[setting].path()).is_some());
                assert_eq!(value, ROWS[setting].default(), "{}", ROWS[setting].key);
            }
        }
    }

    /// Growth and spawn rates have the same names, in two tables.
    #[test]
    fn an_ore_has_a_growth_rate_and_a_spawn_rate() {
        let text = COMMON_TEXT.replacen("coal = 1.0", "coal = 2.5", 1);
        assert_eq!((value(&text, growth(0)), value(&text, spawns(0))), (2.5, 1.0));
        let mut checked = parse(COMMON, COMMON_TEXT).1;
        checked.set(&ROWS[growth(0)].path(), ROWS[growth(0)].value(2.5));
        assert_eq!(checked.text, text);
    }

    #[test]
    fn unusable_values_are_corrected_in_the_file() {
        for (bad, good) in [("9", "5.0"), ("0", "0.01"), ("'1.5'", "1.0"), ("inf", "5.0"), ("true", "1.0")] {
            let text = COMMON_TEXT.replacen("coal = 1.0", &format!("coal = {bad}"), 1);
            let corrected = COMMON_TEXT.replacen("coal = 1.0", &format!("coal = {good}"), 1);
            assert_eq!(parse(COMMON, &text).1.text, corrected, "{bad}");
        }
        let text = COMMON_TEXT.replace("generateCoalGeore = true", "generateCoalGeore = 1");
        assert_eq!(parse(COMMON, &text).1.text, COMMON_TEXT);
        let quoted = COMMON_TEXT.replace("generateCoalGeore = true", "generateCoalGeore = \"False\"");
        let (read, checked) = (value(&quoted, 0), parse(COMMON, &quoted).1.text);
        assert!(read.is_nan() && checked == quoted, "the file stays, and the switch can't be read");
        // A whole number is a number.
        assert_eq!(value("[ \"Balancing\" . Growth ]\n\"coal\" = 2", growth(0)), 2.0);
    }

    #[test]
    fn the_rows_are_where_the_code_looks_for_them() {
        for (i, (name, key, _)) in SWITCHES.iter().enumerate() {
            assert_eq!(ROWS[switch(i)].key, *key);
            assert_eq!(ROWS[switch(i)].page, format!("generate.{name}"));
        }
        assert_eq!(ROWS[STOPS_PISTONS].key, "disablePistonPushForBuddingGeOre");
        assert_eq!(ROWS[MOVABLE].key, "disableImmovability");
        assert_eq!(ROWS[INTENSITY].key, "spyglassIntensity");
        for (i, (ore, _)) in ORES.iter().enumerate() {
            assert_eq!(ROWS[growth(i)].label(), format!("geore.configuration.Balancing.Growth.{ore}"));
            assert_eq!(ROWS[spawns(i)].label(), format!("geore.configuration.Balancing.GeOreSpawnRate.{ore}"));
        }
    }
}
