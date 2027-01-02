# Port: Explorer's Compass

- Original: Explorer's Compass 26.1-3.3.0, NeoForge, Minecraft 26.1.2, https://modrinth.com/mod/explorers-compass
- Licence: CC BY-NC-SA 4.0 / CC BY-NC-SA 4.0 -> publishable with credit, not for money, under the same licence
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with changes to Horizon (see `horizon-mod.toml`)
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The item, its name and stack size, where it is in the creative tab | `ExplorersCompass`, `ExplorersCompassRegistry`, `ExplorersCompassItem` | B1, B2 |
| What the item remembers (10 components) | `ExplorersCompass`, `CompassState` | B3 |
| 2 recipes, and unlocking them in the recipe book | `data/explorerscompass` | B4 |
| 32 models and pictures, 11 translations | `assets/explorerscompass` | B5 |
| A tag file in a folder that Minecraft doesn't read | `data/minecraft/tags/items` | B6 |
| Using it, and using it while crouching | `ExplorersCompassItem.use`, `GuiWrapper` | B7, B8 |
| The four messages between player and server | `SearchPacket`, `SearchForNextPacket`, `TeleportPacket`, `SyncPacket` | B9 to B13 |
| Which structures there are, their group, dimensions, source and cost | `StructureUtils` | B14 to B18 |
| Starting a search, and searching for the next one | `ExplorersCompassItem.searchForStructure`, `searchForNextStructure` | B19, B20 |
| The search itself | `SearchWorkerManager`, `StructureSearchWorker`, `RandomSpreadSearchWorker`, `ConcentricRingsSearchWorker`, `GenericSearchWorker` | B21 to B27 |
| Spreading the search over the ticks | `WorldWorkerManager` | B28 |
| Found, not found, wear, and a broken compass | `ExplorersCompassItem.succeed`, `fail`, `isBroken` | B29 to B31 |
| Teleporting | `TeleportPacket`, `PlayerUtils` | B32, B33 |
| Settings | `ConfigHandler` | B34, B35, B49 |
| The needle | `ExplorersCompassAngle`, `ExplorersCompassAngleState` | B36 |
| The lines on the screen | `ExplorersCompassOverlay`, `OverlaySide`, `RenderUtils` | B37 |
| The window with the list | `ExplorersCompassScreen`, `StructureSearchList`, `StructureSearchEntry`, `TransparentButton`, `TransparentEditBox`, `sorting` | B38 to B42 |
| The hand doesn't move when only the search changes, and the bar under the item | `ExplorersCompassItem` | B43, B44 |
| Finding the held compass | `ItemUtils` | B45 |
| What every window of Minecraft does: standing still, the narrator, changing size | vanilla `Screen` | B46 to B48 |
| Loader start-up | `ExplorersCompassClient`, `accesstransformer.cfg` | not needed: Horizon's own calls do this |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | One item, one to a stack, that doesn't burn as fuel | observed: original source | `data/*/horizon/item` | | coded |
| B2 | It is the last item of the tab Tools & Utilities | observed: original source | `build_creative_mode_tab_contents` | | coded |
| B3 | It remembers the structure, the state, where it was found, radius, samples, whether coordinates show, whether it was a group, the places already found, and its wear | observed: original source | `src/compass.rs` | `rule:a_compass_keeps_what_it_is_told` | coded |
| B4 | Made from a compass, four cobwebs and four cracked stone bricks. With a compass it becomes a new one: search and wear are gone. Having the item unlocks the recipe | data: files as the original's; the unlocking has Minecraft 26.4's new name for `recipe` | `data/*/recipe`, `data/*/advancement` | | coded |
| B5 | Looks and translations | data: files identical to the original's, but for one more layer around the needle in `items/explorerscompass.json`, which Horizon needs | `assets`, and `item_model_update` in `src/lib.rs` | | coded |
| B6 | Its tag `minecraft:compasses` does nothing, because the file is in the folder `tags/items` that Minecraft no longer reads | observed: original source | `data/minecraft` | | coded |
| B7 | Using it opens the window at once with the list from last time, and the server sends the new list. A broken one does nothing. The hand doesn't swing | observed: original source | `use_item`, `src/screen.rs` | | coded |
| B8 | Using it while crouching stops the search and empties the compass, but not its wear | observed: original source | `use_item`, `Server::stop`, `Ui::empty` | `rule:a_new_search_stops_everybody_elses` | coded |
| B9 | Message `search`: starts a search with the held compass from where the player stands. A name without its first half gets `minecraft:`, and who sends one that can't be a name is thrown out | observed: original source | `Server::search`, `SearchFor` | `rule:a_name_gets_both_its_halves`, played:0342a42 17 structures searched on a server, same places as Java | done |
| B10 | Message `continue_search`: searches the next one | observed: original source | `Server::search` | played:0342a42 25 monuments in a row, same places as Java | done |
| B11 | Message `teleport` | observed: original source | `Server::teleport` | played:0342a42 landed at the same height and place as in Java | done |
| B12 | Message `sync`: may teleport, how many next searches, whether levels are free, and for every structure its dimensions, group and cost | observed: original source | `Server::tell` | | coded |
| B13 | A message with no compass in either hand does nothing | observed: original source | `carried::held` | | coded |
| B14 | The list has every structure but those of the blacklist (`*` and `?` allowed) and of the tag `c:hidden_from_locator_selection`, in the game's order | observed: original source | `Catalogue::allowed` | `rule:the_blacklist_and_the_hidden_ones_are_left_out` | coded |
| B15 | A structure's group is the first structure set that has it, or `explorerscompass:none` | observed: original source | `Catalogue::group_of` | `rule:a_group_is_the_first_set_that_has_the_structure` | coded |
| B16 | Its dimensions are those with a biome it can be in | observed: original source | `Catalogue::dimensions` | `rule:a_structure_is_in_every_dimension_with_one_of_its_biomes` | coded |
| B17 | What it costs: the default, or the setting for that structure, at most 3 | observed: original source | `Costs` | `rule:a_search_costs_what_the_first_fitting_setting_says`, played:0342a42 a price for one structure and the default, same levels taken as in Java | done |
| B18 | Names are translated, or made from the id. The source is Minecraft or the mod's name | observed: original source | `src/names.rs` | `rule:a_row_tells_what_the_original_tells` | coded |
| B19 | A new search forgets everything but the wear, and takes the levels, also when nothing can be found. Levels aren't taken in creative | observed: original source | `Server::search`, `Search::begin` | `rule:without_anything_to_search_it_fails_at_once` | coded |
| B20 | Searching the next one leaves out the places found before | observed: original source | `Search::begin` | `rule:a_spread_search_goes_in_squares_and_takes_the_first`, played:0342a42 25 monuments in a row, none twice | done |
| B21 | One worker for every way of placing that the wanted structures have, one after the other. The Overworld of a flat world only has the sets its settings name | observed: original source, vanilla: `ChunkGeneratorStructureState` | `Catalogue::placements` | `rule:placements_are_those_the_dimension_can_have` | coded |
| B22 | A spread structure is searched ring by ring around the player | observed: original source | `Search::step_random` | `rule:a_spread_structure_is_where_java_puts_it`, played:0342a42 14 spread structures, same places and samples as Java | done |
| B23 | A stronghold is searched among all its rings, and the nearest one wins. Also in a world with structures switched off, where none of them is there | observed: original source | `Search::step_rings` | `rule:rings_give_the_nearest_and_an_empty_list_never_ends`, played:0342a42 the stronghold, same place and samples as Java | done |
| B24 | Any other way of placing is searched chunk by chunk in a spiral | observed: original source | `Search::step_other` | `rule:anything_else_is_searched_in_a_spiral` | coded |
| B25 | A search ends at the largest radius or the largest number of samples | observed: original source | `Worker::has_work` | `rule:a_search_ends_at_the_radius_and_shows_it_in_steps` | coded |
| B26 | The compass shows the radius in steps of 250 blocks | observed: original source | `Worker::show_radius` | `rule:a_search_ends_at_the_radius_and_shows_it_in_steps` | coded |
| B27 | There is one search for the whole server: a new one, or crouching, stops everybody's, and their compass stays on Searching | observed: original source | `Search::begin`, `Search::stop` | `rule:a_new_search_stops_everybody_elses` | coded |
| B28 | A search works in what a tick has left of its 50 ms, and at least 10 ms | observed: original source | `Server::tick_ends` | `rule:the_search_gets_what_is_left_of_a_tick` | coded |
| B29 | Found: the place, the samples, the wear and the places found before are written to the compass | observed: original source | `Search::succeed`, `compass::change` | `rule:a_spread_search_goes_in_squares_and_takes_the_first` | coded |
| B30 | Not found: the radius and the samples are written | observed: original source | `Search::fail`, `compass::change` | `rule:without_anything_to_search_it_fails_at_once` | coded |
| B31 | A result reaches the compass also after it changed hands or slot by a key, or fell to the ground when its player died. When it was moved by the mouse, thrown away or given away, or its player opened the creative inventory or left the game, it stays on Searching | observed: original source, seen in the real Java game | `src/carried.rs`, `src/opened.rs` | `rule:a_compass_is_followed_and_lost` | coded |
| B32 | Teleporting: only an operator, or in a single-player world with commands. On the ground of that place, or at 256 | observed: original source | `Server::teleport`, `src/mixins/ground.rs` | `rule:a_player_lands_where_there_is_room_to_stand` | coded |
| B33 | Without permission nothing happens, and the server's log says so | observed: original source | `Server::teleport` | | coded |
| B34 | 9 settings in `explorerscompass-common.toml` | observed: original source | `src/settings.rs`, `src/config_file.rs` | `rule:the_default_files_hold_the_originals_defaults` | coded |
| B35 | 4 settings in `explorerscompass-client.toml`, for each player | observed: original source | `src/settings.rs` | `rule:values_are_corrected_as_neoforge_does` | coded |
| B36 | The needle has 32 directions, swings, and turns around when nothing is found | observed: original source | `src/needle.rs` | `rule:points_where_the_place_is` | coded |
| B37 | With a compass in a hand, lines on the screen say what it is doing, where the structure is and how far | observed: original source | `src/hud.rs` | `rule:it_tells_what_the_compass_knows` | coded |
| B38 | The window: a list, a search field and six buttons. A button that does nothing has grey words | observed: original source, seen in the real Java game | `src/list.rs`, `src/screen.rs` | `rule:tab_goes_round` | coded |
| B39 | A line of the list shows name, source, group, dimension and cost, and is grey when the player has too few levels | observed: original source | `draw_row` in `src/screen.rs` | `rule:a_row_without_the_levels_for_it_stays_grey` | coded |
| B40 | Five orders to sort in: name, source, dimension, levels, group | observed: original source | `Sort` in `src/list.rs` | `rule:searching_and_sorting` | coded |
| B41 | Typing filters by name, and by source after `@` | observed: original source | `Screen::filter` | `rule:searching_and_sorting` | coded |
| B42 | Clicking twice on a line searches it | observed: original source | `Screen::click` | `rule:a_click_picks_and_a_double_click_searches` | coded |
| B43 | The hand doesn't move when the compass changes but its state doesn't | observed: original source | `should_cause_reequip_animation` | | coded |
| B44 | With wear switched on, a bar under the item | observed: original source | `item_bar`, `compass::bar` | `rule:the_bar_is_the_originals` | coded |
| B45 | The compass in the main hand goes before the one in the other hand | observed: original source | `carried::held`, `compass_in_hand` | | coded |
| B46 | A single-player game stands still while the window is open | observed: original source, vanilla: `Screen` | `src/mixins/pausing.rs` | | coded |
| B47 | The narrator reads the window | observed: original source, vanilla: `Screen` | `src/spoken.rs`, `src/mixins/narrator.rs` | `rule:the_narrator_hears_what_can_be_used` | coded |
| B48 | When the game's window changes size while the list is open, the original's list goes away until the compass is used again. Ours stays and takes the new size, and shows everything again because the search box is emptied (D106) | observed: original source, seen in the real Java game | `Screen::resize` | `rule:the_list_stays_when_the_window_changes` | adapted |
| B49 | A true or false in quotes in a settings file is read as true or false, in capitals too. The original stops the game when it wants to know (D106) | observed: seen on a Java server with `displayCoordinates` | `switch` in `src/settings.rs` | `rule:a_switch_in_quotes_is_read` | adapted |
| B50 | A command that checks what the compass saved, such as `/execute if items` or `/clear` with `[explorerscompass:compass_state=2]`, says "Unknown item component". In Java it works. Horizon doesn't know a mod's data there. Allowed by the pack owner until Horizon can do it (D106) | observed: played in both games | none: Horizon's own code | none yet | adapted |
| B51 | A copy of a compass keeps its own list of the places it found. In Java copies made while the game runs share one list, so what one finds the others skip, until the world is opened again (D106) | observed: played in both games | `Places` in `src/compass.rs` | the twin run, `a copy of a compass` | adapted |
| B52 | When a command swaps a searching compass for nothing, the log has two lines more: that the compass is gone, and that the search was stopped. Horizon doesn't say that a command did it (D106) | observed: played in both games | `src/carried.rs` | none: only text in the log | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| Apache Commons `WordUtils.capitalize` | Names made from an id | A few lines of our own |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|

## Speed and threads

- The search runs at the end of a tick, on the server's own thread. It works for what
  the tick has left of its 50 ms and at least 10 ms, as the original does.
- With regions on, each part of the world looks after the compasses of its own players after its tick (`level_tick_post`). What the search
  has to say waits until then. A region can go on with its players while the server's tick ends, so what one asks in that moment is kept.
- Every lock is held for a moment only, never while the search works.
- Without a running search nothing looks at anything: one flag says so.
- The structures, their biomes and their groups are read once, when the server starts, and kept until it closes. A region couldn't read
  them: it doesn't see the files of the world's own data packs. The same goes for the structures that are hidden from the list, which are
  read again after `/reload`.
- The ground is asked from the terrain generator. Unlike Java, no chunk is made for it, only looked up. For a saved chunk the save is asked
  first, as in Java, because the generator also makes up what a data pack added later.
- In a world with structures switched off, a search for something in rings first makes the same terrain with structures, to know the places.
  That took 43 ms, once for each such search. In any other world it isn't done.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
