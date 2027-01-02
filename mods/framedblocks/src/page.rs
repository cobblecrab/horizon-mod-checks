//! The settings files, and the mod's page in Options > Mods in place of NeoForge's `ConfigurationScreen`. What a player picks there
//! goes to the file.
use crate::ID;
use crate::config_file::{self, Folder, Shared};
use crate::settings::{self, Kind, ROWS, Row};

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use mod_api::{ClientHost, ConfigFile, ConfigFiles, ConfigKind, HostSide, PayloadCodec, PayloadId, Registrar, ServerHost, SettingSpec, ToClient};

fn name(file: ConfigKind) -> &'static str {
    if file == ConfigKind::Client { "framedblocks-client.toml" } else { "framedblocks-server.toml" }
}

/// The folder of the world being played, told by the mixin `which_world` when its settings load.
static WORLD: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn world_opens(folder: &Path) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(folder.to_owned());
}

pub fn world_closes() {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    settings_read();
}

/// The folder of a world's own copies.
struct OwnFolder(PathBuf);

impl Folder for OwnFolder {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(name)).ok()
    }
    /// The file is written whole or not at all.
    fn write(&self, name: &str, bytes: &[u8]) {
        let (file, part) = (self.0.join(name), self.0.join(format!("{name}.part")));
        if let Err(error) = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, &file)) {
            say!("[{ID}] couldn't save {}: {error}", file.display());
        }
    }
    fn delete(&self, name: &str) {
        if let Err(error) = std::fs::remove_file(self.0.join(name)) {
            say!("[{ID}] couldn't delete {name}: {error}");
        }
    }
}

/// Does `work` with the folder of the file in use: a world's own copy of the server's settings, or the one all worlds share. Horizon
/// reads a world's own copy for a mod, but has no way to write it.
fn with_folder<T>(file: ConfigKind, files: &dyn ConfigFiles, work: impl FnOnce(&dyn Folder) -> T) -> T {
    let world = WORLD.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let own = world.map(|world| world.join("serverconfig")).filter(|folder| file == ConfigKind::Server && folder.join(name(file)).is_file());
    match own {
        Some(folder) => work(&OwnFolder(folder)),
        None => work(&Shared { mod_id: ID, files }),
    }
}

/// A file was read or read again. Every mod hears of every mod's, so this looks whose it is.
pub fn loaded(host: HostSide<'_>, config: &ConfigFile, first: bool) {
    if config.mod_id != ID {
        return;
    }
    let files = match &host {
        HostSide::Server(host) => host.config_files(),
        HostSide::Client(host) => host.config_files(),
    };
    let checked = settings::load(config.kind, &config.text, first);
    with_folder(config.kind, files, |folder| config_file::put_right(folder, ID, name(config.kind), &config.text, &checked));
    settings_read();
}

/// Whether a file was read since the page last showed what is in it.
static READ: AtomicBool = AtomicBool::new(false);

fn settings_read() {
    READ.store(true, Ordering::Relaxed);
}

/// The server's settings, for a player's own game.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Told {
    values: Vec<i32>,
}

static TELL: OnceLock<ToClient<Told>> = OnceLock::new();

/// The name the game keeps it under.
fn key(row: &Row) -> String {
    let file = if row.file == ConfigKind::Client { "client" } else { "server" };
    format!("{file}.{}", row.name().to_ascii_lowercase())
}

/// The heading it is under.
fn heading(row: &Row) -> String {
    match (row.file, row.path.split('.').next()) {
        (ConfigKind::Client, Some("general")) => "framedblocks.configuration.section.framedblocks.client.toml".into(),
        (_, Some("general")) => "framedblocks.configuration.section.framedblocks.server.toml".into(),
        (ConfigKind::Client, table) => format!("config.framedblocks.client.category.{}.button", table.unwrap_or_default()),
        (_, table) => format!("config.framedblocks.server.category.{}.button", table.unwrap_or_default()),
    }
}

fn first(file: ConfigKind) -> impl Iterator<Item = (&'static Row, i32)> {
    let values = settings::parse(file, settings::text(file)).0;
    values.into_iter().map(|(set, value)| (&ROWS[set as usize], value))
}

