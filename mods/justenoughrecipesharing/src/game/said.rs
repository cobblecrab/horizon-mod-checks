//! `LocalPlayer.sendSystemMessage`: a line in the chat as if the server had sent it. The steps are those of the game's own
//! `SystemChat` packet, in `apply_packet.rs`.
use crate::game::Game;
use ::horizon_client::chat::ChatSource;
use ::horizon_client::text::{Style, Text, WHITE};
use ::mod_justenoughrecipesharing::{chat, message};

pub(in crate::game) fn say(game: &mut Game<'_>) {
    // A mod can't ask the player's own game for the name.
    chat::set_name(game.own_profile_name());
    for (sharer, recipe) in chat::take_said() {
        let mark = Style { insertion: Some(message::mark(recipe)), ..Style::color(WHITE) };
        let mut line = Text::translate(message::WORDS, &[Text::literal(sharer), Text::styled(message::SPACES, mark)]);
        // Somebody the player hid on the Social Interactions screen.
        if game.hides_matched_name(&line) {
            continue;
        }
        let spoken = line.clone();
        if game.chat_received(true, false, 0, None, None, &mut line) && game.add_chat_line(line, ChatSource::Server) {
            game.say_system_chat_queued(&spoken);
        }
    }
}
