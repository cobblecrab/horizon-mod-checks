//! `/guideme placeallstructures`, `importstructure` and `exportstructure`: the buildings of guides, put in a world to change
//! them there. They only exist where the game of a player runs the world.
//!
//! The server hears the command. The player's own game then reads the guides or asks for a file, and the server does the rest
//! in its next step.
use crate::client::ui::Ui;
use crate::engine::{self, Asker, Place, Server};
use crate::{dialog, written};
use mod_api::{ClientHost, ItemStack, PackType, ServerHost, Text};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LockResult, Mutex, MutexGuard, PoisonError};

/// What is behind a lock, also when somebody fell over while they had it.
fn lock<T>(got: LockResult<MutexGuard<'_, T>>) -> MutexGuard<'_, T> {
    got.unwrap_or_else(PoisonError::into_inner)
}

pub enum Wish {
    /// The buildings of one guide, or of all.
    PlaceAll {
        at: Place,
        guide: Option<String>,
    },
    Import {
        at: Place,
    },
    Export {
        from: Place,
        size: Place,
    },
}

struct Order {
    wish: Wish,
    /// The dimension in which the player is whose game this is.
    level: String,
    asker: Asker,
}

/// The name of a building and its text. Without a text it couldn't be read, and still counts.
type Building = (String, Option<Vec<u8>>);

/// What the player's game found out, for the server.
enum Work {
    /// For each guide the names and texts of its buildings.
    PlaceAll {
        at: Place,
        guides: Vec<Vec<Building>>,
    },
    Import {
        at: Place,
        file: String,
    },
    Export {
        from: Place,
        size: Place,
        file: String,
    },
}

#[derive(Default)]
pub struct Structures {
    /// Whether a player's own game runs here, not only a server.
    here: AtomicBool,
    level: Mutex<String>,
    orders: Mutex<Vec<Order>>,
    work: Mutex<Vec<(Work, String, Asker)>>,
    /// Spares the server a look at `work` in every step.
    waiting: AtomicBool,
    /// The last file that was opened: the next box starts there.
    last: Mutex<String>,
    /// The game goes on by itself after a box, also when it went to its menu because of it.
    going_on: AtomicBool,
}

impl Structures {
    pub fn here(&self) -> bool {
        self.here.load(Ordering::Relaxed)
    }

    pub fn is_here(&self) {
        self.here.store(true, Ordering::Relaxed);
    }

    /// A command that was given.
    pub fn ask(&self, host: &mut dyn ServerHost, any: ItemStack, wish: Wish) {
        let Some(asker) = serve(host, any, |server| server.asker()) else {
            return;
        };
        let level = lock(self.level.lock()).clone();
        lock(self.orders.lock()).push(Order { wish, level, asker });
    }

    /// In each step of the player's game.
    pub fn tick(&self, host: &mut dyn ClientHost, ui: &Ui) {
        let level = host.dimension();
        let mut last_level = lock(self.level.lock());
        if *last_level != level {
            *last_level = level.to_owned();
        }
        drop(last_level);
        if self.going_on.load(Ordering::Relaxed) {
            // The server stands still while the menu is open, so this goes on until it's done.
            self.going_on
                .store(self.waiting.load(Ordering::Acquire), Ordering::Relaxed);
            if host
                .current_screen()
                .is_some_and(|open| open.id == "paused")
            {
                host.close_screen();
            }
        }
        let orders = std::mem::take(&mut *lock(self.orders.lock()));
        if !orders.is_empty() {
            // `setDefaultFolder`: the box starts in the folder of somebody who writes a guide.
            let mut last = lock(self.last.lock());
            if let (true, Some(live)) = (last.is_empty(), ui.guides().live.values().next()) {
                *last = live.sources.folder.to_string_lossy().into_owned();
                if !last.ends_with(['/', '\\']) {
                    last.push(std::path::MAIN_SEPARATOR);
                }
            }
        }
        for Order { wish, level, asker } in orders {
            let work = match wish {
                Wish::PlaceAll { at, guide } => {
                    let all = ui.guides();
                    let wanted = all.all.values();
                    let wanted =
                        wanted.filter(|one| guide.as_ref().is_none_or(|id| *id == *one.id));
                    let guides = wanted.map(|guide| match all.live.get(&guide.id) {
                        Some(live) => in_folder(&live.sources.folder),
                        None => buildings(host, &guide.folder),
                    });
                    let guides = guides.collect();
                    Some(Work::PlaceAll { at, guides })
                }
                Wish::Import { at } => {
                    let mut last = lock(self.last.lock());
                    self.going_on.store(true, Ordering::Relaxed);
                    dialog::open(&last).map(|file| {
                        last.clone_from(&file);
                        Work::Import { at, file }
                    })
                }
                Wish::Export { from, size } => {
                    self.going_on.store(true, Ordering::Relaxed);
                    let file = dialog::save(&lock(self.last.lock()));
                    file.map(|file| Work::Export { from, size, file })
                }
            };
            if let Some(work) = work {
                let mut all = lock(self.work.lock());
                all.push((work, level, asker));
                self.waiting.store(true, Ordering::Release);
            }
        }
    }

    /// In each step of the server.
    pub fn serve(&self, host: &mut dyn ServerHost, any: impl Fn() -> Option<ItemStack>) {
        if !self.waiting.load(Ordering::Acquire) {
            return;
        }
        let work = std::mem::take(&mut *lock(self.work.lock()));
        for (work, level, asker) in work {
            if let Some(any) = any() {
                serve(host, any, move |server| work.run(server, &level, &asker));
            }
        }
        let more = lock(self.work.lock());
        self.waiting.store(!more.is_empty(), Ordering::Release);
    }
}

fn serve<T: 'static>(
    host: &mut dyn ServerHost,
    any: ItemStack,
    order: impl FnOnce(&mut dyn Server) -> T + 'static,
) -> Option<T> {
    // The way into the game goes past a player. It doesn't matter which one.
    let player = *host.players().server_players().first()?;
    engine::serve(host, player, any, order)
}

