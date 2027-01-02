//! What the server and a player's own game tell each other: `DynRegPayloads`, `TagSyncPayload` and `ButtonClickPayload`.
use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex, OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use mod_api::{
    ClientHost, Identifier, PayloadCodec, PayloadId, PlayerRef, Registrar, ServerHost, ToClient, ToServer,
    serde_json::{self, Value, json},
};

use crate::{ID, registry};

#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Begins {
    registry: String,
}

#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Entry {
    registry: String,
    id: String,
    json: Vec<u8>,
}

/// Everything after it is there: the tags, as JSON.
#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Ends {
    registry: String,
    tags: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, PayloadCodec)]
struct Button {
    button: i32,
}

struct Tokens {
    begins: ToClient<Begins>,
    entry: ToClient<Entry>,
    ends: ToClient<Ends>,
    button: ToServer<Button>,
}

type Listener = Arc<dyn Fn(&mut dyn ServerHost, PlayerRef, i32) + Send + Sync>;

static TOKENS: OnceLock<Tokens> = OnceLock::new();
static BUTTONS: RwLock<Vec<Listener>> = RwLock::new(Vec::new());
/// This game runs the world itself, so it has everything already.
static OWN_WORLD: AtomicBool = AtomicBool::new(false);
/// Who's in: nothing can be sent before that.
static IN: Mutex<Option<HashSet<u128>>> = Mutex::new(None);

/// `IButtonContainer`: a player clicked a button. The listener looks whether that player has its window open.
pub fn on_button(listener: impl Fn(&mut dyn ServerHost, PlayerRef, i32) + Send + Sync + 'static) {
    BUTTONS.write().unwrap_or_else(PoisonError::into_inner).push(Arc::new(listener));
}

/// Tells the server that the player clicked a button.
pub fn click(host: &mut dyn ClientHost, button: i32) {
    if let Some(tokens) = TOKENS.get()
        && let Err(refusal) = tokens.button.send(host, &Button { button })
    {
        log::debug!("{ID}: the server wasn't told of a button: {refusal:?}");
    }
}

/// Nothing from a server counts where the world runs.
fn received(registry: &str, with: impl FnOnce(&dyn registry::Reads)) {
    if OWN_WORLD.load(Ordering::Relaxed) {
        return;
    }
    if let Some(registry) = registry::by_id(registry).filter(|registry| registry.is_synced()) {
        with(registry);
    }
}

fn tags_of(json: &[u8]) -> Vec<(Identifier, Vec<Identifier>)> {
    let Ok(Value::Object(tags)) = serde_json::from_slice(json) else { return Vec::new() };
    let id = |text: &str| Identifier::parse(text).ok();
    tags.iter()
        .filter_map(|(tag, ids)| Some((id(tag)?, ids.as_array()?.iter().filter_map(|one| id(one.as_str()?)).collect())))
        .collect()
}

pub fn register(registrar: &mut dyn Registrar) {
    let id = |name: &str| PayloadId(format!("{ID}:{name}"));
    let mut payloads = registrar.payload_handlers();
    let mut view = payloads.registrar("1");
    let tokens = Tokens {
        begins: view.play_to_client_typed::<Begins>(id("reload_sync_start"), |begins, _| {
            received(&begins.registry, |registry| registry.receive_start());
            Ok(())
        }),
        entry: view.play_to_client_typed::<Entry>(id("reload_sync_content"), |entry, _| {
            received(&entry.registry, |registry| match (Identifier::parse(&entry.id), serde_json::from_slice(&entry.json)) {
                (Ok(id), Ok(value)) => registry.receive_entry(id, value),
                _ => log::error!(
                    "Failure when deserializing a dynamic registry object via network: Registry: {}, Object ID: {}",
                    entry.registry,
                    entry.id
                ),
            });
            Ok(())
        }),
        ends: view.play_to_client_typed::<Ends>(id("reload_sync_end"), |ends, _| {
            received(&ends.registry, |registry| {
                registry.receive_tags(tags_of(&ends.tags));
                registry.receive_end();
            });
            Ok(())
        }),
        button: view.play_to_server_typed::<Button>(id("button_click"), |click, cx| {
            let player = cx.player().map_err(|e| format!("{e:?}"))?;
            let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
            let listeners = BUTTONS.read().unwrap_or_else(PoisonError::into_inner).clone();
            listeners.iter().for_each(|listener| listener(host, player, click.button));
            Ok(())
        }),
    };
    let _ = TOKENS.set(tokens);
}

/// A player who left between two lines isn't there to be told.
fn to<T: PayloadCodec>(host: &mut dyn ServerHost, player: PlayerRef, token: &ToClient<T>, value: &T) {
    if let Err(refusal) = token.send(host, player, value) {
        log::debug!("{ID}: a player wasn't told: {refusal:?}");
    }
}

fn tell(host: &mut dyn ServerHost, player: PlayerRef) {
    let Some(tokens) = TOKENS.get() else { return };
    for one in registry::all().into_iter().filter(|one| one.is_synced()) {
        let registry = one.id().to_owned();
        let (entries, tags) = one.send();
        to(host, player, &tokens.begins, &Begins { registry: registry.clone() });
        for (id, value) in entries {
            to(host, player, &tokens.entry, &Entry { registry: registry.clone(), id: id.to_string(), json: value.to_string().into_bytes() });
        }
        let texts = |ids: Vec<Identifier>| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
        let tags: serde_json::Map<_, _> = tags.into_iter().map(|(tag, ids)| (tag.to_string(), json!(texts(ids)))).collect();
        to(host, player, &tokens.ends, &Ends { registry, tags: Value::Object(tags).to_string().into_bytes() });
    }
}

fn who<T>(with: impl FnOnce(&mut HashSet<u128>) -> T) -> T {
    with(IN.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default())
}

pub(crate) fn joined(host: &mut dyn ServerHost, player: PlayerRef) {
    who(|players| players.insert(player.uuid()));
    tell(host, player);
}

pub(crate) fn left(player: u128) {
    who(|players| players.remove(&player));
}

/// The data packs were read anew. Somebody who's still joining is told by [`joined`].
pub(crate) fn read_anew(host: &mut dyn ServerHost, player: PlayerRef) {
    if who(|players| players.contains(&player.uuid())) {
        tell(host, player);
    }
}

/// The world runs here, or doesn't any more.
pub(crate) fn own_world(runs: bool) {
    OWN_WORLD.store(runs, Ordering::Relaxed);
    if !runs {
        who(HashSet::clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_come_over() {
        let tags = tags_of(br#"{"a:b": ["c:d", "e:f"], "g:h": []}"#);
        let id = |text| Identifier::parse(text).unwrap();
        assert_eq!(tags, [(id("a:b"), vec![id("c:d"), id("e:f")]), (id("g:h"), vec![])]);
        assert!(tags_of(b"nothing").is_empty());
    }
}
