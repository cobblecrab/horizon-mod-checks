//! What can be set: `config/framedblocks-client.toml` and `config/framedblocks-server.toml`, the original's files.
//!
//! Whoever draws a piece of the world and every part of the server read them while somebody may be changing them, so each value
//! stands on its own and nobody waits for anybody.
use crate::config_file::{self, Checked, Verdict};

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use mod_api::ConfigKind;
use toml_edit::Value;

/// The files as the original writes them the first time.
pub const CLIENT_TEXT: &str = include_str!("client.toml");
pub const SERVER_TEXT: &str = include_str!("server.toml");

pub fn text(file: ConfigKind) -> &'static str {
    if file == ConfigKind::Client { CLIENT_TEXT } else { SERVER_TEXT }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Switch,
    Number(i32, i32),
    /// One of these words. What it is worth is its place among them.
    Word(&'static [&'static str]),
}
use Kind::{Number, Switch, Word};

const SHOWN: Kind = Word(&["HIDDEN", "ICON", "DETAILED_TOGGLE", "DETAILED_ALWAYS"]);

pub struct Row {
    pub file: ConfigKind,
    /// Its table in the file, and its name there.
    pub path: &'static str,
    pub kind: Kind,
}

macro_rules! rows {
    ($($name:ident $file:ident $path:literal $kind:expr;)*) => {
        /// Every setting, in the order of the files.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum Set { $($name),* }
        pub const ROWS: &[Row] = &[$(Row { file: ConfigKind::$file, path: $path, kind: $kind }),*];
        const ALL: &[Set] = &[$(Set::$name),*];
    };
}

rows! {
    Ghosts Client "general.showGhostBlocks" Switch;
    OtherGhosts Client "general.altGhostRenderer" Switch;
    GhostOpacity Client "general.ghostRenderOpacity" Number(30, 255);
    FancyOutlines Client "general.fancyHitboxes" Switch;
    DetailedCulling Client "general.detailedCulling" Switch;
    Connected Client "general.conTexMode" Word(&["NONE", "FULL_FACE", "FULL_EDGE", "DETAILED"]);
    Messages Client "general.camoMessageVerbosity" Word(&["NONE", "DEFAULT", "DETAILED"]);
    SmoothWhenGlowing Client "general.forceAoOnGlowingBlocks" Switch;
    CamoOnItems Client "general.renderItemModelsWithCamo" Switch;
    SolidFrames Client "general.solidFrameMode" Word(&["NEVER", "DEFAULT", "ALWAYS"]);
    MarkedEdges Client "general.showButtonPlateTypeOverlay" Switch;
    MarkedCubes Client "general.showSpecialCubeTypeOverlay" Switch;
    CamoInJade Client "general.renderCamoInJade" Switch;
    CamoInJei Client "general.showCamoCraftingInJei" Switch;
    SawJeiOthers Client "general.useAlternativesInFramingSawJeiTransfer" Switch;
    PoweredJeiOthers Client "general.useAlternativesInPoweredFramingSawJeiTransfer" Switch;
    PoweredJeiItems Client "general.transferItemsInPoweredFramingSawJeiTransfer" Switch;
    HalfOutlines Client "general.doubleBlockPartIndicatorEnabled" Switch;
    MostSigns Client "overlay.maxOverlayMode" SHOWN;
    LockSign Client "overlay.stateLockMode" SHOWN;
    WaterSign Client "overlay.toggleWaterlogMode" SHOWN;
    SlopeSign Client "overlay.toggleAltSlopeMode" SHOWN;
    ReinforcedSign Client "overlay.reinforcedMode" SHOWN;
    PrismSign Client "overlay.prismOffsetMode" SHOWN;
    SplitSign Client "overlay.splitLineMode" SHOWN;
    WindowSign Client "overlay.oneWayWindowMode" SHOWN;
    FrameSign Client "overlay.itemFrameBackgroundMode" SHOWN;
    TurnedSign Client "overlay.camoRotationMode" SHOWN;
    TrapdoorSign Client "overlay.trapdoorTextureRotationMode" SHOWN;
    CopycatSign Client "overlay.copycatStyleMode" SHOWN;
    BlockEntities Server "general.allowBlockEntities" Switch;
    Intangible Server "general.enableIntangibleFeature" Switch;
    OwnWindows Server "general.oneWayWindowOwnable" Switch;
    ConsumeCamo Server "general.consumeCamoItem" Switch;
    GlowstoneLight Server "general.glowstoneLightLevel" Number(0, 15);
    Fireproof Server "general.fireproofBlocks" Switch;
    SawCapacity Server "powered_framing_saw.energyCapacity" Number(100, 32767);
    SawInput Server "powered_framing_saw.maxReceive" Number(10, 32767);
    SawUse Server "powered_framing_saw.consumption" Number(1, 32767);
    SawTime Server "powered_framing_saw.craftingDuration" Number(5, 200);
}

