# Port: Get It Together, Drops!

- Original: Get It Together, Drops! 1.5.2 (the code of 1.5), NeoForge, https://modrinth.com/mod/get-it-together-drops
- Licence: MIT / MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native route (ten mixins, one shared module)
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| Setting `radius` | `GetItTogetherDropsConfig` | B1, B2, B11 |
| Setting `checkY` | `GetItTogetherDropsConfig` | B3, B11 |
| Settings screen | `NeoClientEntrypoint` | B12 |
| Item tags `ignored`, `do_not_combine` | `GetItTogetherDrops` | B5, B6 |
| The search and merge | `ItemEntityMixin`, `ItemEntityInvoker` | B1, B3, B4, B7, B8, B9, B10, B13 |
| English and German text | `lang/` | carried over |
| Icon | `icon.png` | carried over |
| Loader start-up and its settings event | `NeoEntrypoint`, `ModConfigEvent` | B2, B11 |
| Drops that look around | `mergeWithNeighbours` | B1 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | An item merges with others within `radius` blocks of its box | docs: Modrinth page; observed: original source, `ItemEntityMixin` | `merge.rs`, module `merging` | rule:radius_is_the_gap_between_the_items rule:many_items_merge_as_few_do played:0342a42 twin run of 0.1.4, the same as Java: two blocks apart and 14 more distances | done |
| B2 | `radius` defaults to 2.0, from 0.5 to 500 | observed: original source, `GetItTogetherDropsConfig` | `register_configs`, `config_loading` | rule:the_defaults_are_two_blocks_in_every_direction rule:a_radius_outside_the_range_moves_to_its_end played:0342a42 twin run of 0.1.4, the same as Java: defaults, 5 and 3.5 | done |
| B3 | `checkY`, on by default, uses `radius` up and down too; off, only the item's own height | observed: original source | `merge.rs` | rule:the_defaults_are_two_blocks_in_every_direction rule:check_y_adds_the_distance_above_and_below played:0342a42 twin run of 0.1.4, the same as Java: one lying two or three blocks higher, height off | done |
| B4 | Walls don't stop a merge | docs: Modrinth page | `merge.rs` compares boxes only | played:0342a42 twin run of 0.1.4, the same as Java: through a wall | done |
| B5 | Items in `do_not_combine` never merge. Tags come from the world's data packs | docs: Modrinth page; observed: original source | mixin `merge_limit`, module `merging` | rule:ignored_wins_over_do_not_combine rule:vanilla_merging_stops_for_every_item_the_mod_handles played:0342a42 twin run of 0.1.4, the same as Java: never-combine, from a data pack | done |
| B6 | Items in `ignored` merge as in vanilla, and that wins over `do_not_combine`. The original's lang file also names an `ignore` tag, which its code never reads | docs: Modrinth page; observed: original source | mixin `merge_limit`, module `merging` | rule:ignored_wins_over_do_not_combine played:0342a42 twin run of 0.1.4, the same as Java: ignored, close and far, and with both tags | done |
| B7 | The mod's search takes the place of vanilla's, and the merge itself stays vanilla: same item, components and owner, both fit in one stack, small into large, longer pickup delay, younger age, excess over 64 handed back | observed: original source (calls `isMergable`, `tryToMerge`); vanilla: `ItemEntity` | `merge.rs` | rule:vanilla_merging_stops_for_every_item_the_mod_handles rule:the_smaller_stack_joins_the_larger_and_only_when_both_fit rule:the_merged_stack_keeps_the_longer_delay_and_the_younger_age rule:full_expired_endless_and_unpickable_items_stay_apart rule:stacks_over_64_give_the_excess_back played:0342a42 twin run of 0.1.4, the same as Java: names, stack sizes, delay and age | done |
| B8 | Neighbours are tried in the level's order: by 16-block section, then by when each entered it. One whose turn is still to come counts where it was before the tick | observed: original source (`getEntitiesOfClass`) | module `merging`, `Items::order` | rule:neighbours_are_tried_in_the_levels_order rule:random_ticks_match_java played:0342a42 twin run of 0.1.4, the same as Java: crowded piles of 30 to 60 random drops | done |
| B9 | Drops join just after all of them have moved, in Java while each one moves. Only a drop picked up or destroyed in that very tick shows it. An item searches every 2 ticks while it changes block and every 40 at rest, with the others placed and aged as they were at its turn. Allowed by the pack owner (map, D106) | vanilla: `ItemEntity.tick` | mixin `after_tick` | rule:resting_items_search_every_40_ticks_and_moving_ones_every_2 rule:a_later_item_is_found_where_it_was_before_its_turn rule:random_ticks_match_java played:0342a42 twin run of 0.1.4, the same as Java: falling past each other, sliding on ice, crowded piles | adapted |
| B10 | A teleported item (portal, End gateway, `/tp`) searches at once, even one that is endless or that nobody can pick up, and passes that on. What rides or carries it too. Also with `radius = 0.5` and `checkY = false`, where the mod otherwise does what the game does | vanilla: `ItemEntity.teleport`; observed: original source replaces the inner check | mixins `arriving`, `tree_arriving`, `arrived`, `arrived_by_command`, `after_teleport` | rule:a_teleported_item_merges_even_when_endless rule:random_teleports_match_java rule:vanilla_merging_stops_for_every_item_the_mod_handles played:fbf1ec3 twin run of 0.12, the same as Java: the three situations "normal settings, …, moved next to a match", with regions on and off played:0342a42 twin run of 0.1.4, the same as Java: commands and all three portals; of 0.7: riding an armour stand that is sent along | done |
| B11 | Settings are in `config/getittogetherdrops-server.toml`, with a copy per world in `serverconfig/` winning. Saving applies at once. A wrong file is put right as NeoForge does, in the file that is in use, with a back-up | docs: Modrinth page; observed: original source; played: 0.1.1 for the file's place | `config_loading`, `config_reloading`, `config_file.rs`, mixin `which_world` | rule:the_settings_file_is_read_while_the_game_starts rule:writing_changes_only_what_changed rule:unusable_values_become_the_defaults played:0342a42 twin run of 0.7, the same as Java: settings changed while playing; 51 wrongly written files end the same as in Java, and a world's own copy | done |
| B12 | The settings page has a slider in steps of 0.1 for the radius. Java has a box to type a number in. Horizon has no such box. The page writes only what was changed, to the file in use. Horizon tells only mods that every player needs about a change, so the server looks once a second. Allowed by the pack owner (map, D106) | observed: original source | `register`, `server_tick`, `page.rs` | rule:the_page_changes_only_what_the_player_changed played:0342a42 the real game with 0.8: slider and switch moved, the shared file changed, and with a world's own copy only that one | adapted |
| B13 | A drop in its very last moment can still be saved by a newer one beside it. In about 1 of 5,000 random crowded piles ours loses it where Java saves it. Its search runs just before the tick, not in the middle. Allowed by the pack owner (map, D106) | vanilla: `ItemEntity.tick` searches before it removes | mixin `before_tick` | rule:an_item_on_its_last_tick_is_saved_by_a_younger_one rule:random_last_ticks_lose_next_to_nothing_more_than_java played:0342a42 twin run of 0.1.4, the same as Java: saved on its very last tick | adapted |
| B14 | With `[regions]` on, drops held by two different regions don't join. Regions are chunks apart, so only a very large radius shows it. One teleported into another player's region searches there within a few ticks of arriving. Allowed by the pack owner (map, D106) | docs: Horizon's `docs/hosting.md`, `[regions]` | mixin `taken_in` | played:0342a42 `tools/drops-regions/travel.py`: merged within 0.1 seconds, also never-despawning and no-pickup items; 0.1.3 fails it | adapted |
| B15 | `checkY` written in quotes counts: "true" is on and "false" is off. In Java the game stops while it starts, and a change while playing is ignored. Any other word becomes the default, as in Java. Allowed by the pack owner (map, D107) | observed: Java stops with a ClassCastException | `settings.rs` (`switch`) | rule:the_settings_file_is_read_while_the_game_starts rule:unusable_values_become_the_defaults | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| toml_edit 0.25 | Reads and rewrites the settings file without losing its comments | A registry crate: a native mod may use one |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B1, B3, B5 | A hook to look for merges farther away. The hook `item_entity_merge` of `fbf1ec3` only asks before two drops merge that Horizon itself chose | none; the original uses a mixin too | not asked: the pack is private |
| B9 | Horizon's own merge function can't take a mixin (generic, and outside the game crate), nor can the item tick (it declares a macro), so the mod's search runs after the item tick | | not asked |
| B11 | A way to write a world's own copy of the settings file | NeoForge writes it | not asked: the mod writes the file itself |
| B12 | A number box on the settings page | NeoForge's `ConfigurationScreen` | not asked |

