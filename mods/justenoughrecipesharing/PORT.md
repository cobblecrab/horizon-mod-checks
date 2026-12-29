# Port: Just Enough Recipe Sharing

- Original: Just Enough Recipe Sharing (JERS) 26.1.2-1.1.3, NeoForge, https://modrinth.com/mod/just-enough-recipe-sharing
- Licence: MIT / MIT -> publishable with credit
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with four changes to the game itself. It needs our own JEI
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`. The Fabric half isn't in the pack's file.

| Part | In the original | Covered by |
|---|---|---|
| The button beside a recipe | `JeiRecipeSharingPlugin`, `RecipeShareButtonController` | B1 to B4 |
| What is sent | `ShareRecipePacket`, `FuelPayload`, `FocusPayload`, `PacketContext` | B4, B5 |
| The server | `ShareRecipePacket.handleServer` | B6 to B8 |
| What comes in | `ClientRecipeShareManager`, `RecipeChatComponentFactory` | B9 to B12 |
| Room in the chat | `ChatComponentMixin`, `RecipeChatLookup` | B13 |
| The recipe in the chat | `ChatComponentMixin2`, `ClientDrawRecipeInChat`, `InvokerChatComponent` | B14 to B17 |
| Clicking it | `ChatScreenMixin`, `ClientChatRecipeInteraction` | B18 |
| The setting | `Config`, `ConfigImpl` | B19, B20 |
| The button's picture, English and Japanese | `assets/justenoughrecipesharing` | B21 |
| Loader start-up, registration of the packet | `ModInitializerImpl`, `Services`, `IPlatformHelper`, `NeoForgePlatformHelper`, `Constants` | not needed: Horizon's own calls do this |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game. "Both windows" is the real Java game and ours next to each other, dot by dot;
"both servers" a real NeoForge server and ours, with test players that send the mod's messages.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | Every recipe in JEI gets one more button, with a 9 by 9 picture | observed: original source | `share.rs`, `Ours` | played:0.1 both windows, on 9 kinds of recipes | done |
| B2 | A recipe that can't be written down gets no button | observed: original source | `share.rs`, `written` |  | coded |
| B3 | The button says "Share this recipe." | observed: original source | `share.rs`, `Button` | played:0.1 both windows | done |
| B4 | A click sends the recipe, and for every slot what it shows at that moment. A slot that can't be written down is left out, and the log says so | observed: original source | `share.rs`, `shown` | rule:json_comes_back_as_it_went, played:0.1 both windows, 9 kinds of recipes. A slot that can't be written down was not met | done |
| B5 | The message has the original's name, version and bytes: the page, the recipe with its kind (normal or fuel), the slots, and the player's name, 16 letters at most | observed: original source | `packet.rs` | rule:its_bytes_are_those_of_the_original, rule:a_recipe_is_wrapped_with_its_kind, rule:a_name_is_cut_after_16_letters, rule:what_the_original_refuses_is_refused, played:0.1 both servers with test players, 10 right messages and 12 broken ones: the same come through, and the same throw the sender out | done |
| B6 | The server sends it on to every player, the one who shares too | observed: original source | `lib.rs`, `shared` | played:0.1 both servers with 3 test players, also with regions | done |
| B7 | A player can share once in 3 seconds. Sooner, only that player is told how many seconds are left | observed: original source | `cooldown.rs` | rule:a_player_waits_three_seconds_and_hears_how_long, played:0.1 both servers with test players, also with regions, and both windows | done |
| B8 | The server believes the name in the message, whoever sent it | observed: original source | `lib.rs`, `shared` | played:0.1 both servers with test players | done |
| B9 | With the setting off, nothing of it shows | observed: original source | `share.rs`, `receive` | played:0.1 both windows, turned off and on in the file while playing | done |
| B10 | Nothing shows for a page this player's JEI doesn't have, a recipe it can't read (the log says so), a slot it can't read, or a recipe the page doesn't want | observed: original source | `share.rs`, `read` |  | coded |
| B11 | The chat says "(name) shared a recipe: ", as if the server said it: a player hidden on the Social Interactions screen stays hidden, and the narrator reads it | observed: original source, vanilla: `ChatListener.handleSystemMessage` | `game/said.rs` | rule:a_mark_is_the_originals_and_is_read_back, played:0.1 both windows, only the words. The hidden player and the narrator were not tried | done |
| B12 | The last 50 recipes are kept. The one that wasn't looked at for the longest goes first, and its message stays without a recipe | observed: original source | `store.rs` | rule:the_one_that_wasnt_looked_at_goes_first, played:0.1 both windows, 50 more shared. The chat keeps only its newest 100 lines, so with recipes of this size nobody gets to see the 51st | done |
| B13 | The message gets empty lines below it, as many as the recipe needs with 4 pixels above it, again each time the chat is laid out | observed: original source | `mixins/room.rs`, `room.rs` | rule:a_recipe_gets_as_many_lines_as_it_needs, played:0.1 both windows, with 5 sets of chat sizes and 26 places of scrolling | done |
| B14 | The recipe is drawn over those lines, once, with the slots as they were shared, and grows with Chat Text Size | observed: original source | `game/chat.rs`, `room.rs` | rule:a_recipe_stands_over_its_lines_and_once_only, played:0.1 both windows, the same sizes and places | done |
| B15 | It is cut off at the edges of the chat | observed: original source | `game/chat.rs`, `room.rs` | rule:what_doesnt_fit_the_chat_is_cut_off, rule:the_usual_settings_give_the_usual_chat, played:0.1 both windows, the same sizes and places | done |
| B16 | It doesn't fade. In the closed chat it is gone after 10 seconds, at once | observed: original source | `room.rs`, `shows` | rule:a_closed_chat_shows_a_message_for_ten_seconds, played:0.1 both windows | done |
| B17 | In the open chat, the slot below the mouse lights up and says what it is. Which slot counts: B25 | observed: original source | `chat.rs`, `draw` | played:0.1 both windows, 9 places of the mouse | done |
| B18 | A left click on it in the open chat opens the recipe in JEI, with its slots as they were shared. The game does with the click what it always does | observed: original source | `chat.rs`, `click` | rule:a_click_finds_the_recipe_drawn_last, played:0.1 both windows, 4 places of the mouse | done |
| B19 | One setting in `justenoughrecipesharing-client.toml`: whether shared recipes show in the chat | observed: original source | `settings.rs`, `config_file.rs` | rule:the_file_is_read_and_put_right, rule:the_settings_file_is_read_while_the_game_starts, played:0.1 both windows, the file changed while playing | done |
| B20 | It is on the mod's page in the game, with NeoForge's words: the name from the language file, the explanation from the settings file | observed: original source and NeoForge's | `lib.rs`, `register` | rule:a_change_on_the_page_goes_in_the_file, played:0.1 our window only: the name, the switch, and the file after it. The page itself is Horizon's and looks different from NeoForge's | done |
| B21 | 1 picture and 2 languages | data: the original's files | `assets` | played:0.1 both windows, the picture and English. Japanese was not looked at | done |
| B22 | "true" and "false" in quotes in the settings file count as true and false. In Java the file is taken for right too, and then the game stops when the setting is needed. Allowed by the pack owner (map, D107) | observed: original source. Not played in Java for this mod | `settings.rs`, `switch` | rule:the_file_is_read_and_put_right | adapted |
| B23 | With Chat Text Size at OFF (0%) nothing of a shared recipe shows. In Java the game crashes as soon as one comes in. Allowed by the pack owner (map, D106) | observed: played in real Java, `RecipeLayout.getRectWithBorder` "integer overflow" | `game/chat.rs`, `recipes` | played:0.1 our window: no crash, nothing shows, clicks do nothing | adapted |
| B24 | With Line Spacing above 0% a shared recipe stands right below the line that says who shared it. In Java it is counted with lines of 9 pixels and covers that name. The same without line spacing. Allowed by the pack owner (map, D106) | observed: played in real Java at 50% and 100% | `room.rs`, `places` | rule:a_recipe_stands_below_its_message_with_any_line_spacing, played:0.1 both windows at 0%, 50% and 100% | adapted |
| B25 | The slot below the mouse is the one that lights up and says its name, at every Chat Text Size. In Java the place of the mouse isn't turned into the chat's own size: 4 pixels beside it at 100%, no name or a wrong one at 50%. Allowed by the pack owner (map, D106) | observed: played in real Java at 50% and 100% | `chat.rs`, `draw` | rule:a_click_finds_the_recipe_drawn_last, played:0.1 both windows, 6 places of the mouse at 50% and at 100% | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| Just Enough Items | The button, writing recipes down and reading them, drawing them, its recipe window | Our own JEI, through its part for other mods (`jei::api`) |
| toml_edit 0.25 | In our own code: writes a corrected settings file without touching the rest of it | From the Rust registry, the same as our other mods |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B11 | A line in one's own chat as if the server said it, with a mark in it | `LocalPlayer.sendSystemMessage` | not asked: the pack is private. `mixins/say.rs` does it |
| B13 | Room between the lines of the chat | none, the original changes the game too | not asked. `mixins/room.rs` does it |
| B14, B15 | Drawing in the chat's own pixels, right after its lines | none, the original changes the game too | not asked. `mixins/recipes.rs` does it |

## Speed and threads

- Nothing was measured yet.
- Until the first recipe comes, a frame costs one look at an empty list. After that, only while the open chat or a message of the last
  10 seconds can show one: then the chat's lines are asked for a second time.
- The original walks through every line of the chat for each line it draws. Ours marks the lines themselves.
- The recipes live in the player's own game, on its one thread. The server only keeps when each player last shared, behind a lock.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the four changes checked again on the next one |
| Horizon can slide new chat lines in (Chat Animation, off at first), which Java can't | The recipe then doesn't slide with its lines |
