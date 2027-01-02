//! What the original decides about a pop-up: whether it may come, where it is, and how long it stays. Free of game types.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use mod_api::ToastKind;

use crate::settings::Settings;

/// The classes of pop-ups Minecraft has. Those of a mod have none here: Horizon only says that a mod made them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Advancement,
    Recipe,
    System,
    Tutorial,
    /// The song that plays. The original can name its class, but the game never asks about it.
    Music,
    Modded,
}

const PACKAGE: &str = "net.minecraft.client.gui.components.toasts.";

impl Kind {
    pub fn of(kind: ToastKind) -> Self {
        match kind {
            ToastKind::Advancement => Self::Advancement,
            ToastKind::Recipe => Self::Recipe,
            ToastKind::Tutorial => Self::Tutorial,
            ToastKind::System => Self::System,
            ToastKind::Mod => Self::Modded,
            _ => Self::Music,
        }
    }

    pub fn of_class(name: &str) -> Option<Self> {
        Some(match name.strip_prefix(PACKAGE)? {
            "AdvancementToast" => Self::Advancement,
            "RecipeToast" => Self::Recipe,
            "SystemToast" => Self::System,
            "TutorialToast" => Self::Tutorial,
            "NowPlayingToast" => Self::Music,
            _ => return None,
        })
    }

    /// As Java writes its class in the log.
    pub fn told(self) -> String {
        let name = match self {
            Self::Advancement => "AdvancementToast",
            Self::Recipe => "RecipeToast",
            Self::System => "SystemToast",
            Self::Tutorial => "TutorialToast",
            Self::Music => "NowPlayingToast",
            Self::Modded => return "a toast of another mod".to_owned(),
        };
        format!("class {PACKAGE}{name}")
    }
}

/// Whether a pop-up may not come.
pub fn blocked(kind: Kind, settings: &Settings) -> bool {
    // Java shows the song without asking anybody.
    if kind == Kind::Music {
        return false;
    }
    let modded = kind == Kind::Modded;
    settings.all
        || settings.all_vanilla && !modded
        || settings.all_modded && modded
        || settings.kinds.contains(&kind)
        || match kind {
            Kind::Advancement => settings.advancements,
            Kind::Recipe => settings.recipes,
            Kind::System => settings.system,
            Kind::Tutorial => settings.tutorial,
            Kind::Music | Kind::Modded => false,
        }
}

/// The upper left corner of a pop-up of `size` in a window of `width`. `slot` is its first row, `order` how many newer ones there are.
pub fn place(
    settings: &Settings,
    width: f32,
    size: [f32; 2],
    slot: usize,
    order: usize,
    portion: f32,
) -> [f32; 2] {
    let [w, h] = size;
    let portion = if settings.no_slide { 1.0 } else { portion };
    let [x, y] = if settings.top_down {
        [
            if settings.start_left { 0.0 } else { width - w },
            (order as f32 - 1.0) * h + h * portion,
        ]
    } else if settings.start_left {
        [-w + w * portion, slot as f32 * h]
    } else {
        [width - w * portion, slot as f32 * h]
    };
    [x + settings.offset[0], y + settings.offset[1]]
}

/// Frames the game has made.
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// A frame begins, also one that shows the last frame's pop-ups again.
pub fn frame() {
    FRAMES.fetch_add(1, Relaxed);
}

pub fn frames() -> u64 {
    FRAMES.load(Relaxed)
}

/// One pop-up on the screen. `id` is a moment that no other pop-up has.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    id: Instant,
    slot: usize,
    span: usize,
    since: u64,
    /// Whether it slides in or stays, as opposed to leaving.
    visible: bool,
    /// It has to slide in again, and Horizon's slide has forgotten whether it was visible.
    again: bool,
}

/// The rows of the screen, and who has which.
#[derive(Default)]
pub struct Rows {
    /// Oldest first.
    shown: Vec<Shown>,
}

impl Rows {
    /// Lets go of whatever the game took away by itself.
    pub fn keep(&mut self, there: impl Fn(Instant) -> bool) {
        self.shown.retain(|one| there(one.id));
    }

    pub fn remove(&mut self, id: Instant) {
        self.shown.retain(|one| one.id != id);
    }

