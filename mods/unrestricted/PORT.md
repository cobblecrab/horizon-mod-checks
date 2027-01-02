# Port: Unrestricted

- Original: Unrestricted 26.1.2-1.0.0, NeoForge, https://www.curseforge.com/minecraft/mc-mods/unrestricted
- Licence: WTFPL -> publishable (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, on both sides, with twelve mixins and one support module
- Scope of this version: everything the original does, except what gets around Microsoft's limits on an account (B17) and the
  switch for data collection (B16).

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| Chat keys and signatures are thrown away | `MixinServerboundChatSessionUpdatePacket`, `MixinServerboundChatPacket`, `MixinServerboundChatCommandSignedPacket` | B1, B4 |
| The server never asks for signed chat | `MixinDedicatedServer` | B2 |
| No "[Not Secure]" in the server's log | `MixinPlayerList` | B3 |
| Chat as system messages | `MixinServerCommonPacketListenerImpl` | B5, B21 |
| The server's settings | `ServerConfig` | B6, B17, B20 |
| Asking players for the mod | `UnrestrictedNetwork`, `AccountCheckTask`, `ServerSettingsPayload`, `ClientPayloadHandler` | B7, B8, B18 |
| What a player's game knows about the server | `ClientState`, `MixinConnectScreen`, `UnrestrictedClient` | B8, B13 |
| No chat key on such a server | `MixinMinecraft` | B9 |
| Marks beside chat lines | `MixinGuiMessageTag`, `MixinChatListener` | B10, B11 |
| The message at the top right | `MixinToastComponent` | B12 |
| The player's settings and the settings page | `ClientConfig`, `UnrestrictedClient` | B14, B20 |
| The button to report a player | `MixinPlayerEntry` | B15 |
| Data collection | `MixinClientTelemetryManager`, `MixinTelemetryInfoScreen`, `TelemetryLevel` | B16 |
| Limits on a Microsoft account | `AccountFlags`, `MultiplayerBan`, `AccountStatus`, `AccountReportPayload`, `AccountReportEvent`, `MixinTitleScreen` | B17 |
| Texts | `assets/unrestricted/lang/en_us.json` | B19 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | The server ignores the chat key a player's game sends, and takes every chat line as unsigned. So nothing anybody says there can be reported, also not by players without the mod | observed: original source (`MixinServerboundChatSessionUpdatePacket`, `MixinServerboundChatPacket`) | `serverbound_packet_body` | played:0342a42 both games: a player sends lines with and without a signature, before and after a chat key, and every player gets the same unsigned lines. Without the mod Java throws that player out | done |
| B2 | A server that asks for signed chat (`enforce-secure-profile`) doesn't, whatever its settings say | observed: original source (`MixinDedicatedServer`); vanilla: `DedicatedServer.enforceSecureProfile` | mixin `no_chat_keys` | played:0342a42 with `online-mode` on, Java's server says it asks for signed chat without the mod, and not with it. Horizon's never says so, also without the mod, so that shows nothing. Trying it takes a player with a real account | coded |
| B3 | The server's log doesn't put "[Not Secure]" before what players say | observed: original source (`MixinPlayerList`) | mixin `log` | played:0342a42 the same twelve lines in both logs | done |
| B4 | Commands with a signature, such as `/msg` and `/me`, lose it and work as usual | observed: original source (`MixinServerboundChatCommandSignedPacket`) | `serverbound_packet_body`, `commands.rs` | rule:a_command_keeps_everything_but_its_signatures played:0342a42 `/msg`, `/me`, `/say` and `/teammsg`, signed and not | done |
| B5 | `convertToGameMessage`, off at first: what players say goes out as system messages with the same look. That counts for every line of player chat, also `/msg`, `/me` and `/say`. | observed: original source (`MixinServerCommonPacketListenerImpl`) | mixin `as_system_messages`, `shared/chat.rs` | played:0342a42 both games: 24 lines to one player and 18 to another, all the same, also turned on and off while playing | done |
| B6 | Settings of the server in `config/unrestricted-server.toml`, or the world's own copy in `serverconfig`. Read again while playing. A wrong value goes back to its default | observed: original source (`ServerConfig`); docs: NeoForge's server settings | `settings.rs`, `config_file.rs`, mixin `which_world` | rule:the_first_files_are_right_and_have_the_defaults rule:the_message_is_any_text_and_only_text played:0342a42 the files are the same letter for letter, but for what B17 leaves out; changed while playing; a world's own copy wins and is put right | done |
| B7 | `requireUnrestrictedClient`, off at first: a player without the mod can't join and reads `requireUnrestrictedClientMessage`. The host of an own world always can | observed: original source (`AccountCheckTask`, `UnrestrictedNetwork`) | mixin `require` | rule:a_server_that_asks_for_the_mod_has_a_text_for_the_others played:0342a42 both games: refused with the same text, let in after the setting is off, refused with a new text. Also in an own world that is open to others. Ours refuses a moment later, just before the player would be in the world; nobody hears of them, and the log has the same line | done |
| B8 | A player's game knows whether the server has the mod. It forgets it on leaving, and when `/transfer` sends the player to another server. Only a server in between that swaps inside one connection would keep it | observed: original source (`ClientState`) | `client_connection_init`, mixin `connects`, `client.rs` | rule:each_thing_is_hidden_only_there_and_only_when_its_setting_is_on played:0342a42 in real windows, on servers with and without the mod. `/transfer` to a server without the mod: both games forget it and show the yellow line. A server in between was not tried | done |
| B9 | On such a server the player's game sends no chat key and signs nothing | observed: original source (`MixinMinecraft`) | mixins `no_key_at_login`, `no_key_later` | Nobody saw it: only a game with a real account has a key | coded |
| B10 | No "Not Secure" mark beside what players say there, while `hideInsecureMessageIndicators` is on | observed: original source (`MixinChatListener`) | mixin `not_secure` | played:fbf1ec3 real windows of both games: no marks with the setting on, marks with it off and on other servers | done |
| B11 | No grey bar beside system messages there, while `hideSystemMessageIndicators` is on | observed: original source (`MixinGuiMessageTag`) | mixin `system_bar` | played:fbf1ec3 the same pictures as for B10. What `/say` from the console looks like is Horizon's own, see `MOD.md` | done |
| B12 | No message "Chat messages can't be verified" at the top right there, while `hideWarningToast` is on | observed: original source (`MixinToastComponent`) | `toast_add` | played:fbf1ec3 the same pictures | done |
| B13 | On joining any other server a yellow line says that chat there can be reported, while `warnOnReportableServer` is on. Not in the player's own world | observed: original source (`UnrestrictedClient`) | `client_player_logging_in` | played:fbf1ec3 real windows of both games, on and off, and an own world | done |
| B14 | The player's settings in `config/unrestricted-client.toml`, and a page to change the switches of both files. **Different, as decided (map, D106):** the page is Horizon's own. A click is saved at once and there is no Undo, the text of B7 can only be changed in the file, and the server's switches can always be clicked. On somebody else's server a click changes the player's own file | observed: original source (`ClientConfig`, `UnrestrictedClient`); docs: NeoForge's settings page | `page.rs`, `setting_changed`, `client_tick_post` | rule:a_click_changes_that_switch_and_nothing_else rule:every_switch_has_a_name_and_the_note_from_the_file played:0342a42 each switch clicked and seen in its file, and a file changed by hand seen on the page | adapted |
| B15 | Social Interactions (key P) has no button to report a player, on any server | observed: original source (`MixinPlayerEntry`) | mixin `no_report_button` | played:fbf1ec3 real windows of both games. Horizon alone shows a grey button that does nothing | done |
| B16 | `disableTelemetry`, and "None" on the data collection screen. **Left out, as decided (map, D106):** Horizon never sends that data and has no such screen | observed: original source (`MixinClientTelemetryManager`, `MixinTelemetryInfoScreen`) | none | | dropped |
| B17 | What gets around Microsoft's limits on an account: `allowBannedAccounts`, `allowMultiplayerDisabledAccounts`, `allowChatDisabledAccounts`, the report a player's game sends about its account, the event for other mods, and the Multiplayer button that works for a banned account. **Left out, as decided (map, D106).** So the server also refuses nobody because of their account | observed: original source (`AccountFlags`, `AccountCheckTask`, `MixinTitleScreen`) | none | | dropped |
| B18 | A player without the mod can join a server with it, and a player with it a server without it | observed: original source (`UnrestrictedNetwork`, optional payloads) | `register`, mixin `not_needed` | played:fbf1ec3 both ways, in real windows | done |
| B19 | English texts | data: the original's file, unchanged | `assets/unrestricted/lang` | rule:every_switch_has_a_name_and_the_note_from_the_file played:0342a42 the yellow line and the page | done |
| B20 | `"true"` or `"false"` in quotes: Java takes it for right and then gives an error each time it asks for it, so with `convertToGameMessage = "true"` chat doesn't arrive. **Different, as decided (map, D107):** ours reads the word. The file stays as it is | observed: Java's ClassCastException | `settings.rs` (`switch`) | rule:a_switch_reads_yes_and_no_also_in_quotes played:0342a42 the chat line is lost in Java and arrives in ours; both leave the file alone | adapted |
| B21 | Turning `convertToGameMessage` off while people play. In the original the next line of chat throws out everybody who got a converted line, with "Detected a missed or reordered chat message from the server". **Different, as decided (map, D106):** in ours they stay, because a converted line gives its number back | observed: in Java, real windows and test players; a mistake in the original | mixin `as_system_messages`, `shared/chat.rs` | played:0342a42 turned on, off, on and off with players talking: nobody leaves, in Horizon's own window with and without the mod. In Java both windows leave | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| toml_edit 0.25 | In our own code: reads the settings and puts a wrongly written file right | From the Rust registry; the same as our other mods |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B2 | Whether a server asks for signed chat | `DedicatedServer.enforceSecureProfile`, by mixin | not asked: the pack is private |
| B3 | A line before it goes in the log | log4j filters | not asked |
| B5 | Another kind of packet in place of one that goes out | `ServerCommonPacketListenerImpl.send`, by mixin | not asked |
| B7 | Which channels a player's game has, while it joins | `ICommonPacketListener.hasChannel` | not asked |
| B9 to B11, B15 | A player's chat key, marks beside chat lines, the button to report | mixins in the original too | not asked |

## Speed and threads

- With `convertToGameMessage` off, no packet waits for this mod.
- With it on, only player chat waits, until the end of the tick, and is rewritten there. Horizon looks up each packet's number for that.
- The player's game looks at one yes or no per tick, for the settings page.
- Social Interactions is drawn once, and then the squares of the button are made invisible, only while it is open.
- What a changed line costs wasn't measured. What the regions share is in `tools/twin/scripts/unrestricted/shared.toml`.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the twelve mixins checked again on the next one |
| `as_system_messages` and `no_report_button` hold a copy of a Horizon function | A later Horizon may change its own, and ours stays behind |
| The page doesn't follow a file that is changed by hand while no world is open | It shows the old value until a world opens |
| The grey bar of a deleted message isn't hidden by ours | Nothing today: on such a server no message can be deleted, because none is signed |
