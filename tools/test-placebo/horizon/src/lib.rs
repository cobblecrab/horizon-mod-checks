//! Calls every part of Placebo that a server can show. The other half is ../neoforge/placebotest/PlaceboTest.java, and ../README.md has
//! what each does.
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicI32, Ordering},
    },
};

use mod_api::{
    Command, CommandArgumentValue, Flow, Hooks, Identifier, LegacyRandom, LivingRef, RegisterCommandsEvent, Registrar, RegistrationContext,
    RunModCommandEvent, ServerHost, ServerTickEvent, ServerTickPhase, Text,
    serde_json::{self, Value, json},
};
use placebo::{
    anvil,
    cached::Cached,
    cfg::{self, Config},
    effects::{ChancedEffect, RandomModifier},
    gear::{self, GEAR_SETS},
    net,
    registry::{self, Facts, Registry, Set, Trusted},
    step::StepFunction,
    subtyped::Kinds,
    tasks,
    weighted::{self, Dimensional, Lucky},
    xp,
};

enum Thing {
    Plain { weight: i32, quality: f32, dimensions: Vec<Identifier>, sets: Set },
    Numbered(i32),
}

fn whole(value: &Value, key: &str) -> Result<i32, String> {
    value.get(key).and_then(Value::as_f64).map(|number| number as i32).ok_or_else(|| format!("No number {key} in {value}"))
}

fn plain(value: &Value, _: &dyn Facts) -> Result<Thing, String> {
    let dimensions = value.get("dimensions").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(Thing::Plain {
        weight: whole(value, "weight")?,
        quality: value.get("quality").and_then(Value::as_f64).unwrap_or(0.0) as f32,
        dimensions: dimensions.iter().filter_map(|one| Identifier::parse(one.as_str()?).ok()).collect(),
        sets: value.get("sets").map_or(Ok(Set::Ids(Vec::new())), Set::read)?,
    })
}

fn numbered(value: &Value, _: &dyn Facts) -> Result<Thing, String> {
    whole(value, "number").map(Thing::Numbered)
}

const KINDS: Kinds<Thing> = Kinds { name: "Thing", kinds: &[("placebotest:plain", plain), ("placebotest:numbered", numbered)], usual: Some(numbered) };

static THINGS: Registry<Thing> = Registry::new("placebotest:things", |value, facts| KINDS.read(value, facts)).synced().checked(weighted::check);

impl Lucky for Thing {
    fn weight(&self) -> i32 {
        match self {
            Self::Plain { weight, .. } => *weight,
            Self::Numbered(number) => *number,
        }
    }

    fn quality(&self) -> f32 {
        if let Self::Plain { quality, .. } = self { *quality } else { 0.0 }
    }
}

impl Dimensional for Thing {
    fn dimensions(&self) -> &[Identifier] {
        if let Self::Plain { dimensions, .. } = self { dimensions } else { &[] }
    }
}

type Told = Arc<Mutex<Vec<i32>>>;

static CLICKED: Mutex<Option<HashMap<u128, Vec<i32>>>> = Mutex::new(None);
static TOLD: Mutex<Option<HashMap<String, Told>>> = Mutex::new(None);
static LANDED: Mutex<Option<HashMap<[i32; 3], Vec<String>>>> = Mutex::new(None);
static TICKS: AtomicI32 = AtomicI32::new(0);
static SETTINGS: OnceLock<String> = OnceLock::new();
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static NAMES: OnceLock<Cached<Option<String>, String>> = OnceLock::new();

fn with<K, V, R>(all: &Mutex<Option<HashMap<K, V>>>, look: impl FnOnce(&mut HashMap<K, V>) -> R) -> R {
    look(all.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default())
}

