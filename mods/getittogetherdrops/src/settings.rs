//! The config file, `config/getittogetherdrops-server.toml`. A world's own copy in its
//! `serverconfig/` folder wins over it.
use std::sync::RwLock;

pub const MIN_RADIUS: f64 = 0.5;
pub const MAX_RADIUS: f64 = 500.0;

pub const DEFAULT_TEXT: &str = "\
# The radius (in blocks) that dropped items should check around them for other dropped items to
# combine with (\"0.5\" is vanilla behavior).
# Default: 2.0
# Range: 0.5 ~ 500.0
radius = 2.0
# Set to true if you want dropped items to also check above and below them, set to false if not
# (\"false\" is vanilla behavior).
# Default: true
checkY = true
";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub radius: f64,
    pub check_y: bool,
}

impl Settings {
    pub const DEFAULT: Self = Self {
        radius: 2.0,
        check_y: true,
    };
    pub const VANILLA: Self = Self {
        radius: MIN_RADIUS,
        check_y: false,
    };

    /// Nothing for the mod to do: the game already merges like this.
    pub fn is_vanilla(self) -> bool {
        self == Self::VANILLA
    }
}

/// Region threads read this while the config loader may be writing it.
static CURRENT: RwLock<Settings> = RwLock::new(Settings::DEFAULT);

pub fn get() -> Settings {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

pub fn set(settings: Settings) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = settings;
}

/// Reads the two settings. A missing or unusable one keeps its default, and a radius outside
/// the range moves to the nearest end; each unusable or moved one is described in the list.
pub fn parse(text: &str) -> (Settings, Vec<String>) {
    let mut settings = Settings::DEFAULT;
    let mut problems = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim().trim_matches('"') {
            "radius" => match value.replace('_', "").parse::<f64>() {
                Ok(radius) if !radius.is_nan() => {
                    settings.radius = radius.clamp(MIN_RADIUS, MAX_RADIUS);
                    if settings.radius != radius {
                        problems.push(format!(
                            "radius {value} is outside {MIN_RADIUS} to {MAX_RADIUS}, using {}",
                            settings.radius
                        ));
                    }
                }
                _ => problems.push(format!(
                    "radius {value} is not a number, using {}",
                    settings.radius
                )),
            },
            // The original takes a quoted word too.
            "checkY" => match value.trim_matches('"').to_ascii_lowercase().parse() {
                Ok(check_y) => settings.check_y = check_y,
                Err(_) => problems.push(format!("checkY {value} is not true or false, using true")),
            },
            _ => {}
        }
    }
    (settings, problems)
}

/// `text` with its values set to `settings`, or the default text with them when `text` lacks one.
pub fn write(text: &str, settings: Settings) -> String {
    let values = [
        ("radius", format!("{:?}", settings.radius)),
        ("checkY", settings.check_y.to_string()),
    ];
    let mut found = [false; 2];
    let mut lines = String::with_capacity(text.len());
    for line in text.lines() {
        let key = line
            .split_once('=')
            .map(|(key, _)| key.trim().trim_matches('"'));
        match values.iter().position(|(name, _)| key == Some(name)) {
            Some(i) => {
                found[i] = true;
                lines += &format!("{} = {}", values[i].0, values[i].1);
            }
            None => lines += line,
        }
        lines.push('\n');
    }
    if found == [true; 2] {
        lines
    } else {
        write(DEFAULT_TEXT, settings)
    }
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
    fn the_defaults_are_two_blocks_in_every_direction() {
        assert_eq!(parse(DEFAULT_TEXT), (Settings::DEFAULT, vec![]));
        assert_eq!(
            (Settings::DEFAULT.radius, Settings::DEFAULT.check_y),
            (2.0, true)
        );
        assert_eq!(parse(""), (Settings::DEFAULT, vec![]));
    }

    #[test]
    fn writing_changes_the_values_and_keeps_the_rest() {
        let settings = Settings {
            radius: 7.5,
            check_y: false,
        };
        let text = "# mine\nradius = 3\nother = 1\ncheckY = true\n";
        assert_eq!(
            write(text, settings),
            "# mine\nradius = 7.5\nother = 1\ncheckY = false\n"
        );
        assert_eq!(parse(&write("", settings)), (settings, vec![]));
        assert_eq!(write(DEFAULT_TEXT, Settings::DEFAULT), DEFAULT_TEXT);
    }

    #[test]
    fn values_are_read_beside_comments() {
        let (settings, problems) = parse("radius=5 # wide\r\n checkY = false\r\nother = 1");
        assert_eq!((settings.radius, settings.check_y), (5.0, false));
        assert!(problems.is_empty());
    }

    #[test]
    fn a_radius_outside_the_range_moves_to_its_end() {
        for (text, radius) in [
            ("radius = 0", 0.5),
            ("radius = 9999", 500.0),
            ("radius = inf", 500.0),
        ] {
            let (settings, problems) = parse(text);
            assert_eq!((settings.radius, problems.len()), (radius, 1), "{text}");
        }
    }

    #[test]
    fn unusable_values_keep_the_defaults() {
        assert!(!parse("checkY = \"False\"").0.check_y);
        let (settings, problems) = parse("radius = far\ncheckY = 1");
        assert_eq!((settings, problems.len()), (Settings::DEFAULT, 2));
        assert_eq!(parse("radius = nan").0, Settings::DEFAULT);
    }
}
