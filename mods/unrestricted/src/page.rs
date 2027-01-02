//! The mod's page in Options > Mods, and the files behind it.
use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{ClientHost, Registrar, SettingSpec};

use crate::config_file::{Folder, Shared};
use crate::settings::{self, CLIENT_FILE, CLIENT_TEXT, CONVERT, INSECURE, REQUIRE, SERVER_FILE, SERVER_TEXT, SYSTEM, TOAST, WARN};
use crate::{MOD_ID, with_server_folder};

/// Every switch of the mod: its name on the page and in the file, and whether it's one of the server's.
const SWITCHES: [(&str, &str, bool); 6] = [
    ("convert_to_game_message", CONVERT, true),
    ("require_unrestricted_client", REQUIRE, true),
    ("warn_on_reportable_server", WARN, false),
    ("hide_warning_toast", TOAST, false),
    ("hide_system_message_indicators", SYSTEM, false),
    ("hide_insecure_message_indicators", INSECURE, false),
];

/// Whether a file was read since the page last showed what is in it.
static READ: AtomicBool = AtomicBool::new(false);

pub fn settings_read() {
    READ.store(true, Ordering::Relaxed);
}

/// What the file says about a setting, which Java's page shows too when you point at it.
fn note(text: &str, setting: &str) -> String {
    let above = text.split(&format!("\n{setting} = ")).next().unwrap_or_default();
    let above = above.strip_suffix('\n').unwrap_or(above);
    let lines: Vec<_> = above.lines().rev().map_while(|line| line.strip_prefix('#')).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

pub fn register(registrar: &mut dyn Registrar) {
    for (key, setting, server) in SWITCHES {
        let text = if server { SERVER_TEXT } else { CLIENT_TEXT };
        let spec = SettingSpec::toggle(key, format!("{MOD_ID}.configuration.{setting}"), !server);
        if let Err(error) = registrar.register_setting(spec.tooltip(note(text, setting))) {
            say!("[{MOD_ID}] {error}");
        }
    }
}

fn text_of(folder: &dyn Folder, server: bool) -> String {
    let (name, first) = if server { (SERVER_FILE, SERVER_TEXT) } else { (CLIENT_FILE, CLIENT_TEXT) };
    folder.read(name).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_else(|| first.to_owned())
}

/// What each switch is in the files in use.
fn values(server: &str, client: &str) -> [bool; 6] {
    let (server, client) = (settings::parse_server(server).0, settings::parse_client(client).0);
    [server.convert, server.require, client.warn, client.hide_toast, client.hide_system, client.hide_insecure]
}

/// The page shows what the files say. Looked at each tick, done only after a file was read.
pub fn show(host: &mut dyn ClientHost) {
    if !READ.load(Ordering::Relaxed) || !READ.swap(false, Ordering::Relaxed) {
        return;
    }
    let files = host.config_files();
    let server = with_server_folder(files, |folder| text_of(folder, true));
    let client = text_of(&Shared { mod_id: MOD_ID, files }, false);
    for ((key, _, _), on) in SWITCHES.into_iter().zip(values(&server, &client)) {
        let value = on.to_string();
        if host.setting(MOD_ID, key).as_deref() != Some(&*value) {
            host.set_setting(MOD_ID, key, &value);
        }
    }
}

/// A player changed a switch on the page. It goes in the file in use, and the rest of the file stays as it is.
pub fn changed(host: &mut dyn ClientHost, key: &str) {
    let on = host.setting(MOD_ID, key).and_then(|value| value.trim().parse::<bool>().ok());
    let known = SWITCHES.into_iter().find(|(name, _, _)| *name == key);
    let (Some(on), Some((_, setting, server))) = (on, known) else {
        return;
    };
    let files = host.config_files();
    if server {
        // The game reads the file again by itself, when a world is open.
        with_server_folder(files, |folder| write(folder, setting, server, on));
    } else {
        let text = write(&Shared { mod_id: MOD_ID, files }, setting, server, on);
        settings::set_client(settings::parse_client(&text).0);
    }
}

fn write(folder: &dyn Folder, setting: &str, server: bool, on: bool) -> String {
    let text = text_of(folder, server);
    let mut checked = if server { settings::parse_server(&text).1 } else { settings::parse_client(&text).1 };
    checked.set(setting, on);
    folder.write(if server { SERVER_FILE } else { CLIENT_FILE }, checked.text.as_bytes());
    checked.text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct One(RefCell<Option<String>>);

    impl Folder for One {
        fn read(&self, _: &str) -> Option<Vec<u8>> {
            self.0.borrow().clone().map(String::into_bytes)
        }
        fn write(&self, _: &str, bytes: &[u8]) {
            *self.0.borrow_mut() = Some(String::from_utf8(bytes.to_vec()).unwrap());
        }
        fn delete(&self, _: &str) {}
    }

    #[test]
    fn a_click_changes_that_switch_and_nothing_else() {
        for (at, (_, setting, server)) in SWITCHES.into_iter().enumerate() {
            let own = "requireUnrestrictedClientMessage = \"Mine\"";
            let first = if server { SERVER_TEXT } else { CLIENT_TEXT };
            let first = first.replace("requireUnrestrictedClientMessage = \"This server requires the Unrestricted mod on your client.\"", own);
            let folder = One(RefCell::new(Some(first.clone())));
            write(&folder, setting, server, server);
            let now = folder.0.borrow().clone().unwrap();
            let old = |on: bool| format!("\n{setting} = {on}\n");
            assert_eq!(now, first.replace(&old(!server), &old(server)));
            assert_ne!(now, first);
            let shown = if server { values(&now, "") } else { values("", &now) };
            let mut expected = values("", "");
            expected[at] = server;
            assert_eq!(shown, expected);
        }
    }

    #[test]
    fn a_click_without_a_file_makes_one() {
        let folder = One(RefCell::new(None));
        write(&folder, REQUIRE, true, true);
        let text = folder.0.borrow().clone().unwrap();
        assert_eq!(text, SERVER_TEXT.replace("Client = false", "Client = true"));
    }

    #[test]
    fn every_switch_has_a_name_and_the_note_from_the_file() {
        let names = include_str!("../assets/unrestricted/lang/en_us.json");
        for (_, setting, server) in SWITCHES {
            assert!(names.contains(&format!("\"unrestricted.configuration.{setting}\"")));
            let note = note(if server { SERVER_TEXT } else { CLIENT_TEXT }, setting);
            assert!(note.len() > 40 && !note.contains(" = "), "{note}");
        }
        assert_eq!(note(SERVER_TEXT, CONVERT).lines().count(), 3);
        assert_eq!(note(SERVER_TEXT, REQUIRE), "Disconnect players whose client doesn't have Unrestricted.");
    }
}
