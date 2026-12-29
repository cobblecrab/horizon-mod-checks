//! The config file, `config/rangedpumps-server.toml`. A world's own copy in its `serverconfig/` folder wins over it.
use std::sync::RwLock;

use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

const RANGE: &str = "pump.range";
const SPEED: &str = "pump.speed";
const TANK: &str = "pump.tankCapacity";
const ENERGY: &str = "pump.energyCapacity";
const PER_MOVE: &str = "pump.energyUsagePerMove";
const PER_DRAIN: &str = "pump.energyUsagePerDrain";
const USE_ENERGY: &str = "pump.useEnergy";
const REPLACE: &str = "pump.replaceLiquidWithBlock";
const BLOCK: &str = "pump.blockIdToReplaceLiquidsWith";

/// The file as the original writes it the first time.
pub const DEFAULT_TEXT: &str = "\
[pump]
\t#The range of the pump
\t# Default: 64
\t# Range: 0 ~ 1024
\trange = 64
\t#The interval in ticks for when to move on to the next block (higher is slower)
\t# Default: 8
\t# Range: 0 ~ 1024
\tspeed = 8
\t#The capacity of the internal pump tank
\t# Default: 32000
\t# Range: > 1000
\ttankCapacity = 32000
\t#The capacity of the energy storage
\t# Default: 32000
\t# Range: > 0
\tenergyCapacity = 32000
\t#Energy drained when moving to the next block
\t# Default: 0
\t# Range: > 0
\tenergyUsagePerMove = 0
\t#Energy drained when draining liquid
\t# Default: 100
\t# Range: > 0
\tenergyUsagePerDrain = 100
\t#Whether the pump uses energy to work
\tuseEnergy = true
\t#Replaces liquids that are removed with a block defined in 'blockIdToReplaceLiquidsWith' (to reduce lag)
\treplaceLiquidWithBlock = true
\t#The block that liquids are replaced with when 'replaceLiquidWithBlock' is true
\tblockIdToReplaceLiquidsWith = \"minecraft:stone\"
";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub range: i32,
    pub speed: i32,
    pub tank: i32,
    pub energy: i32,
    pub per_move: i32,
    pub per_drain: i32,
    pub use_energy: bool,
    pub replace: bool,
    /// The block that liquids are replaced with: `block` has its name.
    pub block: usize,
}

impl Settings {
    pub const DEFAULT: Self = Self {
        range: 64,
        speed: 8,
        tank: 32_000,
        energy: 32_000,
        per_move: 0,
        per_drain: 100,
        use_energy: true,
        replace: true,
        block: 0,
    };
}

/// Region threads read these while the config loader may be writing them.
static CURRENT: RwLock<Settings> = RwLock::new(Settings::DEFAULT);
/// Every name that a block to replace liquids with had since the game started.
static BLOCKS: RwLock<Vec<String>> = RwLock::new(Vec::new());

pub fn get() -> Settings {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

pub fn block(number: usize) -> Option<String> {
    BLOCKS.read().unwrap_or_else(|e| e.into_inner()).get(number).cloned()
}

fn number_of(block: &str) -> usize {
    let mut blocks = BLOCKS.write().unwrap_or_else(|e| e.into_inner());
    blocks.iter().position(|known| known == block).unwrap_or_else(|| {
        blocks.push(block.to_owned());
        blocks.len() - 1
    })
}

pub fn set(settings: Settings) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = settings;
}

/// Reads the settings as the original does. A missing or unusable one becomes its default, and a number outside its range
/// the nearest end.
pub fn parse(text: &str) -> (Settings, Checked) {
    let checked = config_file::check(DEFAULT_TEXT, text, judge);
    let default = Settings::DEFAULT;
    // Java's `Number.intValue`: what comes after the point goes, and "nan" is 0.
    let whole = |path, default| checked.get(path).and_then(number).map_or(default, |number| number as i32);
    let yes = |path, default| checked.get(path).and_then(switch).unwrap_or(default);
    let block = checked.get(BLOCK).and_then(Value::as_str).unwrap_or("minecraft:stone");
    let settings = Settings {
        range: whole(RANGE, default.range),
        speed: whole(SPEED, default.speed),
        tank: whole(TANK, default.tank),
        energy: whole(ENERGY, default.energy),
        per_move: whole(PER_MOVE, default.per_move),
        per_drain: whole(PER_DRAIN, default.per_drain),
        use_energy: yes(USE_ENERGY, default.use_energy),
        replace: yes(REPLACE, default.replace),
        block: number_of(block),
    };
    (settings, checked)
}