fn names(ids: &[Identifier]) -> String {
    ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

fn settings(folder: &std::path::Path) -> String {
    let mut file = Config::open(folder, "placebotest");
    file.title("Test Settings");
    file.comment("For the twin run.\nTwo lines.");
    file.category_comment("numbers", "All the numbers");
    let on = file.boolean("On", "general", true, "Yes or no");
    let number = file.int("Whole", "numbers", 5, -10, 10, "A whole number");
    let part = file.float("Part", "numbers", 0.5, 0.0, 2.0, "A part");
    let name = file.string("Name", "general.names", "one two", "A name");
    let all = file.strings("Names", "general.names", &["a", "b c"], "Some names");
    file.save_changes();
    format!("{on} {number} {part:?} {name} {}", all.join("|"))
}

fn picks(mut one: impl FnMut() -> String) -> String {
    (0..20).map(|_| one() + " ").collect()
}

/// The next number of the ones that are divided by spaces.
fn part<T: std::str::FromStr>(words: &[&str], place: usize) -> Option<T> {
    words.get(place)?.parse().ok()
}

fn file(path: &str) -> PathBuf {
    FOLDER.get().cloned().unwrap_or_default().join(path)
}

/// `None` for what Java refuses.
fn ask(what: &str, with_text: &str) -> Option<String> {
    let words: Vec<&str> = with_text.split(' ').collect();
    let sets = GEAR_SETS.now();
    let id = |text: &str| Identifier::parse(text).ok();
    Some(match what {
        "sets" => sets.iter().map(|(id, set)| format!("{id}={}/{:?}", set.weight, set.quality)).collect::<Vec<_>>().join(" "),
        "things" => {
            let told = |thing: &Thing| match thing {
                Thing::Plain { weight, sets: some, .. } => format!("plain {weight} of {}", names(some.ids(&sets))),
                Thing::Numbered(number) => format!("numbered {number}"),
            };
            THINGS.now().iter().map(|(id, thing)| format!("{id}={}", told(thing))).collect::<Vec<_>>().join("; ")
        }
        "tag" => sets.tag(&id(with_text)?).map_or("no such tag".into(), names),
        "holder" => GEAR_SETS.holder(id(with_text)?).get().is_some().to_string(),
        "pick" => {
            let mut random = LegacyRandom::new(part(&words, 0)?);
            let luck = part(&words, 1)?;
            let only = match words.get(2) {
                None => None,
                Some(tag) if tag.starts_with('#') => Some(Set::read(&json!(tag)).ok()?),
                Some(ids) => Some(Set::read(&json!(ids.split(',').collect::<Vec<_>>())).ok()?),
            };
            picks(|| {
                let one = gear::random_set(&mut random, luck, only.as_ref());
                one.and_then(|one| sets.iter().find(|(_, set)| Arc::ptr_eq(set, &one)).map(|(id, _)| id.to_string())).unwrap_or("-".into())
            })
        }
        "pick_things" => {
            let mut random = LegacyRandom::new(part(&words, 0)?);
            let (luck, dimension) = (part(&words, 1)?, id(words.get(2)?)?);
            let things = THINGS.now();
            picks(|| {
                let one = weighted::pick_from(&things, &mut random, luck, |_, thing| thing.is_for(&dimension));
                one.and_then(|one| things.iter().find(|(_, thing)| Arc::ptr_eq(thing, &one)).map(|(id, _)| id.to_string())).unwrap_or("-".into())
            })
        }
        "task" => {
            let (start, delay, times): (_, i32, usize) = (TICKS.load(Ordering::Relaxed), part(&words, 1)?, part(&words, 2)?);
            let told = Told::default();
            with(&TOLD, |all| all.insert(words[0].to_owned(), told.clone()));
            let task = move |_: &mut dyn ServerHost| {
                let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
                told.push(TICKS.load(Ordering::Relaxed) - start);
                Ok(if told.len() < times { tasks::Status::Running } else { tasks::Status::Completed })
            };
            let name = Identifier::from_parts("placebotest", words[0]).ok()?;
            if delay == 0 { tasks::submit(name, task) } else { tasks::submit_delayed(name, delay, task) }
            "handed in".into()
        }
        "broken" => {
            let told = Told::default();
            with(&TOLD, |all| all.insert(words[0].to_owned(), told.clone()));
            tasks::submit_delayed(Identifier::from_parts("placebotest", words[0]).ok()?, part(&words, 1)?, move |_| {
                told.lock().unwrap_or_else(PoisonError::into_inner).push(-1);
                Err("on purpose".into())
            });
            "handed in".into()
        }
        "told" => {
            let told = with(&TOLD, |all| all.get(with_text).cloned()).unwrap_or_default();
            let told = told.lock().unwrap_or_else(PoisonError::into_inner);
            format!("{with_text}: {told:?}")
        }
        "landed" => {
            let place = [part(&words, 0)?, part(&words, 1)?, part(&words, 2)?];
            format!("landed: [{}]", with(&LANDED, |all| all.get(&place).cloned()).unwrap_or_default().join(", "))
        }
        "step" => {
            let step = StepFunction::read(&serde_json::from_str(with_text).ok()?).ok()?;
            [0.0, 0.2, 0.5, 0.77, 1.0].map(|level: f32| format!("{}/{} ", step.get(level).to_bits() as i32, step.get_int(level))).concat()
        }
        "settings" => SETTINGS.get()?.clone(),
        "file" => fs::read_to_string(file(with_text)).map_or("no such file".into(), |text| text.replace('\r', "")),
        "files" => {
            let mut all: Vec<String> = fs::read_dir(file(with_text)).ok()?.flatten().map(|one| hidden(&one.file_name().to_string_lossy())).collect();
            all.retain(|name| name.starts_with("placebo"));
            all.sort();
            all.join(" ")
        }
        _ => "unknown".into(),
    })
}

/// N for each number.
fn hidden(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '0'..='9' if out.ends_with('N') => {}
            '0'..='9' => out.push('N'),
            _ => out.push(c),
        }
    }
    out
}

