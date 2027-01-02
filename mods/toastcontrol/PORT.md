# Port: Toast Control

- Original: Toast Control 10.0.0, NeoForge, Minecraft 26.1.2, https://modrinth.com/mod/toast-control
- Licence: MIT / MIT -> publishable (this pack stays private). Its maker doesn't want their art used, so none is in here
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, six modules and ten mixins, only for the player's own game. Needs Placebo to be there, as the original does
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| `advancements`, `recipes`, `system`, `tutorial` | `ToastConfig`, `ToastControl.isBlocked` | B1 |
| `global_vanilla`, `global_modded`, `global` | the same | B2, B3 |
| `blocked_classes` | `handleBlockedClasses` | B4, B24 |
| `print_classes` | `isBlocked` | B5 |
| `force_time` | `BetterToastManager` | B6 |
| `translucent`, `transparent` | `handleToastReloc`, five pictures | B7, B8 |
| `toast_count` | `BetterToastManager` | B9 |
| `x_offset`, `y_offset` | the same | B10 |
| `no_slide`, `start_left`, `top_down` | the same | B11, B12, B13 |
| The key | `ToastControl.keyReg`, `Events.keys` | B14, B23 |
| The settings file | `ToastConfig` | B15, B16 |
| Changing it while playing | `ToastConfig.onLoad` | B17 |
| Its own place for all pop-ups | `BetterToastManager` | B18, B19, B20, B21 |
| Four languages | `lang` | B22 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. "Both windows" means: the real Java game with the original and
Horizon's with ours, the same commands, pictures compared dot by dot in a black room.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | Pop-ups of advancements, of recipes and of the tutorial don't come, those of the system do. Each has its own switch | observed: original source | `rules.rs`, hook `toast_add` | rule:each_setting_blocks_its_own_kinds_and_never_the_song played:0342a42 both windows | done |
| B2 | One switch for all of Minecraft's own, and one for every pop-up. The song that plays is never stopped: the game doesn't ask about it | observed: original source; vanilla: `ToastManager` | `rules.rs` | rule:each_setting_blocks_its_own_kinds_and_never_the_song played:0342a42 in the game, all gone with each of the two | done |
| B3 | One switch for all pop-ups of other mods. Horizon only tells that a mod made one. In Java a pop-up that a mod makes with Minecraft's own class counts as Minecraft's. Allowed by the pack owner (map, D106) | observed: original source | `rules.rs` | rule:each_setting_blocks_its_own_kinds_and_never_the_song played:0342a42 in the game: Minecraft's own still come. No mod with a pop-up was there | adapted |
| B4 | A list of classes that don't come, by Minecraft's own names of 26.1.2. A name that isn't there is told in the log | observed: original source | `settings.rs`, `rules.rs` | rule:classes_are_read_and_wrong_ones_told played:0342a42 both windows, the same line | done |
| B5 | `print_classes`: the log tells the class of each pop-up. For one of another mod it only says so. Allowed by the pack owner (map, D106) | observed: original source | `rules.rs` `told` | played:0342a42 both windows, for Minecraft's own | adapted |
| B6 | `force_time` keeps a pop-up for longer. The file says ticks, but it counts frames, as in the original | observed: original source, seen in the real game | `rules.rs`, mixin `frames` | rule:the_forced_time_counts_frames played:0342a42 both windows | done |
| B7 | Half see-through backgrounds, as it comes. Ours are made from the player's own Minecraft when the game reads its pictures | observed: original source and its pictures | module `pictures_module`, mixin `pictures` | rule:a_high_picture_loses_its_plain_part_and_everything_half_its_colour played:0342a42 both windows, all but 64 to 72 dots at the edge of a tiny icon and the hand, which Horizon also draws otherwise without this mod | done |
| B8 | No background at all, which wins over B7 | observed: original source | `settings.rs`, `popup.rs` | rule:transparent_wins_over_translucent played:0342a42 both windows | done |
| B9 | 1 to 7 pop-ups at once, 3 as it comes. A high one takes several rows, and the others wait their turn | observed: original source | `rules.rs` `Rows` | played:0342a42 both windows | done |
| B10 | Moved by so many dots to the right and down | observed: original source | `rules.rs` `place` | rule:pop_ups_come_from_the_side_the_settings_say played:0342a42 both windows | done |
| B11 | There at once, without sliding | observed: original source | `rules.rs` `place` | rule:pop_ups_come_from_the_side_the_settings_say played:0342a42 both windows | done |
| B12 | On the left | observed: original source | `rules.rs` `place` | rule:pop_ups_come_from_the_side_the_settings_say played:0342a42 both windows | done |
| B13 | From above: the newest on top, and the others slide in again one row lower | observed: original source | `rules.rs`, `frame.rs` | rule:pop_ups_come_from_the_side_the_settings_say played:0342a42 both windows | done |
| B14 | The key J takes all pop-ups away, also those that wait. Under its own heading in Controls | observed: original source | `lib.rs` | played:0342a42 both windows | done |
| B15 | `toastcontrol-client.toml` is written as NeoForge does, and what is wrong in it is put right, all by the rules of Java's own reader. Tried with 260,000 files made by chance, read by Java's code and by ours: the same, but for B16, B24, B25 and B26 | observed: original source and its file | `java_config.rs`, `settings.rs` | rule:what_is_typed_oddly_ends_as_in_java rule:values_are_read_and_written_as_in_java rule:the_defaults_are_the_originals rule:numbers_stay_in_their_range rule:a_right_file_stays_as_it_is played:fbf1ec3 the same file as Java's | done |
| B16 | `true` and `false` in quotes count. In Java the game then fails. Allowed by the pack owner (map, D107) | observed: original source | `settings.rs` `switch` | rule:a_switch_in_quotes_counts played:0342a42 in the game | adapted |
| B17 | A changed file counts at once. All pop-ups go then, the song's too, and the log says "Toast control config reloaded." | observed: original source | `lib.rs`, `frame.rs` | played:0342a42 both windows | done |
| B18 | Timing: sliding in and out, how long each stays, and which comes first | observed: original source; vanilla: `ToastManager` | `frame.rs`, `rules.rs` | played:0342a42 both windows, 6.4 seconds for an advancement | done |
| B19 | One sound for all that come or go in a frame, and the one of a challenge | observed: original source; vanilla: `ToastManager` | `frame.rs` | | coded |
| B20 | Every pop-up goes by the settings: advancements, recipes, tutorial, messages of the system, of worlds in the title screen, of a server's resource pack, of the narrator, of unsigned chat, and those of other mods | observed: original source | `src/game`, seven mixins | played:0342a42 advancements, recipes, tutorial and one of the system. The others not | done |
| B21 | The song that plays lies over the others | vanilla: `ToastManager` | `song.rs`, mixin `song` | rule:the_song_waits_for_the_end_of_the_frame | coded |
| B22 | The key's name in English, Polish, Portuguese and Russian | data: `lang` | `assets/toastcontrol/lang` | played:0342a42 English | done |
| B23 | Two pages Horizon makes itself: Controls has one more heading with the mod's name and version, and Config in the list of mods shows the key. In Java that button is off. Allowed by the pack owner (map, D161) | observed: original source; both pages opened in the game | Horizon | played:0342a42 Controls and Config | adapted |
| B24 | Something else than a name in quotes in `blocked_classes`, such as a number, is skipped and told in the log. In Java the game doesn't start. Allowed by the pack owner (map, D106) | observed: played in Java | `settings.rs` | rule:classes_are_read_and_wrong_ones_told played:0342a42 in the game: skipped, told in the log, and the next name in the list counts | adapted |
| B25 | A settings file that isn't saved as UTF-8 is passed over without a word, and the mod keeps the settings it had. Horizon does so for every mod. In Java the log warns, the old file is kept as a copy and a new one is written. Allowed by the pack owner (map, D106) | observed: played in both games | not changed | played:fbf1ec3 by fresh eyes | adapted |
| B26 | A settings file with a section in double brackets, and a setting of that section typed a second time elsewhere, becomes the usual one, and the log says it couldn't be read. In Java the game doesn't start. Allowed by the pack owner (map, D106) | observed: Java's own reader, played by itself; NeoForge's code catches nothing | `java_config.rs` | rule:a_file_that_stops_the_original_is_unreadable | adapted |
| B27 | The log also warns about a name in `blocked_classes` that is a real class but no pop-up. Java says nothing then. Allowed by the pack owner (map, D106) | observed: original source | `settings.rs` | rule:classes_are_read_and_wrong_ones_told | adapted |
| B28 | `nan` in place of a number stays, and the file is saved once. In Java it's saved again and again, until all five copies are that same file. Allowed by the pack owner (map, D106) | observed: played in both games by fresh eyes | `settings.rs` `judge`, `java_config.rs` `put_right` | played:fbf1ec3 by fresh eyes | adapted |
| B29 | A settings file with a mistake that can't be saved, because it's locked: ours uses the mended settings, Java keeps the ones from before. A folder with the name of the safety copy: ours mends the file without a copy and says so in the log, Java moves the folder. Horizon has no way to move one. Allowed by the pack owner (map, D106) | observed: played in both games by fresh eyes | `java_config.rs` `put_right`, `back_up` | played:fbf1ec3 by fresh eyes | adapted |

## Libraries

| Library | What the original uses it for | Decision and reason |
|---|---|---|
| Placebo | Named as needed. No code of it is used | Named as needed too, so that both packs are the same |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B6 to B13, B18 to B21 | One place for all pop-ups, or a say in where and how long. Horizon keeps them in seven | `Minecraft.toastManager` | not asked: the pack is private |
| B3, B5 | Who made a mod's pop-up, and with which class | `ToastAddEvent.getToast` | not asked |

## Speed and threads

Nothing was measured yet. All of it runs on the drawing thread, once in a frame. Without a pop-up it only looks at seven empty lists.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| The mixins and modules fit one Horizon build only | The build must be kept, or they are checked again on the next one |
| `hint.rs` is a changed copy of how Horizon draws a tutorial hint | What a later Horizon repairs there is missing in ours |