    pub fn has(&self, id: Instant) -> bool {
        self.shown.iter().any(|one| one.id == id)
    }

    /// All ids, oldest first.
    pub fn ids(&self) -> Vec<Instant> {
        self.shown.iter().map(|one| one.id).collect()
    }

    /// Whether the setting still keeps it on the screen. The setting says "ticks", but the original counts frames.
    pub fn forced(&self, id: Instant, settings: &Settings, now: u64) -> bool {
        let since = self
            .shown
            .iter()
            .find(|one| one.id == id)
            .map(|one| one.since);
        since.is_some_and(|since| now - since <= settings.force_time)
    }

    /// Takes note of what its slide said, and gives what really changed.
    pub fn changed(&mut self, id: Instant, said: Option<bool>) -> Option<bool> {
        let one = self.shown.iter_mut().find(|one| one.id == id)?;
        let before = one.visible;
        one.visible = said.unwrap_or(before && !one.again);
        one.again = false;
        (one.visible != before).then_some(one.visible)
    }

    /// It slides in anew from the next frame on. Whether it was visible.
    pub fn again(&mut self, id: Instant) -> bool {
        let Some(one) = self.shown.iter_mut().find(|one| one.id == id) else { return false };
        one.again = true;
        one.visible
    }

    /// Its first row, and how many newer ones there are.
    pub fn spot(&self, id: Instant) -> Option<(usize, usize)> {
        let at = self.shown.iter().position(|one| one.id == id)?;
        Some((self.shown[at].slot, self.shown.len() - 1 - at))
    }

    /// Gives it the first `span` free rows next to each other, if there are any.
    pub fn admit(&mut self, id: Instant, span: usize, count: usize, now: u64) -> Option<usize> {
        let taken = |row: usize| {
            self.shown
                .iter()
                .any(|one| (one.slot..one.slot + one.span).contains(&row))
        };
        let slot =
            (0..(count + 1).saturating_sub(span)).find(|&slot| !(slot..slot + span).any(taken))?;
        self.shown.push(Shown {
            id,
            slot,
            span,
            since: now,
            visible: false,
            again: false,
        });
        Some(slot)
    }
}

/// A moment later than every one given before.
pub fn moment(last: &mut Option<Instant>) -> Instant {
    let now = Instant::now();
    let next = last.map_or(now, |last| now.max(last + Duration::from_nanos(1)));
    *last = Some(next);
    next
}

/// The key was pressed: every pop-up goes.
static CLEAR: AtomicBool = AtomicBool::new(false);
/// The settings changed: every pop-up goes, and the song's too.
static ANEW: AtomicBool = AtomicBool::new(false);

pub fn ask_clear() {
    CLEAR.store(true, Relaxed);
}

pub fn ask_anew() {
    ANEW.store(true, Relaxed);
}

