//! The settings file, `config/toastcontrol-client.toml`, the original's.
use std::sync::{Arc, LazyLock, RwLock};

use crate::java_config::{self, Checked, Value, Verdict};
use crate::rules::Kind;

/// The file as the original writes it the first time.
pub const DEFAULT_TEXT: &str = include_str!("client.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub advancements: bool,
    pub recipes: bool,
    pub system: bool,
    pub tutorial: bool,
    pub all_vanilla: bool,
    pub all_modded: bool,
    pub all: bool,
    pub kinds: Vec<Kind>,
    pub force_time: u64,
    pub look: Look,
    pub count: usize,
    pub offset: [f32; 2],
    pub no_slide: bool,
    pub start_left: bool,
    pub top_down: bool,
    pub print: bool,
}

/// What is behind a pop-up's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Vanilla,
    Translucent,
    Transparent,
}

/// The whole numbers, and what each lies between.
const RANGES: [(&str, i32, i32); 4] = [
    ("client.visual_options.force_time", 0, 4000),
    ("client.visual_options.toast_count", 1, 7),
    ("client.visual_options.x_offset", -8192, 8192),
    ("client.visual_options.y_offset", -8192, 8192),
];

static CURRENT: LazyLock<RwLock<Arc<Settings>>> =
    LazyLock::new(|| RwLock::new(Arc::new(parse(DEFAULT_TEXT).0)));

pub fn get() -> Arc<Settings> {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn set(settings: Settings) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(settings);
}

/// A switch, also one in quotes. NeoForge takes that for right too and leaves the file as it is, but the original then fails (map, D107:
/// ours reads it).
fn switch(value: &Value) -> Option<bool> {
    value
        .as_bool()
        .or_else(|| value.as_str()?.to_ascii_lowercase().parse().ok())
}

fn judge(path: &str, value: &Value) -> Verdict {
    if let Some(&(_, min, max)) = RANGES.iter().find(|(name, ..)| *name == path) {
        return match value.as_number() {
            None => Verdict::Useless,
            // Any number between the two is right, also 2.7. What isn't a number at all stays, and is wrong each time.
            Some(number) if (f64::from(min)..=f64::from(max)).contains(&number) => Verdict::Right,
            Some(number) if number.is_nan() => Verdict::Instead(value.clone()),
            Some(number) => {
                Verdict::Instead(Value::Whole(i64::from(if number < f64::from(min) { min } else { max })))
            }
        };
    }
    let right = if path == "client.blocked_toasts.blocked_classes" {
        value.as_list().is_some()
    } else {
        switch(value).is_some()
    };
    if right {
        Verdict::Right
    } else {
        Verdict::Useless
    }
}

/// Reads the file as the original does, and gives it back as it should be. The last part is what to tell in the log.
pub fn parse(text: &str) -> (Settings, Checked, Vec<String>) {
    let checked = java_config::check(DEFAULT_TEXT, text, judge);
    let blocked = |name: &str| checked.get(&format!("client.blocked_toasts.{name}"));
    let visual = |name: &str| checked.get(&format!("client.visual_options.{name}"));
    // Everything was put right before, so there always is a value. Java cuts off what is behind the point.
    let on = |value: Option<&Value>| value.and_then(switch).unwrap_or(false);
    let whole = |name: &str| visual(name).and_then(Value::as_number).unwrap_or_default() as i32;
    let mut wrong = Vec::new();
    let mut kinds = Vec::new();
    for class in blocked("blocked_classes")
        .and_then(Value::as_list)
        .into_iter()
        .flatten()
    {
        match class.as_str() {
            Some(name) => match Kind::of_class(name) {
                Some(kind) => kinds.push(kind),
                None => wrong.push(format!(
                    "Invalid class string provided to toast control: {name}"
                )),
            },
            // The original's game doesn't start with this (B24).
            None => wrong.push(format!(
                "blocked_classes only takes names in quotes, so this one is skipped: {class}"
            )),
        }
    }
    let settings = Settings {
        advancements: on(blocked("advancements")),
        recipes: on(blocked("recipes")),
        system: on(blocked("system")),
        tutorial: on(blocked("tutorial")),
        all_vanilla: on(blocked("global_vanilla")),
        all_modded: on(blocked("global_modded")),
        all: on(blocked("global")),
        kinds,
        force_time: whole("force_time").max(0) as u64,
        look: match (on(visual("transparent")), on(visual("translucent"))) {
            (true, _) => Look::Transparent,
            (_, true) => Look::Translucent,
            _ => Look::Vanilla,
        },
        count: whole("toast_count").max(0) as usize,
        offset: [whole("x_offset") as f32, whole("y_offset") as f32],
        no_slide: on(visual("no_slide")),
        start_left: on(visual("start_left")),
        top_down: on(visual("top_down")),
        print: on(checked.get("client.debug.print_classes")),
    };
    (settings, checked, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_originals() {
        let (s, checked, wrong) = parse(DEFAULT_TEXT);
        assert!(checked.right && wrong.is_empty());
        assert_eq!(
            (s.advancements, s.recipes, s.system, s.tutorial),
            (true, true, false, true)
        );
        assert_eq!(
            (s.all_vanilla, s.all_modded, s.all, s.print),
            (false, false, false, false)
        );
        assert_eq!(
            (s.force_time, s.look, s.count, s.offset),
            (0, Look::Translucent, 3, [0.0, 0.0])
        );
        assert_eq!(
            (s.no_slide, s.start_left, s.top_down),
            (false, false, false)
        );
        assert_eq!(parse("").1.text, DEFAULT_TEXT);
    }

    fn with(from: &str, to: &str) -> (Settings, Checked, Vec<String>) {
        assert!(DEFAULT_TEXT.contains(from), "{from}");
        parse(&DEFAULT_TEXT.replace(from, to))
    }

    #[test]
    fn numbers_stay_in_their_range() {
        assert_eq!(with("toast_count = 3", "toast_count = 9").0.count, 7);
        assert_eq!(with("toast_count = 3", "toast_count = 0").0.count, 1);
        let (s, checked, _) = with("toast_count = 3", "toast_count = 2.7");
        assert_eq!((s.count, checked.right), (2, true));
        assert_eq!(
            with("x_offset = 0", "x_offset = -9000").0.offset,
            [-8192.0, 0.0]
        );
        assert_eq!(
            with("force_time = 0", "force_time = 5000").0.force_time,
            4000
        );
        assert_eq!(with("force_time = 0", "force_time = \"x\"").0.force_time, 0);
    }

    #[test]
    fn transparent_wins_over_translucent() {
        assert_eq!(
            with("transparent = false", "transparent = true").0.look,
            Look::Transparent
        );
        assert_eq!(
            with("translucent = true", "translucent = false").0.look,
            Look::Vanilla
        );
    }

    #[test]
    fn a_switch_in_quotes_counts() {
        let (s, checked, _) = with("no_slide = false", "no_slide = \"TRUE\"");
        assert_eq!((s.no_slide, checked.right), (true, true));
        assert!(!with("no_slide = false", "no_slide = 1").1.right);
    }

    #[test]
    fn classes_are_read_and_wrong_ones_told() {
        let list = r#"blocked_classes = ["net.minecraft.client.gui.components.toasts.SystemToast", "no.Such", 3]"#;
        let (s, checked, wrong) = with("blocked_classes = []", list);
        assert_eq!((s.kinds, checked.right), (vec![Kind::System], true));
        assert_eq!(
            wrong[0],
            "Invalid class string provided to toast control: no.Such"
        );
        assert_eq!(wrong.len(), 2);
    }
}