/// Every building beside the pages, of all packs and mods.
fn buildings(host: &dyn ClientHost, folder: &str) -> Vec<Building> {
    host.list_resources(PackType::ClientResources, folder, ".snbt")
        .into_iter()
        .map(|id| {
            let text = host.resource(PackType::ClientResources, &id);
            if text.is_none() {
                say!("[guideme] Failed to read structure {id}");
            }
            (id.to_string(), text)
        })
        .collect()
}

/// The same in the folder of somebody who writes the guide.
fn in_folder(folder: &std::path::Path) -> Vec<Building> {
    crate::writers::walk(folder)
        .into_iter()
        .filter(|file| file.to_string_lossy().ends_with(".snbt") && file.is_file())
        .map(|file| {
            // `Files.readString` wants proper UTF-8.
            let text = std::fs::read_to_string(&file)
                .map(String::into_bytes)
                .map_err(|error| {
                    say!(
                        "[guideme] Failed to read structure {}: {error}",
                        file.display()
                    );
                });
            (file.to_string_lossy().into_owned(), text.ok())
        })
        .collect()
}

impl Work {
    fn run(self, server: &mut dyn Server, level: &str, asker: &Asker) {
        let say = |server: &mut dyn Server, line: String, failed: bool| {
            if failed {
                say!("[guideme] {line}");
            }
            server.answer(asker, Text::literal(line), failed);
        };
        match self {
            Work::PlaceAll { mut at, guides } => {
                for buildings in guides {
                    let count = buildings.len();
                    for (name, text) in buildings {
                        say!("[guideme] Placing {name}");
                        let Some(text) = text else { continue };
                        match server.place(level, at, &text, true) {
                            Ok((size, placed)) => {
                                if !placed {
                                    say(server, format!("Failed to place {name}"), true);
                                }
                                at[0] = at[0].wrapping_add(size[0]).wrapping_add(2);
                            }
                            Err(error) => {
                                say(server, format!("Failed to place {name}: {error}"), true)
                            }
                        }
                    }
                    say(server, format!("Placed {count} structures"), false);
                }
            }
            Work::Import { at, file } => {
                let text = is_text(&file);
                let placed = std::fs::read(&file)
                    .map_err(|error| wrong(&file, &error))
                    .and_then(|read| match std::str::from_utf8(&read) {
                        Err(error) if text => Err(format!(
                            "java.nio.charset.MalformedInputException: Input length = {}",
                            error.error_len().unwrap_or(1)
                        )),
                        _ => server.place(level, at, &read, text),
                    });
                match placed {
                    Ok((_, true)) => say(server, "Placed structure".into(), false),
                    Ok((_, false)) => say(server, "Failed to place structure".into(), true),
                    Err(error) => say(server, error, true),
                }
            }
            Work::Export { from, size, file } => {
                let saved = server
                    .save(level, from, size)
                    .ok_or_else(|| "The structure is too large".to_owned())
                    .and_then(|saved| match is_text(&file) {
                        true => Ok(
                            written::structure(saved, &|value| server.plain(value)).into_bytes()
                        ),
                        false => server
                            .zip(saved)
                            .map_err(|error| format!("java.io.IOException: {error}")),
                    })
                    .and_then(|saved| {
                        std::fs::write(&file, saved).map_err(|error| wrong(&file, &error))
                    });
                match saved {
                    Ok(()) => say(server, "Saved structure".into(), false),
                    Err(error) => say(server, error, true),
                }
            }
        }
    }
}

fn is_text(file: &str) -> bool {
    file.to_lowercase().ends_with(".snbt")
}

/// What Java calls it when a file can't be used.
fn wrong(file: &str, error: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::PermissionDenied => format!("java.nio.file.AccessDeniedException: {file}"),
        ErrorKind::NotFound => format!("java.nio.file.NoSuchFileException: {file}"),
        ErrorKind::IsADirectory => {
            format!("java.nio.file.FileSystemException: {file}: Is a directory")
        }
        _ => format!("java.io.IOException: {error}"),
    }
}