/// Whether every pop-up goes, and whether the song's does. Once.
pub fn asked() -> (bool, bool) {
    let anew = ANEW.swap(false, Relaxed);
    (CLEAR.swap(false, Relaxed) || anew, anew)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{DEFAULT_TEXT, parse};

    fn settings(change: impl FnOnce(&mut Settings)) -> Settings {
        let mut settings = parse(DEFAULT_TEXT).0;
        change(&mut settings);
        settings
    }
    const ALL: [Kind; 6] = [
        Kind::Advancement,
        Kind::Recipe,
        Kind::System,
        Kind::Tutorial,
        Kind::Modded,
        Kind::Music,
    ];

    fn those_blocked(change: impl FnOnce(&mut Settings)) -> Vec<Kind> {
        let settings = settings(change);
        ALL.into_iter()
            .filter(|&kind| blocked(kind, &settings))
            .collect()
    }
    fn none(s: &mut Settings) {
        (s.advancements, s.recipes, s.tutorial) = (false, false, false);
    }

    #[test]
    fn each_setting_blocks_its_own_kinds_and_never_the_song() {
        use Kind::*;
        assert_eq!(those_blocked(|_| ()), [Advancement, Recipe, Tutorial]);
        assert_eq!(those_blocked(none), []);
        assert_eq!(those_blocked(|s| (none(s), s.system = true).1), [System]);
        assert_eq!(
            those_blocked(|s| (none(s), s.all_vanilla = true).1),
            ALL[..4]
        );
        assert_eq!(
            those_blocked(|s| (none(s), s.all_modded = true).1),
            [Modded]
        );
        assert_eq!(those_blocked(|s| s.all = true), ALL[..5]);
        assert_eq!(
            those_blocked(|s| (none(s), s.kinds = vec![System, Music]).1),
            [System]
        );
    }

    #[test]
    fn pop_ups_come_from_the_side_the_settings_say() {
        let at = |change: fn(&mut Settings), slot, order, portion| {
            place(
                &settings(change),
                427.0,
                [160.0, 32.0],
                slot,
                order,
                portion,
            )
        };
        assert_eq!(at(|_| (), 1, 0, 0.25), [387.0, 32.0]);
        assert_eq!(at(|s| s.start_left = true, 2, 0, 0.25), [-120.0, 64.0]);
        assert_eq!(at(|s| s.top_down = true, 2, 0, 0.25), [267.0, -24.0]);
        assert_eq!(
            at(|s| (s.top_down, s.start_left) = (true, true), 0, 2, 0.5),
            [0.0, 48.0]
        );
        assert_eq!(at(|s| s.no_slide = true, 0, 0, 0.0), [267.0, 0.0]);
        assert_eq!(at(|s| s.offset = [-7.0, 9.0], 0, 0, 1.0), [260.0, 9.0]);
        // A higher one counts rows of its own height, as the original does.
        assert_eq!(
            place(&settings(|_| ()), 427.0, [160.0, 44.0], 1, 0, 1.0),
            [267.0, 44.0]
        );
    }

    #[test]
    fn rows_are_given_to_whoever_fits_first() {
        let mut last = None;
        let ids: Vec<_> = (0..5).map(|_| moment(&mut last)).collect();
        assert!(ids.is_sorted_by(|a, b| a < b));
        let mut rows = Rows::default();
        assert_eq!(rows.admit(ids[0], 1, 3, 0), Some(0));
        assert_eq!(rows.admit(ids[1], 3, 3, 0), None);
        assert_eq!(rows.admit(ids[2], 2, 3, 0), Some(1));
        assert_eq!(rows.admit(ids[3], 1, 3, 0), None);
        assert_eq!(
            (rows.spot(ids[0]), rows.spot(ids[2])),
            (Some((0, 1)), Some((1, 0)))
        );
        rows.remove(ids[0]);
        assert_eq!(rows.admit(ids[3], 1, 3, 0), Some(0));
        assert_eq!(rows.admit(ids[4], 4, 3, 0), None);
        rows.keep(|id| id == ids[3]);
        assert_eq!(rows.ids(), [ids[3]]);
        assert!(!rows.has(ids[2]));
    }

    #[test]
    fn the_forced_time_counts_frames() {
        let id = moment(&mut None);
        let mut rows = Rows::default();
        rows.admit(id, 1, 3, 10);
        let forced = |time, now| rows.forced(id, &settings(|s| s.force_time = time), now);
        assert!(
            !forced(0, 11)
                && forced(1, 11)
                && !forced(1, 12)
                && forced(100, 110)
                && !forced(100, 111)
        );
    }

    #[test]
    fn sliding_in_again_is_no_change() {
        let id = moment(&mut None);
        let mut rows = Rows::default();
        rows.admit(id, 1, 3, 0);
        assert_eq!((rows.changed(id, Some(true)), rows.changed(id, None)), (Some(true), None));
        assert!(rows.again(id));
        // A new slide says it came, or nothing when it leaves at once.
        assert_eq!((rows.changed(id, Some(true)), rows.changed(id, None)), (None, None));
        rows.again(id);
        assert_eq!(rows.changed(id, None), Some(false));
        assert!(!rows.again(id));
        assert_eq!(rows.changed(id, Some(true)), Some(true));
    }

    #[test]
    fn asking_works_once() {
        assert_eq!(asked(), (false, false));
        ask_clear();
        assert_eq!((asked(), asked()), ((true, false), (false, false)));
        ask_anew();
        assert_eq!((asked(), asked()), ((true, true), (false, false)));
    }
}