## Speed and threads

`cargo run --release` in `tools/speed-getittogetherdrops` times the merge step. On a 4-core cloud machine, radius 2, stacks that can't merge:

| Drops | Average tick | Worst tick |
|---|---|---|
| 1,000 over 60x60 | 0.05 ms | 0.06 ms |
| 5,000 over 150x150 | 0.25 ms | 0.29 ms |
| 20,000 over 300x300 | 1.3 ms | 1.5 ms |
| 5,000 dropped at once | 0.06 ms | 2.3 ms |
| 20,000 dropped at once | 0.33 ms | 12.9 ms |
| 5,000 in a 16x16 pile | 1.3 ms | 1.7 ms |
| 20,000 in a 16x16 pile | 25 ms | 27 ms |

A tick has 50 ms. This leaves out copying the drops in and out of the game, which only happens on ticks when one searches.

Each region works on its own drops, and the settings are the only thing regions share. The mod listens to no hook that
keeps Horizon on one thread. Run on 0.1.4 with the clock running: four players in four regions with 2,000 drops, and 4,000
more while regions joined and split twelve times, with nothing lost, doubled or left unmerged.

The independent check of 0.1.4 played 54 situations of the twin run with the clock running, four players and four regions:
all 54 end as in Java, with `[regions]` and with `parallel_tick` on. A frozen twin run says nothing about threads, because
Horizon goes back to one thread while the game is frozen. Not tried: an item whose new region takes over 20 ticks to take it
in. By the code it then behaves as 0.1.3 did.

In a real server, 5,000 drops placed in the same tick over 150x150 blocks. Worst tick in ms, less the 88 ms the console adds
to each reading. Java's numbers are from the independent check, on a machine of the same size.

| Radius | Drops | Java original | 0.1.3 | 0.1.4 |
|---|---|---|---|---|
| 2 | singles | 56 to 58 | 4 to 55 | 8 to 24 |
| 2 | nearly full stacks | 49 to 53 | 4 to 8 | 8 |
| 50 | singles | 130 to 138 | 245 to 264 | 8 to 44 |
| 50 | nearly full stacks | 772 to 841 | 229 to 235 | 55 to 56 |
| 500 | singles | 728 to 840 | 1,789 to 1,832 | 8 to 24 |
| 500 | nearly full stacks | 2,329 to 2,397 | 649 to 680 | 54 to 57 |

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| One set of settings per game process | Two worlds open in one process would share the last one read |