impl Row {
    /// Its name behind the table's.
    pub fn name(&self) -> &'static str {
        self.path.rsplit('.').next().unwrap_or(self.path)
    }

    /// What it is called in the language files.
    pub fn label(&self) -> String {
        format!("config.framedblocks.{}.{}", if self.file == ConfigKind::Client { "client" } else { "server" }, self.name())
    }

    /// What a value in the file means; `None` for one it can't have.
    fn read(&self, value: &Value) -> Option<f64> {
        let word = || value.as_str();
        match self.kind {
            // The original lets "true" and "false" in quotes through as right, and then stops the game. Here they count (map, D107).
            Switch => value.as_bool().or_else(|| word()?.to_ascii_lowercase().parse().ok()).map(f64::from),
            Number(..) => value.as_float().or_else(|| value.as_integer().map(|whole| whole as f64)),
            // `EnumGetMethod.NAME_IGNORECASE`.
            Word(words) => words.iter().position(|known| word().is_some_and(|word| known.eq_ignore_ascii_case(word))).map(|at| at as f64),
        }
    }

    fn judge(&self, value: &Value) -> Verdict {
        match (self.kind, self.read(value)) {
            (_, None) => Verdict::Useless,
            (Number(least, _), Some(number)) if number < f64::from(least) => Verdict::Instead(i64::from(least).into()),
            (Number(_, most), Some(number)) if number > f64::from(most) => Verdict::Instead(i64::from(most).into()),
            _ => Verdict::Right,
        }
    }

    /// The value for the file.
    pub fn value(&self, value: i32) -> Value {
        match self.kind {
            Switch => (value != 0).into(),
            Number(..) => i64::from(value).into(),
            Word(words) => words[value as usize].into(),
        }
    }
}

/// Reads a file as the original does: what each of its settings is, and the file as it should be.
pub fn parse(file: ConfigKind, text: &str) -> (Vec<(Set, i32)>, Checked) {
    let rows = || ALL.iter().zip(ROWS).filter(move |(_, row)| row.file == file);
    let judge = |path: &str, value: &Value| rows().find(|(_, row)| row.path == path).map_or(Verdict::Useless, |(_, row)| row.judge(value));
    let checked = config_file::check(self::text(file), text, judge);
    // Java's `Number.intValue`: what comes after the point goes, and "nan" is 0.
    let values = rows().filter_map(|(set, row)| Some((*set, row.read(checked.get(row.path)?)? as i32))).collect();
    (values, checked)
}

static VALUES: LazyLock<Vec<AtomicI32>> = LazyLock::new(|| {
    let first = [ConfigKind::Client, ConfigKind::Server].into_iter().flat_map(|file| parse(file, text(file)).0);
    first.map(|(_, value)| AtomicI32::new(value)).collect()
});

pub fn get(set: Set) -> i32 {
    VALUES[set as usize].load(Ordering::Relaxed)
}

pub fn on(set: Set) -> bool {
    get(set) != 0
}

pub fn put(set: Set, value: i32) {
    VALUES[set as usize].store(value, Ordering::Relaxed);
}

/// Whether the players in the world still have to hear of a change.
static UNTOLD: AtomicBool = AtomicBool::new(false);

