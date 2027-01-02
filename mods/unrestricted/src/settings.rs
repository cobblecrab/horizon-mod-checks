//! The two settings files. `config/unrestricted-server.toml` is the server's, and a world's own copy in its
//! `serverconfig/` folder wins over it. `config/unrestricted-client.toml` is the player's.
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use toml_edit::Value;

use crate::config_file::{self, Checked, Verdict};

pub const SERVER_FILE: &str = "unrestricted-server.toml";
pub const CLIENT_FILE: &str = "unrestricted-client.toml";

pub const CONVERT: &str = "convertToGameMessage";
pub const REQUIRE: &str = "requireUnrestrictedClient";
const MESSAGE: &str = "requireUnrestrictedClientMessage";
pub const WARN: &str = "warnOnReportableServer";
pub const TOAST: &str = "hideWarningToast";
pub const SYSTEM: &str = "hideSystemMessageIndicators";
pub const INSECURE: &str = "hideInsecureMessageIndicators";

/// The files as the original writes them the first time, without the settings that were left out.
pub const SERVER_TEXT: &str = "\
#Send player chat to clients as system messages instead of unsigned player chat. Chat is unreportable either way, since the server strips signatures.
#On: players without Unrestricted see no \"Not Secure\" markers, but system messages lose their sender, so hiding a player and sender-based chat mods stop working.
#Off: chat stays player chat. Players without Unrestricted see it as \"Not Secure\", or not at all with \"Only Show Secure Chat\" on, as they chose.
convertToGameMessage = false
#Disconnect players whose client doesn't have Unrestricted.
requireUnrestrictedClient = false
#Disconnect message for players without Unrestricted. Shown as plain text, since their client doesn't have Unrestricted's translations.
requireUnrestrictedClientMessage = \"This server requires the Unrestricted mod on your client.\"
";
pub const CLIENT_TEXT: &str = "\
#When joining a multiplayer server without Unrestricted, show a chat line saying that chat on that server can still be reported.
warnOnReportableServer = true
#Hide the \"chat messages can't be verified\" toast shown when joining.
hideWarningToast = true
#Hide the grey bar next to system messages. The server sends player chat as system messages, so most chat would carry it.
hideSystemMessageIndicators = true
#Hide the \"Not Secure\" indicator on other players' messages. The server strips signatures, so every player message would carry it.
hideInsecureMessageIndicators = true
";

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub convert: bool,
    pub require: bool,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Client {
    pub warn: bool,
    pub hide_toast: bool,
    pub hide_system: bool,
    pub hide_insecure: bool,
}

impl Client {
    pub const DEFAULT: Self = Self { warn: true, hide_toast: true, hide_system: true, hide_insecure: true };
}

static SERVER: RwLock<Server> = RwLock::new(Server { convert: false, require: false, message: String::new() });
static CLIENT: RwLock<Client> = RwLock::new(Client::DEFAULT);
/// The same as in `SERVER`, for the server's tick.
static CONVERTS: AtomicBool = AtomicBool::new(false);
/// Whether the server settings were read since the game was last told which packets to hold.
static UNTOLD: AtomicBool = AtomicBool::new(false);
static READ: AtomicU32 = AtomicU32::new(0);

pub fn set_server(server: Server) {
    CONVERTS.store(server.convert, Ordering::Relaxed);
    *SERVER.write().unwrap_or_else(|e| e.into_inner()) = server;
    READ.fetch_add(1, Ordering::Relaxed);
    UNTOLD.store(true, Ordering::Release);
}

pub fn set_client(client: Client) {
    *CLIENT.write().unwrap_or_else(|e| e.into_inner()) = client;
}

