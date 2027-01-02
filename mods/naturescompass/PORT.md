# Port: Nature's Compass

- Original: Nature's Compass 26.1-3.3.0-neoforge, NeoForge, https://www.curseforge.com/minecraft/mc-mods/natures-compass
- Licence: CC BY-NC-SA 4.0 / CC BY-NC-SA 4.0 -> publishable with credit, under the same licence, and never to earn money (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with five changes to the game itself
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The item, its place in the creative inventory | `NaturesCompassItem`, `NaturesCompass` | B1, B2 |
| Using it | `NaturesCompassItem.use` | B3, B4, B5 |
| What it remembers | `NaturesCompass` (the nine component types), `ItemUtils` | B6 |
| Wear and its bar | `NaturesCompassItem.isBarVisible`, `getBarWidth`, `getBarColor`, `isBroken` | B7 |
| The search | `BiomeSearchWorker`, `WorldWorkerManager` | B8 to B14 |
| Levels it costs | `SearchPacket`, `BiomeUtils.getXpLevels...` | B15 |
| Teleporting | `TeleportPacket`, `PlayerUtils`, `NaturesCompass` (permission) | B16, B17 |
| Which biomes there are, and what is told about them | `BiomeUtils`, `SyncPacket` | B18 to B21 |
| The list on screen | `NaturesCompassScreen`, `BiomeSearchList`, `BiomeSearchEntry`, `TransparentButton`, `TransparentTextField`, `sorting/*` | B22 to B29 |
| The lines on screen | `NaturesCompassOverlay`, `RenderUtils`, `OverlaySide` | B30, B31 |
| The needle | `NaturesCompassAngle`, `NaturesCompassAngleState` | B32, B33 |
| Settings | `ConfigHandler` | B34, B41 |
| Recipes, their unlocking and the tag | `data/` | B35, B36 |
| Pictures, models, 21 translations | `assets/naturescompass` | B37 |
| What the game does for every screen | Minecraft's `Screen` | B38, B39 |
| The hand that stays still | `NaturesCompassItem.shouldCauseReequipAnimation` | B40 |
| Loader start-up, registration of the packets | `NaturesCompass`, `NaturesCompassClient`, `client/ClientHandler` | not needed: Horizon's own calls do this |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | One item, `naturescompass:naturescompass`, one to a stack | observed: original source | `data/*/horizon/item` |  | coded |
| B2 | Last in the creative tab Tools & Utilities | observed: original source | `lib.rs`, `build_creative_mode_tab_contents` |  | coded |
| B3 | Using it standing opens the list, with the biomes this game was last told about, while the server sends the newest ones. The compass in the main hand counts first, then the other hand | observed: original source | `lib.rs`, `use_item`; `screen.rs`; `hunt.rs`, `news` |  | coded |
| B4 | Using it crouching stops the search and makes the compass empty again | observed: original source | `lib.rs`, `use_item`; `hunt.rs`, `empty` |  | coded |
| B5 | A broken compass does nothing when used | observed: original source | `lib.rs`, `use_item` |  | coded |
| B6 | Nine things are kept in the item under the original's names: `biome_id`, `compass_state`, `found_x`, `found_z`, `search_radius`, `samples`, `display_coords`, `prev_pos`, `damage` | observed: original source | `parts.rs`, `component_types` |  | coded |
| B7 | With `compassDurability` above 0, each biome found wears it by one, in creative too. A bar shows it as on tools. It never disappears | observed: original source | `parts.rs`, `item_bar` | rule:the_bar_is_the_originals | coded |
| B8 | A search looks at points in a square spiral, `sampleSpaceModifier` x 4 blocks apart, first north, clockwise, until `radiusModifier` x 4 blocks or `maxSamples` points | observed: original source | `search.rs` | rule:it_goes_round_in_a_spiral | coded |
| B9 | At each point it looks at the player's height and then every 64 blocks up and down, and the first match in that order counts | observed: original source | `search.rs` | rule:heights_go_out_from_where_you_stand, rule:the_first_one_counts_at_any_height | coded |
| B10 | All searches together get what a tick has left of its 50 ms, 10 ms at least, one step each in turn | observed: original source | `turns.rs` | rule:each_gets_its_turn, rule:a_slow_tick_still_leaves_some_time | coded |
| B11 | The radius on the compass grows by 500 at a time. When nothing is found it is rounded down to 500 | observed: original source | `search.rs` | rule:it_tells_how_far_it_is_and_gives_up | coded |
| B12 | Search for Next skips the places found before, and what is joined to them by the same biome, up to `maxNextSearches` places | observed: original source | `search.rs` | rule:the_next_one_is_another_forest | coded |
| B13 | One compass of the whole server searches at a time: a new search, or crouching, stops the one before, of any player, whose compass goes on saying Searching (the pack owner, December 28, 2026: keep it) | observed: original source, played in Java with two players | `hunt.rs`, `stop` |  | coded |
| B14 | The result goes into the very compass that was used, also when it was put in another place with a number key or in the other hand. Moved with the mouse, thrown or put away it is a new one to the game: the search then ends without it, that compass goes on saying Searching, and the log says so. The same for who opens the creative inventory, or leaves the game and comes back, but what was on their pointer falls and stays the same item (the pack owner, December 28, 2026: keep it) | observed: original source, played in Java with two players | `carried.rs`, `hunt.rs`, `opened.rs` | rule:a_changed_slot_goes_back_once, rule:only_some_clicks_take_the_item_itself_along, rule:a_compass_is_followed_and_lost, rule:who_leaves_takes_the_compass_out_of_reach, rule:a_new_search_silences_what_the_one_before_had_to_say, rule:a_menus_slots_are_the_players_own | coded |
| B15 | A search costs 0 to 3 levels (`defaultXpLevels`, `perBiomeXpLevels`), not in creative. The button is off without enough levels. The server doesn't look whether the player has them | observed: original source | `biomes.rs`, `hunt.rs` | rule:levels_per_biome, rule:a_row_without_the_levels_for_it_stays_grey | coded |
| B16 | Teleport, when `allowTeleport` is on and the player may: a singleplayer world with commands, an operator, or the permission `naturescompass.teleport` | observed: original source | `teleport.rs`, `mixins/ground.rs` |  | coded |
| B17 | It lands at the first free place, looking up and down from sea level at once, up first, else at height 256. It gets the player off what they ride and stops a fall | observed: original source | `teleport.rs` | rule:a_player_lands_where_there_is_room_to_stand | coded |
| B18 | The list holds every biome of the game but those in `biomeBlacklist` (`*` and `?` allowed) | observed: original source | `biomes.rs` | rule:stars_and_question_marks_in_the_settings | coded |
| B19 | Biomes with the tag `c:hidden_from_locator_selection` aren't in the list | observed: original source | `hunt.rs`, `tags` |  | coded |
| B20 | For each biome the server tells which dimensions can have it, also ones nobody has been to | observed: original source | `ground.rs`, `mixins/ground.rs` |  | coded |
| B21 | For each biome the list tells its tags (`is_...`), its mod, its dimensions, rainfall and temperature. The shared tags are NeoForge's own, which Horizon doesn't have | observed: original source, data: NeoForge | `biomes.rs`, `data/c/tags/worldgen/biome` | rule:a_row_tells_what_the_original_tells | coded |
| B22 | See-through screen with a title, six buttons, a search box and rows of 50 by 270. When the window changes size, the list stays with its picked row | observed: original source, seen in the Java game | `list.rs`, `screen.rs` | rule:the_list_gets_its_size_from_the_first_frame, rule:the_found_biome_is_picked_and_can_be_searched_further, rule:shades_are_the_originals | coded |
| B23 | Each row: name, the value it is sorted by, tags, source, and at the right the levels it costs | observed: original source | `biomes.rs`, `screen.rs` | rule:a_row_tells_what_the_original_tells, rule:a_line_that_is_too_long_is_cut | coded |
| B24 | Sort By goes round: name, source, tags, dimension, levels, rainfall, temperature | observed: original source | `list.rs` | rule:searching_and_sorting | coded |
| B25 | The box looks in the names, with `$` in the tags and with `@` in the sources | observed: original source | `list.rs` | rule:searching_and_sorting | coded |
| B26 | A click picks a row and a double click searches. Rows that cost too much are grey and can't be picked | observed: original source | `list.rs` | rule:a_click_picks_and_a_double_click_searches, rule:a_row_without_the_levels_for_it_stays_grey | coded |
| B27 | Search for Next and Teleport show only on a compass that found something, and work only with that biome picked | observed: original source | `list.rs` | rule:the_found_biome_is_picked_and_can_be_searched_further | coded |
| B28 | The list scrolls with the wheel wherever the mouse is, and with its bar | observed: original source | `list.rs` | rule:scrolling | coded |
| B29 | Keyboard: arrows and Tab as in the game's own lists, typing in the box. Opened with the keyboard used last, the first button is picked | observed: original source, vanilla: `ObjectSelectionList` | `list.rs` | rule:tab_goes_round, rule:arrows_go_through_the_rows_and_out | coded |
| B30 | With the compass in a hand, lines at the top left: status, biome, coordinates and distance, or radius and samples | observed: original source | `hud.rs` | rule:distance_is_cut_off | coded |
| B31 | Those lines hide with F1, F3 and open screens, but not with chat (`displayWithChatOpen`). `overlaySide` and `overlayLineOffset` move them | observed: original source | `lib.rs`, `gui_layer_draw` |  | coded |
| B32 | The needle points to the place found, else to where the player respawns, with the game's own wobble. All compasses share one wobble | observed: original source | `needle.rs`, `lib.rs`, `item_model_update` | rule:points_where_the_place_is, rule:your_own_settles_after_wobbling, rule:random_numbers_come_in_javas_order | coded |
| B33 | It spins in another dimension, on the ground, in an item frame and in anything else that isn't alive | observed: original source | `needle.rs` | rule:spins_where_it_has_nothing_to_point_to, rule:only_the_living_carry_it | coded |
| B34 | 14 settings in `naturescompass-common.toml` and `naturescompass-client.toml`, with the original's words | observed: original source | `settings.rs`, `config_file.rs` | rule:the_default_files_hold_the_originals_defaults, rule:values_are_corrected_as_neoforge_does, rule:what_the_original_cannot_use_stays_and_cannot_be_used, rule:the_settings_files_are_read_while_the_game_starts | coded |
| B35 | Two recipes, one that makes it and one that makes a new one from an old one and a compass, and when the recipe book learns them | data: the original's files | `data/naturescompass` |  | coded |
| B36 | The original means to be in the tag `minecraft:compasses`, but its folder has the wrong name (`tags/items`), so in Java it isn't | data: the original's files | left out: the file does nothing in either game |  | coded |
| B37 | 32 pictures and models, 21 translations | data: the original's files | `assets` |  | coded |
| B38 | A single-player game stands still behind the list, and the server still answers it | vanilla: `Screen.isPauseScreen` | `mixins/pausing.rs` |  | coded |
| B39 | The narrator reads the title, the buttons, the search box and the rows, as in any list of the game | vanilla: `Screen.updateNarrationState` | `spoken.rs`, `mixins/narrated.rs`, `mixins/narrating.rs` | rule:the_narrator_hears_what_can_be_used, rule:nothing_is_made_when_nobody_listens | coded |
| B40 | The hand stays still when the compass changes but its state doesn't | observed: original source | `lib.rs`, `should_cause_reequip_animation` |  | coded |
| B41 | "true" and "false" in quotes in the settings files count as true and false. In Java the file is taken for right too, and then the game or the server stops when the setting is needed. Allowed by the pack owner (map, D107) | observed: original source. Not played in Java for this mod | `settings.rs`, `switch` | rule:a_switch_in_quotes_counts | adapted |
| B42 | When the window changes size, the list takes the new size. In Java it keeps its old size until the compass is used again. Allowed by the pack owner (map, D106) | observed: original source, seen in the Java game | `list.rs`, `resize` | rule:the_list_takes_the_windows_new_size | adapted |
| B43 | A Search for Next whose last place has the biome, but is joined to one found before or lies just past the radius, says Not Found. In Java the compass goes on saying Searching for ever. Allowed by the pack owner (map, D106) | observed: original source. Both ways played in Java | `search.rs`, `fail_if_over` | rule:a_joined_last_place_says_not_found | adapted |
| B44 | A command that checks what the compass saved, such as `/execute if items` or `/clear` with `[naturescompass:compass_state=2]`, says "Unknown item component". In Java it works. Horizon doesn't know a mod's data there. Allowed by the pack owner until Horizon fixes it (map, D106) | observed: played in both games | none: Horizon's own code | none yet | adapted |
| B45 | Each copy of a compass remembers its own found places. In Java copies share one list until the world is opened again, so a Search for Next with one also counts for the others. Allowed by the pack owner (map, D106) | observed: original source, played in both games by the independent check | `parts.rs`, `change` | none: `try_copies.py` in the project's files, `reviews/naturescompass-0.1` | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| NeoForge's shared biome tags | Which biomes are hot, wet, a forest and so on. The list shows them | Horizon has NeoForge's shared tags for items and blocks only, so the files come with the mod: `data/c`, from NeoForge 26.4.1.7-beta, LGPL 2.1 |
| toml_edit 0.25 | In our own code: writes a corrected settings file without touching the rest of it | From the Rust registry, the same as our other mods |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B8, B9, B20 | Which biome comes at a place nobody has been to, and which ones a dimension can have | `BiomeSource.getNoiseBiome`, `possibleBiomes` | not asked: the pack is private. `mixins/ground.rs` answers it |
| B16 | Whether a world allows commands, and whether a player is an operator | `WorldData.isAllowCommands`, `PlayerList.isOp` | not asked. The same change answers it |
| B32 | Who holds the item, for the number that picks its picture | `RangeSelectItemModelProperty.get` | not asked. Worked out a step earlier, in `item_model_update` |
| B38 | A mod's screen that makes the game stand still | `Screen.isPauseScreen` | not asked. `mixins/pausing.rs` does it |
| B39 | Telling the narrator what is on a mod's screen | `Screen.updateNarrationState` | not asked. `mixins/narrated.rs` and `narrating.rs` do it |

## Speed and threads

- Nothing of ours was measured yet. In the original a whole search of 24,532 points took 2.4 to 3.9 seconds on a quiet server and
  about 15 on a very busy one, and the server kept 17.0 of its 18.9 ticks a second. Two at once gave 16.8.
- The searches run at the end of a tick, with what is left of its 50 ms and at least 10, as in the original.
- All searches, and what their compasses still have to hear, sit behind locks that are held for a moment. When nobody searches, one
  number is read instead.
- With regions on, a compass gets its news in its own player's turn (`level_tick_post`).
- The list, the needle and the lines on screen live in the player's own game only.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the five changes checked again on the next one |
| Nothing has run in the game yet | Tests of single rules can't show whether the game calls them |