fn to(host: &mut dyn ServerHost, who: LivingRef, what: &str, with_text: &str) -> Option<String> {
    let id = |text: &str| Identifier::parse(text).ok();
    let read = |text: &str| serde_json::from_str::<Value>(text).ok();
    Some(match what {
        "gear" => {
            GEAR_SETS.now().get(&id(with_text)?)?.apply(host, who, &mut LegacyRandom::new(1));
            format!("wears {with_text}")
        }
        "gear_of" => {
            let (seed, tag) = with_text.split_once(' ')?;
            let sets = GEAR_SETS.now();
            let one = weighted::pick_from_set(&sets, &Set::Tag(id(tag)?), &mut LegacyRandom::new(seed.parse().ok()?), 0.0);
            let Some(one) = one else { return Some("wears -".into()) };
            one.apply(host, who, &mut LegacyRandom::new(1));
            format!("wears {}", sets.iter().find(|(_, set)| Arc::ptr_eq(set, &one))?.0)
        }
        "modify" => {
            RandomModifier::read(&read(with_text)?, &Trusted, None).ok()?.apply(host, who, &mut LegacyRandom::new(42));
            "changed".into()
        }
        "effect" => {
            let effect = ChancedEffect::read(&read(with_text)?, &Trusted).ok()?.create(host, &mut LegacyRandom::new(7), 1000)?;
            who.add_effect(host, &effect);
            "given".into()
        }
        "pay" => {
            let uuid = who.entity().uuid(host)?;
            let player = host.player(uuid)?;
            let had = xp::of(host, player);
            let paid = xp::charge(host, player, with_text.parse().ok()?);
            let left = xp::of(host, player);
            format!("{had} {paid} {left} is level {}", xp::level(left))
        }
        "held" => {
            let held = who.weapon_item(host).and_then(|stack| host.item_to_json(Some(&stack)).ok()).and_then(|json| read(&json));
            let name = held.and_then(|held| {
                let name = held.get("components")?.get("minecraft:custom_name")?;
                Some(name.as_str().map_or_else(|| name.to_string(), str::to_owned))
            });
            let cached = NAMES.get_or_init(|| Cached::new(100));
            let mut worked = 0;
            let mut told = String::new();
            for _ in 0..2 {
                told = cached.get(name.clone(), |name| { worked += 1; name.clone().unwrap_or("no name".into()) }).to_string();
            }
            format!("{told}, worked out {worked}")
        }
        // Any window will do: whose buttons they are is for the mod that has the window.
        "window" => {
            with(&CLICKED, |all| all.insert(who.entity().uuid(host)?, Vec::new()).map(|_| ()).or(Some(())))?;
            "open".into()
        }
        "clicked" => format!("clicked {:?}", with(&CLICKED, |all| who.entity().uuid(host).and_then(|who| all.get(&who).cloned())).unwrap_or_default()),
        _ => "unknown".into(),
    })
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, _: &mut dyn Registrar, context: &RegistrationContext) {
        if let Some(folder) = cfg::game_folder(context) {
            let _ = SETTINGS.set(settings(&folder));
            let _ = FOLDER.set(folder);
        }
        registry::register(&THINGS);
        anvil::on_land(|_, landed| with(&LANDED, |all| all.entry(landed.position).or_default().push(landed.block.clone())));
        net::on_button(|_, player, button| {
            with(&CLICKED, |all| all.get_mut(&player.uuid()).map(|clicked| clicked.push(button)));
        });
    }

    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.extend(["pt ask <what:word>", "pt ask <what:word> <with:text>", "pt to <who:entity> <what:word>", "pt to <who:entity> <what:word> <with:text>"].map(Command::new));
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        let command = event.command;
        if command.literals.first().map(String::as_str) != Some("pt") {
            return Flow::Continue;
        }
        let text = |name: &str| match command.argument(name) {
            Some(CommandArgumentValue::String(text)) => text.clone(),
            _ => String::new(),
        };
        let who = match command.argument("who") {
            Some(CommandArgumentValue::Entity(who)) => host.living(*who),
            Some(CommandArgumentValue::Entities(who)) => who.first().and_then(|who| host.living(*who)),
            _ => None,
        };
        let answer = match who {
            Some(who) => to(host, who, &text("what"), &text("with")),
            None => ask(&text("what"), &text("with")),
        };
        let _ = host.commands().feedback(Text::literal(format!("pt: {}", answer.unwrap_or("refused".into()))));
        Flow::Cancel
    }

    fn server_tick(&self, _: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            TICKS.fetch_add(1, Ordering::Relaxed);
        }
    }
}