fn judge(setting: &str, value: &Value) -> Verdict {
    let useless_unless = |right| if right { Verdict::Right } else { Verdict::Useless };
    let (min, max) = match setting {
        USE_ENERGY | REPLACE => return useless_unless(switch(value).is_some()),
        BLOCK => return useless_unless(value.is_str()),
        RANGE | SPEED => (0, 1024),
        TANK => (1000, i32::MAX),
        _ => (0, i32::MAX),
    };
    match number(value) {
        Some(number) if number < f64::from(min) => Verdict::Instead(i64::from(min).into()),
        Some(number) if number > f64::from(max) => Verdict::Instead(i64::from(max).into()),
        Some(_) => Verdict::Right,
        None => Verdict::Useless,
    }
}

fn number(value: &Value) -> Option<f64> {
    value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64))
}

/// A yes or no, also in quotes (map, D107).
fn switch(value: &Value) -> Option<bool> {
    let word = || value.as_str()?.to_ascii_lowercase().parse().ok();
    value.as_bool().or_else(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(line: &str, instead: &str) -> (Settings, Checked) {
        assert!(DEFAULT_TEXT.contains(line), "{line}");
        parse(&DEFAULT_TEXT.replace(line, instead))
    }

    #[test]
    fn the_first_file_is_right_and_has_the_defaults() {
        for (text, right) in [(DEFAULT_TEXT, true), ("", false)] {
            let (settings, checked) = parse(text);
            assert_eq!(settings, Settings { block: settings.block, ..Settings::DEFAULT });
            assert_eq!(block(settings.block).as_deref(), Some("minecraft:stone"));
            assert_eq!((checked.text.as_str(), checked.right), (DEFAULT_TEXT, right));
        }
    }

    #[test]
    fn numbers_outside_their_range_move_to_its_end() {
        for (line, instead, range, speed, tank, right) in [
            ("range = 64", "range = 1024", 1024, 8, 32_000, true),
            ("range = 64", "range = 1025", 1024, 8, 32_000, false),
            ("range = 64", "range = -1", 0, 8, 32_000, false),
            ("range = 64", "range = \"5\"", 64, 8, 32_000, false),
            ("speed = 8", "speed = 0", 64, 0, 32_000, true),
            ("speed = 8", "speed = 2.9", 64, 2, 32_000, true),
            ("speed = 8", "speed = 5000", 64, 1024, 32_000, false),
            ("tankCapacity = 32000", "tankCapacity = 999", 64, 8, 1000, false),
            ("tankCapacity = 32000", "tankCapacity = 99999999999", 64, 8, i32::MAX, false),
        ] {
            let (settings, checked) = with(line, instead);
            assert_eq!((settings.range, settings.speed, settings.tank, checked.right), (range, speed, tank, right), "{instead}");
        }
        let (settings, ..) = with("energyCapacity = 32000", "energyCapacity = 0");
        assert_eq!(settings.energy, 0);
        let (settings, ..) = with("energyUsagePerMove = 0", "energyUsagePerMove = 7");
        assert_eq!((settings.per_move, settings.per_drain), (7, 100));
        let (settings, ..) = with("energyUsagePerDrain = 100", "energyUsagePerDrain = 7");
        assert_eq!((settings.per_move, settings.per_drain), (0, 7));
    }

    /// The original lets `"false"` in quotes through as right, and then stops the game on it. Ours reads the word (map,
    /// D107).
    #[test]
    fn a_yes_or_no_in_quotes_counts() {
        for (found, yes, right) in [("false", false, true), ("\"False\"", false, true), ("\"no\"", true, false), ("0", true, false)] {
            let (settings, checked) = with("useEnergy = true", &format!("useEnergy = {found}"));
            assert_eq!((settings.use_energy, settings.replace, checked.right), (yes, true, right), "{found}");
            let (settings, checked) = with("WithBlock = true", &format!("WithBlock = {found}"));
            assert_eq!((settings.use_energy, settings.replace, checked.right), (true, yes, right), "{found}");
        }
    }

    #[test]
    fn any_text_is_a_block_and_nothing_else_is() {
        for (found, name, right) in [("\"\"", "", true), ("\"dirt\"", "dirt", true), ("5", "minecraft:stone", false)] {
            let (settings, checked) = with("\"minecraft:stone\"", found);
            assert_eq!((block(settings.block).as_deref(), checked.right), (Some(name), right), "{found}");
        }
    }
}