pub fn register(registrar: &mut dyn Registrar) {
    for (row, start) in first(ConfigKind::Client).chain(first(ConfigKind::Server)) {
        let label = row.label();
        let spec = match row.kind {
            Kind::Switch => SettingSpec::toggle(key(row), &label, start != 0),
            Kind::Number(least, most) => SettingSpec::range(key(row), &label, least.into(), most.into(), 1.0, start.into()),
            Kind::Word(words) => SettingSpec::choice(key(row), &label, words.iter().copied(), start as usize),
        };
        if let Err(error) = registrar.register_setting(spec.tooltip(format!("{label}.tooltip"))) {
            say!("[{ID}] {error}");
        } else if let Err(error) = registrar.categorize_setting(&key(row), &heading(row)) {
            say!("[{ID}] {error}");
        }
    }
    let mut payloads = registrar.payload_handlers();
    let tell = payloads.registrar("1").play_to_client_typed::<Told>(PayloadId(format!("{ID}:settings")), |told, _| {
        settings::told(&told.values);
        Ok(())
    });
    let _ = TELL.set(tell);
}

pub fn joined(host: &mut dyn ServerHost, player: u128) {
    if let (Some(tell), Some(player)) = (TELL.get(), host.player(player))
        && let Err(error) = tell.send(host, player, &Told { values: settings::to_tell() })
    {
        say!("[{ID}] couldn't tell a player the settings: {error:?}");
    }
}

pub fn on_server(host: &mut dyn ServerHost) {
    if !settings::untold() {
        return;
    }
    crate::entity::settings_changed();
    if let Some(tell) = TELL.get()
        && let Err(error) = tell.send_to_all(host, &Told { values: settings::to_tell() })
    {
        say!("[{ID}] couldn't tell the players the settings: {error:?}");
    }
}

fn text_of(folder: &dyn Folder, file: ConfigKind) -> String {
    folder.read(name(file)).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_else(|| settings::text(file).to_owned())
}

/// As the game keeps a value for the page.
fn for_page(row: &Row, value: i32) -> String {
    match row.kind {
        Kind::Switch => (value != 0).to_string(),
        Kind::Number(..) => format!("{:?}", f64::from(value)),
        Kind::Word(_) => value.to_string(),
    }
}

fn from_page(row: &Row, text: &str) -> Option<i32> {
    match row.kind {
        Kind::Switch => text.trim().parse::<bool>().ok().map(i32::from),
        Kind::Number(least, most) => text.trim().parse::<f64>().ok().map(|number| (number.round() as i32).clamp(least, most)),
        Kind::Word(words) => text.trim().parse::<i32>().ok().filter(|at| usize::try_from(*at).is_ok_and(|at| at < words.len())),
    }
}

/// The page shows what the files say. Looked at each tick, done only after a file was read.
pub fn show(host: &mut dyn ClientHost) {
    if !READ.load(Ordering::Relaxed) || !READ.swap(false, Ordering::Relaxed) {
        return;
    }
    for file in [ConfigKind::Client, ConfigKind::Server] {
        let text = with_folder(file, host.config_files(), |folder| text_of(folder, file));
        for (set, value) in settings::parse(file, &text).0 {
            let row = &ROWS[set as usize];
            let value = for_page(row, value);
            if host.setting(ID, &key(row)).as_deref() != Some(&*value) {
                host.set_setting(ID, &key(row), &value);
            }
        }
    }
}

/// A player changed something on the page. It goes in the file in use, and the rest of the file stays as it is.
pub fn changed(host: &mut dyn ClientHost, picked: &str) {
    let Some(row) = ROWS.iter().find(|row| key(row) == picked) else { return };
    let Some(value) = host.setting(ID, picked).and_then(|value| from_page(row, &value)) else { return };
    let text = with_folder(row.file, host.config_files(), |folder| write(folder, row, value));
    // The game reads the server's file again by itself, when a world is open.
    if row.file == ConfigKind::Client {
        settings::load(row.file, &text, false);
    }
}

fn write(folder: &dyn Folder, row: &Row, value: i32) -> String {
    let mut checked = settings::parse(row.file, &text_of(folder, row.file)).1;
    checked.set(row.path, row.value(value));
    folder.write(name(row.file), checked.text.as_bytes());
    checked.text
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