/// What only changes when a world starts, as in the original.
const AT_START: [Set; 6] = [Set::DetailedCulling, Set::CamoInJei, Set::SawCapacity, Set::SawInput, Set::SawUse, Set::SawTime];

/// Takes what a file says, and gives the file back as it should be. `first`: the game reads it for the first time.
pub fn load(file: ConfigKind, text: &str, first: bool) -> Checked {
    let (values, checked) = parse(file, text);
    for (set, value) in values {
        // These are for the next start of the world (`worldRestart`).
        if first || !AT_START.contains(&set) {
            put(set, value);
        }
    }
    if file == ConfigKind::Server {
        crate::crafting::forget();
        UNTOLD.store(true, Ordering::Relaxed);
    } else if first {
        models_load();
    }
    checked
}

/// What the server tells its players: its settings, in the order of the file.
pub fn to_tell() -> Vec<i32> {
    ALL.iter().zip(ROWS).filter(|(_, row)| row.file == ConfigKind::Server).map(|(set, _)| get(*set)).collect()
}

/// True once for each change.
pub fn untold() -> bool {
    UNTOLD.load(Ordering::Relaxed) && UNTOLD.swap(false, Ordering::Relaxed)
}

pub fn told(values: &[i32]) {
    let server = ALL.iter().zip(ROWS).filter(|(_, row)| row.file == ConfigKind::Server);
    for ((set, _), value) in server.zip(values) {
        put(*set, *value);
    }
}

/// The server's settings that blocks need.
#[derive(Clone, Copy, Debug)]
pub struct Server {
    pub block_entities: bool,
    pub intangibility: bool,
    pub consume_camo: bool,
    pub glowstone_light: u8,
    /// Only who put a one-way window down can turn it.
    pub windows_have_owners: bool,
    /// Nothing burns, whatever is in it.
    pub fireproof: bool,
    /// The powered framing saw: how much energy goes in it, how much at once, how much it uses each tick, and how many ticks one turn takes.
    pub saw_capacity: i32,
    pub saw_input: i32,
    pub saw_use: i32,
    pub saw_time: i32,
}

pub fn server() -> Server {
    Server {
        block_entities: on(Set::BlockEntities),
        intangibility: on(Set::Intangible),
        consume_camo: on(Set::ConsumeCamo),
        glowstone_light: get(Set::GlowstoneLight) as u8,
        windows_have_owners: on(Set::OwnWindows),
        fireproof: on(Set::Fireproof),
        saw_capacity: get(Set::SawCapacity),
        saw_input: get(Set::SawInput),
        saw_use: get(Set::SawUse),
        saw_time: get(Set::SawTime),
    }
}

/// The player's settings that the drawing needs.
#[derive(Clone, Copy, Debug)]
pub struct Client {
    /// Every outer side can be hidden by another frame, not only whole ones.
    pub detailed_culling: bool,
    /// Smooth light also on frames that glow from glowstone dust.
    pub smooth_when_glowing: bool,
    /// The dark filling of empty frames: always, never, or as each shape has it.
    pub solid_frames: Option<bool>,
}

pub fn client() -> Client {
    Client {
        detailed_culling: on(Set::DetailedCulling),
        smooth_when_glowing: on(Set::SmoothWhenGlowing),
        solid_frames: [Some(false), None, Some(true)][get(Set::SolidFrames) as usize],
    }
}

/// These two count from the moment the game loads its models: the edges on stone buttons and plates, and the corners of special cubes.
static MARKS: [AtomicBool; 2] = [const { AtomicBool::new(true) }; 2];

pub fn models_load() {
    MARKS[0].store(on(Set::MarkedEdges), Ordering::Relaxed);
    MARKS[1].store(on(Set::MarkedCubes), Ordering::Relaxed);
}

pub fn marked_edges() -> bool {
    MARKS[0].load(Ordering::Relaxed)
}

pub fn marked_cubes() -> bool {
    MARKS[1].load(Ordering::Relaxed)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