pub fn client() -> Client {
    *CLIENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Whether player chat goes out as system messages.
pub fn converts() -> bool {
    CONVERTS.load(Ordering::Relaxed)
}

/// Whether to convert, once after each time the settings were read.
pub fn converts_now() -> Option<bool> {
    (UNTOLD.load(Ordering::Relaxed) && UNTOLD.swap(false, Ordering::Acquire)).then(converts)
}

/// Another number after each time the server settings were read, so also in every world.
pub fn times_read() -> u32 {
    READ.load(Ordering::Relaxed)
}

/// The text for players without the mod, when the server doesn't let them in.
pub fn refusal() -> Option<String> {
    let server = SERVER.read().unwrap_or_else(|e| e.into_inner());
    server.require.then(|| server.message.clone())
}

/// Reads the server settings as the original does. A missing or unusable one becomes its default.
pub fn parse_server(text: &str) -> (Server, Checked) {
    let checked = config_file::check(SERVER_TEXT, text, |setting, value| match setting {
        MESSAGE if value.as_str().is_some() => Verdict::Right,
        MESSAGE => Verdict::Useless,
        _ => switch(value).map_or(Verdict::Useless, |_| Verdict::Right),
    });
    let server = Server {
        convert: is_on(&checked, CONVERT),
        require: is_on(&checked, REQUIRE),
        message: checked.get(MESSAGE).and_then(Value::as_str).unwrap_or_default().to_owned(),
    };
    (server, checked)
}

pub fn parse_client(text: &str) -> (Client, Checked) {
    let checked =
        config_file::check(CLIENT_TEXT, text, |_, value| switch(value).map_or(Verdict::Useless, |_| Verdict::Right));
    let client = Client {
        warn: is_on(&checked, WARN),
        hide_toast: is_on(&checked, TOAST),
        hide_system: is_on(&checked, SYSTEM),
        hide_insecure: is_on(&checked, INSECURE),
    };
    (client, checked)
}

fn is_on(checked: &Checked, setting: &str) -> bool {
    checked.get(setting).and_then(switch).unwrap_or(false)
}

/// A yes or no, also in quotes.
fn switch(value: &Value) -> Option<bool> {
    let word = || value.as_str()?.to_ascii_lowercase().parse().ok();
    value.as_bool().or_else(word)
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
    fn the_first_files_are_right_and_have_the_defaults() {
        let default = Server {
            convert: false,
            require: false,
            message: "This server requires the Unrestricted mod on your client.".to_owned(),
        };
        for text in [SERVER_TEXT, ""] {
            let (server, checked) = parse_server(text);
            assert_eq!((server, checked.text.as_str()), (default.clone(), SERVER_TEXT));
        }
        for text in [CLIENT_TEXT, ""] {
            let (client, checked) = parse_client(text);
            assert_eq!((client, checked.text.as_str()), (Client::DEFAULT, CLIENT_TEXT));
        }
        assert!(parse_server(SERVER_TEXT).1.right && parse_client(CLIENT_TEXT).1.right);
    }

    #[test]
    fn a_switch_reads_yes_and_no_also_in_quotes() {
        for (found, on, right) in [
            ("true", true, true),
            ("\"true\"", true, true),
            ("\"TRUE\"", true, true),
            ("\"false\"", false, true),
            ("\"yes\"", false, false),
            ("1", false, false),
        ] {
            let text = SERVER_TEXT.replace("Client = false", &format!("Client = {found}"));
            let (server, checked) = parse_server(&text);
            assert_eq!((server.require, checked.right), (on, right), "{found}");
        }
        let (client, checked) = parse_client(&CLIENT_TEXT.replace("Toast = true", "Toast = 0"));
        assert_eq!((client, checked.right), (Client::DEFAULT, false));
    }

    #[test]
    fn the_message_is_any_text_and_only_text() {
        let with = |found: &str| {
            let text = SERVER_TEXT.replace("\"This server requires the Unrestricted mod on your client.\"", found);
            let (server, checked) = parse_server(&text);
            (server.message, checked.right)
        };
        assert_eq!(with("\"Get it at é\""), ("Get it at é".to_owned(), true));
        assert_eq!(with("\"\""), (String::new(), true));
        assert_eq!(with("5"), (parse_server("").0.message, false));
    }

    #[test]
    fn a_server_that_asks_for_the_mod_has_a_text_for_the_others() {
        let _alone = alone();
        let mut server = parse_server("").0;
        set_server(server.clone());
        assert_eq!(refusal(), None);
        server.require = true;
        server.message = "No.".to_owned();
        set_server(server);
        assert_eq!(refusal().as_deref(), Some("No."));
        set_server(parse_server("").0);
    }

    #[test]
    fn the_game_hears_once_of_each_time_the_settings_were_read() {
        let _alone = alone();
        let before = times_read();
        set_server(Server { convert: true, ..parse_server("").0 });
        assert_eq!((converts(), converts_now(), converts_now()), (true, Some(true), None));
        set_server(parse_server("").0);
        assert_eq!((converts(), converts_now(), converts_now()), (false, Some(false), None));
        assert_eq!(times_read(), before + 2);
    }
}
