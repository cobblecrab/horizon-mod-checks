//! `convertToGameMessage`: what a player says goes out as a line of the game.
use super::{Game, Ruling, outgoing_watch, rule_staged_body};
use horizon_client::lan::data::{component_nbt, decorate_chat_component};
use horizon_core::nbt::Tag;
use horizon_protocol::buf::Reader;
use horizon_protocol::ids::play::clientbound::PLAYER_CHAT;
use horizon_protocol::packets::play::{ChatTypeHolder, Clientbound, PlayerChat, SystemChat};

/// How this server's chat types write a line, by their number, and for which reading of the settings that was looked up:
/// each world reads them anew.
static TYPES: std::sync::Mutex<(u32, Vec<Option<Tag>>)> = std::sync::Mutex::new((0, Vec::new()));

/// Whether player chat waits for the end of the tick.
pub fn hold(on: bool) {
    outgoing_watch::watch_for(::mod_unrestricted::MOD_ID, &[PLAYER_CHAT], on);
}

/// Horizon's `rule_outgoing_packets`, with player chat changed after every mod has said what it wants with it.
pub fn send_held(game: &mut Game<'_>) {
    const ROUNDS: usize = 4;
    for _ in 0..ROUNDS {
        let Some(host) = game.lan.as_ref() else {
            return;
        };
        let guests = host.hub.guests.iter().filter(|guest| guest.sender.staging());
        let staging: Vec<(u32, u128)> = guests.map(|guest| (guest.conn, guest.uuid)).collect();
        if staging.is_empty() {
            return;
        }
        for (conn, player) in staging {
            let Some(guest) = game.lan.as_ref().and_then(|host| host.hub.guest(conn)) else {
                continue;
            };
            let staged = guest.sender.take_staged();
            let mut rulings = Vec::with_capacity(staged.len());
            game.as_guest(conn, |game| {
                for body in &staged {
                    let from_mod = body.is_from_mod();
                    let watched = outgoing_watch::watched_body;
                    rulings.push(rule_staged_body(body, from_mod, watched, |id, view, from_mod, bytes, canceled| {
                        game.native_server_packet(player, id, view, from_mod, bytes, canceled);
                    }));
                }
            });
            // A player who left meanwhile: the packets go out as they were.
            rulings.resize(staged.len(), Ruling::Keep);
            let mut converted = 0;
            for (body, ruling) in staged.iter().zip(&mut rulings) {
                converted += i32::from(convert(game, body, ruling));
            }
            // A player's game counts only the player chat it gets, and leaves the server when a number is missing.
            if converted > 0 && let Some(host) = game.lan.as_mut() {
                host.hub.update_guest(conn, |guest| guest.chat_index -= converted);
            }
            if let Some(guest) = game.lan.as_ref().and_then(|host| host.hub.guest(conn)) {
                guest.sender.release_ruled(staged.into_iter().zip(rulings));
            }
        }
    }
}

/// Changes what is sent in the place of `body`, when that is player chat which other mods let through. Says whether it did.
fn convert(game: &Game<'_>, body: &[u8], ruling: &mut Ruling) -> bool {
    let sent = match ruling {
        Ruling::Keep => body,
        Ruling::Replace(changed) => &changed[..],
        Ruling::Cancel => return false,
    };
    let mut reader = Reader::new(sent);
    if reader.varint().ok() != Some(PLAYER_CHAT) {
        return false;
    }
    let Ok(Clientbound::PlayerChat(chat)) = Clientbound::decode(PLAYER_CHAT, reader.rest()) else {
        return false;
    };
    let line = SystemChat { content: line(game, &chat), overlay: false };
    *ruling = Ruling::Replace(Clientbound::SystemChat(line).encode());
    true
}

fn line(game: &Game<'_>, chat: &PlayerChat) -> Tag {
    let content = match &chat.unsigned_content {
        Some(content) => horizon_client::scoreboard::tag_to_json(content),
        None => serde_json::Value::from(chat.content.as_str()),
    };
    let write = |decoration: Option<&Tag>| {
        component_nbt(&decorate_chat_component(decoration, "chat.type.text", &chat.chat_type, &content))
    };
    match &chat.chat_type.chat_type {
        ChatTypeHolder::Direct(own) => write(own.to_tag().get("chat")),
        ChatTypeHolder::Registry(id) => {
            let mut types = TYPES.lock().unwrap_or_else(|e| e.into_inner());
            let read = ::mod_unrestricted::settings::times_read();
            if types.0 != read {
                *types = (read, chat_types(game));
            }
            write(usize::try_from(*id).ok().and_then(|id| types.1.get(id)?.as_ref()))
        }
    }
}

fn chat_types(game: &Game<'_>) -> Vec<Option<Tag>> {
    let Some(host) = game.lan.as_ref() else {
        return Vec::new();
    };
    let packets = host.hub.sync_data().registry_packets(false, &game.level_shapes);
    let types = packets.into_iter().find(|packet| packet.registry == "minecraft:chat_type");
    let entries = types.map(|types| types.entries).unwrap_or_default();
    entries.into_iter().map(|entry| entry.data?.get("chat").cloned()).collect()
}
