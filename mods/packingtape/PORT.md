# Port: Packing Tape

- Original: Packing Tape 0.22.2, NeoForge, https://www.curseforge.com/minecraft/mc-mods/packing-tape
- Licence: BSD-3-Clause -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with thirteen mixins: players far apart, the world's own settings file, what Horizon keeps apart from a block (two), `/loot`, what a command puts in a package, and how long a used roll lasts (seven)
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The tape and the package: items, block, names | `PackingTapeMod` | B1, B2 |
| Creative tab | `PackingTapeMod.addItemsToTabs` | B3 |
| Recipe, and what unlocks it | `data/packingtape/recipe`, `advancement` | B4 |
| Models, pictures, three languages | `assets/packingtape` | B5 |
| Packing something | `TapeItem.useOn` | B6 to B13 |
| Which blocks can't be packed | `ConfigValues.isBlockEntityBlocked`, ten tag files for blocks and seven for block entities | B10 |
| Paper and wear | `TapeItem.hasPaper`, `usePaper`, `consumeRoll`, `getMaxDamage`, `getMaxStackSize` | B7, B14 to B17, B35 to B37 |
| Unpacking | `PackagedBlock.use`, `setTileEntityNBT`, `findFacingProperty` | B18 to B24 |
| Placing a package | `PackagedBlock.setPlacedBy` | B25 |
| Breaking a package | `playerWillDestroy`, `data/packingtape/loot_table` | B26, B27 |
| Picking a package | `PackagedBlock.getCloneItemStack` | B28 |
| What a package saves | `PackagedBlockEntity`, `ContainedBlockData` | B29, B30 |
| The text on a package | `PackagedBlock.appendHoverText` | B31 |
| Settings | `ConfigValues.ServerConfig` | B32, B34 |
| `unpacking`, a block state nothing ever switches on | `PackagedBlock.canBeReplaced` | B33 |
| Data generators, `package-info` | `PackingTapeMod.DataGen` | not needed: only what they made is in the mod |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | Two items, 16 to a stack: Packing Tape, Packaged Block | observed: original source (`PackingTapeMod`) | `data/packingtape/horizon` | played:0342a42 both games: stacks of 16 tapes, both names in the answers of commands and 16 packages | done |
| B2 | The package is a block with hardness 0.5 and resistance 0.5, wood sounds, the wool map colour, no tool needed | observed: original source (`PACKAGED_BLOCK`) | `data/packingtape/horizon`, nine tags in `data/minecraft/tags/block` | rule:a_package_is_solid played:0342a42 dug by hand in the same time, and gone by TNT in both games. The sounds and the map colour were not looked at | done |
| B3 | The tape is in the tab Tools & Utilities. The package isn't, but the creative search finds it | observed: original source (`addItemsToTabs`) | `edit_creative_mode_tab_contents` | host:the_tape_is_in_its_tab_and_the_package_only_in_the_search | done |
| B4 | One slime ball, one string (any in the tags `c:slime_balls` and `c:strings`) and one paper make one tape, in any order. Having a slime ball unlocks it | data: `recipe/tape.json`, `advancement/recipes/tools/tape.json` | `data/packingtape/recipe`, `advancement` | played:0342a42 both games: crafted in two orders by a crafter, nothing without the string; a slime ball unlocks it | done |
| B5 | Looks and translations: English, German, Mexican Spanish | data: files identical to the original's | `assets` | rule:every_text_exists played:fbf1ec3 both items and the block look the same in both real windows. The German names too. Spanish was not looked at on a screen | done |
| B6 | Using tape on a block that keeps something (a block entity) turns it into a package that holds the block, its state and everything in it. Nothing falls out. On any other block nothing happens. Who has the block open sees it close. A block with a use of its own, such as a chest, is used first, so the player has to sneak | observed: original source (`TapeItem.useOn`) | `ItemPart::use_on`, `game.rs` (`use_tape`), `rules.rs` (`pack`), `apart.rs` with the mixins `apart_packed`, `apart_unpacked` | rule:packing_and_opening_gives_the_same_block played:0342a42 barrel, chest, furnace with a name, decorated pot and 50 more kinds of blocks, sneaking and not, a hopper with how long it still waits, and a chest that another player has open with something on the mouse | done |
| B7 | Without paper, and not in creative: the text "requires paper" above the hotbar and nothing else, on every block that keeps something, also one that can't be packed | observed: original source (`TapeItem.useOn`) | `ItemPart::use_on` | played:0342a42 both games send the same text for a barrel and for a spawner, and none for stone. A bed keeps nothing any more in 26.4.1, so there it says nothing, where the original on 26.1.2 says that it needs paper. Read, not tried | done |
| B8 | Half of a double chest is packed as a single one. The other half becomes single by the game's own rule | observed: original source; vanilla: `ChestBlock.updateShape` | `rules.rs` (`pack`) | rule:half_a_double_chest_is_packed_as_a_single_one played:0342a42 both halves, the same as Java | done |
| B9 | More than 1,000,000 bytes, counted as Minecraft counts what it keeps in memory: a red text with both numbers, and nothing is packed | observed: original source; vanilla: `CompoundTag.sizeInBytes` | `contents.rs` (`size`), `rules.rs` (`pack`) | rule:sizes_are_what_java_counts rule:the_size_counts_up_to_the_limit played:0342a42 a barrel full of books: both games say 3414089 of 1000000, in red. Seven more kinds of contents give the same number | done |
| B10 | What can't be packed: first the block's whitelist, then its blacklist, then the block entity's whitelist, then those whose data only operators may set, then its blacklist. With one of these the use does nothing, and costs nothing | observed: original source (`isBlockEntityBlocked`); data: 17 tag files | `rules.rs` (`is_refused`), `data/packingtape/tags` | rule:the_lists_say_what_can_be_packed rule:a_block_that_is_gone_from_the_game_does_not_break_a_list played:0342a42 55 kinds of blocks, each allowed or refused as in Java. The whitelists are empty and were only tried in the rule test | done |
| B11 | A loot chest nobody opened keeps its table and seed, and isn't rolled by packing | observed: original source (`saveWithoutMetadata`); vanilla: `RandomizableContainer.trySaveLootTable` | `rules.rs` (`pack`) | played:0342a42 a chest with a table and a seed, packed and opened: both still there | done |
| B12 | Packing doesn't remember which way the player looked: a package made with tape and unpacked on the spot stands as before | observed: original source (`setContents`) | `rules.rs` (`pack`) | rule:packing_and_opening_gives_the_same_block played:0342a42 a barrel and a chest | done |
| B13 | In creative no paper and no tape are used | observed: original source (`instabuild`) | `game.rs` (`use_tape`) | played:0342a42 one tape stays one, without paper | done |
| B14 | Each use takes one paper. **Different, as decided (map, D106):** with paper in the off hand the original takes one there **and** one more from the first paper in the inventory, slots 0 to 42 in order, where the off hand is slot 40. Ours stops after the off hand | observed: original source (`usePaper`), and seen in Java: 4 and 4 papers become 3 and 3, and 3 in the off hand alone become 1; a mistake in the original | `rules.rs` (`use_paper`) | rule:a_use_takes_one_paper_and_the_off_hand_goes_first played:0342a42 4 and 4 papers become 3 in the off hand and 4 in the inventory; 3 in the off hand alone become 2; without any in the off hand one goes, as in Java | adapted |
| B15 | A roll lasts 8 uses. Each adds 1 damage; at 8 it's gone, without a sound | observed: original source (`consumeRoll`) | `rules.rs` (`after_use`), `game.rs` (`worn`) | rule:a_roll_lasts_as_often_as_the_setting_says played:0342a42 eight uses, the ninth does nothing | done |
| B16 | Using one of a stack takes one off, and the used one goes back into the inventory, or on the ground when it's full | observed: original source (`placeItemBackInInventory`) | `game.rs` (`use_tape`) | played:0342a42 one of three goes to a free place; with a full inventory it falls on the ground | done |
| B17 | A used roll doesn't stack. Its bar and its end follow the setting as it is now, not as it was when it was first used | observed: original source (`getMaxStackSize`, `getMaxDamage`) | `game.rs` (`worn`), `item_bar` | rule:the_bar_goes_from_green_to_red played:0342a42 used rolls stay apart and work the same; two of them join into one with the same wear as in Java. **Different, as decided (map, D106):** ours also carries `minecraft:max_stack_size: 1`, because Horizon refuses wear on a thing that can stack. And a roll that got only `damage` from a command stacks in ours. played:fbf1ec3 the bar at each wear is the same in both real windows | adapted |
| B18 | Using a package, with any item or none, turns it back into the block with everything in it | observed: original source (`PackagedBlock.use`) | `BlockPart::use_item_on`, `use_item_on_block` | rule:packing_and_opening_gives_the_same_block played:0342a42 with an empty hand, with stone in the hand, and with stone in the off hand: no stone is placed | done |
| B19 | The block turns to face the player who placed the package: in any of six directions if it can, else in four. That's for a property called `facing` or `rotation` that holds directions | observed: original source (`findFacingProperty`, `use`) | `rules.rs` (`unpack`, `facing_property`) | rule:what_was_packed_turns_to_the_player played:0342a42 a furnace placed while looking five ways | done |
| B20 | A chest joins a single chest of the same kind and direction beside it: clockwise of its front first, then the other side. Not when the player sneaks | observed: original source (`use`) | `rules.rs` (`beside`) | rule:a_chest_joins_the_one_beside_it played:0342a42 ten situations, 60 answers the same | done |
| B21 | Of what the block has at once and what was packed, the packed one wins, key by key. The rest stays | observed: original source (`setTileEntityNBT`); vanilla: `CompoundTag.merge` | `Level::fill`, `apart::merge` | rule:what_was_packed_wins_key_by_key played:0342a42 furnace, barrel, chest and pot | done |
| B22 | A block whose data only operators may set comes back empty for others, unless it's on the whitelist | observed: original source (`setTileEntityNBT`) | `rules.rs` (`unpack`) | rule:a_block_for_operators_comes_back_empty. Such a package can only be made by a command. played:0342a42 a lectern with a book comes back without it in both games | done |
| B23 | A package without anything in it disappears when used, with a line in the log. The angry villager cloud never shows in the original either: it is asked for on the server only | observed: original source (`displayBlockMissingError`); vanilla: `ServerLevel` doesn't override `addParticle` | `rules.rs` (`unpack`) | rule:an_empty_package_disappears played:0342a42 an empty one is gone in both games | done |
| B24 | Unpacking tells the neighbours and the players' games, drops nothing, and leaves out what a block does when it takes another's place | observed: original source (flags 3, 256 and 32) | `Level::unwrap` | played:0342a42 nothing falls out, and the other half of a chest follows. A comparator beside a barrel and a hopper beneath it do the same in both games, tick by tick | done |
| B25 | Placing a package without sneaking keeps the direction opposite to where the player looks, one of six and one of four. Sneaking keeps what the package had | observed: original source (`setPlacedBy`) | `ItemPart::on_block_placed_by`, `rules.rs` (`nearest`) | rule:a_look_has_one_nearest_direction played:0342a42 five ways of looking, not sneaking | done |
| B26 | Broken in survival, the package drops itself with what it holds, its directions and its own name. An explosion may destroy it, by the usual chance | data: `loot_table/blocks/packaged_block.json` | `data/packingtape/loot_table`, `block_entity_collect_components`, `contents.rs` (`dropped`), `block_drops`, mixin `looted` | host:an_item_keeps_a_package rule:a_broken_package_keeps_its_name played:0342a42 dug, broken by a command, blown up, and with `/loot`: the contents and its own name are there. A piston and water do nothing to it, in both games | done |
| B27 | Broken in creative, a package with something in it drops too, at the block's corner, without its own name. An empty one doesn't | observed: original source (`playerWillDestroy`) | `BlockPart::on_destroyed_by_player` | played:0342a42 broken nine times in creative: it drops at once with what it holds | done |
| B28 | Picking a package in creative gives tape. With Ctrl it gives the package with what it holds | observed: original source (`getCloneItemStack`); vanilla: `ServerGamePacketListenerImpl.handlePickItemFromBlock` | `BlockPart::clone_item_stack` | played:0342a42 with and without Ctrl | done |
| B29 | Saved in the world: `Block`, `BlockEntity`, `PreferredDirection`, `PreferredHorizontal`. If one of the first two is missing, the rest isn't read. A package with a block that the game doesn't know, such as of a mod that was taken out, forgets it when it's loaded, for good | observed: original source (`PackagedBlockEntity`), and seen in Java | `contents.rs` (`loaded`), `block_entity_on_load`, mixin `typed`, `block_entity_update_tag` | rule:a_package_is_the_same_in_the_world_and_in_the_hand rule:what_misses_stops_the_reading rule:a_package_forgets_what_the_game_does_not_know rule:a_block_gets_the_properties_that_nobody_typed played:0342a42 a mod taken out and put back: the package on the ground is empty in both games and stays so. **Different, as decided (map, D106):** with `Block` but no `BlockEntity`, which only a command can make, Java can't answer `/data` until the next start; ours is empty at once | adapted |
| B30 | Saved in the item: the component `packingtape:contained_block` with `state`, `blockEntityTag`, `preferredDirection`, `preferredHorizontal`. With a block that the game doesn't know, the item forgets it when it's loaded | observed: original source (`ContainedBlockData`), and seen in Java | `contents.rs` (`loaded_item`), `component_types`, `ItemPart::inventory_tick` | rule:a_package_is_the_same_in_the_world_and_in_the_hand rule:a_package_forgets_what_the_game_does_not_know host:an_item_keeps_a_package played:0342a42 as the original, with the block written the way 26.4.1 does; with a mod taken out, a carried one is empty in both games. **Different, as decided (map, D106):** one in a chest (or lying on the ground, not tried) is emptied when a player takes it, not when the chest loads | adapted |
| B31 | The package's text says "Contains:" and the block's name, or that data is missing, that the block isn't known, or that it has no item | observed: original source (`appendHoverText`) | `ItemPart::tooltip` | rule:every_text_exists played:fbf1ec3 seven kinds of package have the same text in both real windows | done |
| B32 | Settings in `config/packingtape-server.toml`, or the world's own copy in `serverconfig`: `tape_roll_uses` 8 (0 to 2147483646), `consume_paper` true, `max_storage_size` 1000000 (0 to 2147483647). Read again while playing. The server's count for the players in it too | observed: original source (`ConfigValues`); docs: NeoForge's server settings | `settings.rs`, `config_file.rs`, mixin `which_world`, message `packingtape:settings` | host:the_settings_file_is_read_while_the_game_starts rule:numbers_outside_their_range_move_to_its_end rule:players_hear_of_a_change_once played:0342a42 uses, paper and size changed while playing; a file with wrong numbers put right the same way. A world's own copy and a player's game were not tried | done |
| B33 | The block has a state `unpacking`, false. With true, which only commands can set, a block can be placed over it | observed: original source (`canBeReplaced`) | `data/packingtape/horizon` | played:0342a42 **Different, as decided (map, D106):** in Java a block is placed over such a package, in ours beside it. Horizon asks no mod whether a block can be placed over | blocked |
| B35 | Everything that asks how long a used roll lasts gets the setting of now, not that of its first use: two rolls that are joined by hand, in a crafter, an anvil or a grindstone, and the text with F3+H. **Different, as decided (map, D106):** `/item modify` with `set_damage` does nothing to a used roll | observed: original source (`getMaxDamage`); vanilla: `RepairItemRecipe`, `AnvilMenu`, `GrindstoneMenu` | `engine/rolls.rs` with seven mixins, `rules.rs` (`joined`) | rule:two_used_rolls_become_one played:fbf1ec3 27 situations with rolls used at 4, 8 and 20 uses, and the text, an anvil and a grindstone in both real windows. Settings above 429 million were only tried in the rule test for a crafting table | adapted |
| B36 | With `tape_roll_uses = 0`, two used rolls that are joined make a roll that lasts 0 times. Java can't save that one. **Different, as decided (map, D106):** ours can, so it stays | observed: `/data` in both games | `engine/rolls.rs` | played:fbf1ec3 in Java the roll on the ground is gone after a restart, in ours it's still there | adapted |
| B37 | A used roll that a command gave to a mob drops with a random wear, of the setting of now. **Different, as decided (map, D106):** ours takes the setting of its first use | observed: original source (`getMaxDamage`); vanilla: `Mob.dropCustomDeathLoot` | Horizon, `mobs/drops.rs` | assumed from reading both. Not played | adapted |
| B34 | `consume_paper = "false"`, in quotes: the original takes it for right and then stops the game while it starts. **Different, as decided (map, D107):** ours reads the word, `"true"` or `"false"`. The file stays as it is. Anything else that isn't a yes or no goes back to `true`, as in the original | observed: Java's ClassCastException in `ConfigValues.bake` | `settings.rs` (`switch`) | rule:paper_in_quotes_counts host:the_settings_file_is_read_while_the_game_starts played:0342a42 Java stops with a crash report; ours starts and takes no paper | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| toml_edit 0.25 | In our own code: puts a wrongly written settings file right | From the Rust registry; the same as Drops and GeOre |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B33 | Whether a block can be placed over another one | `Block.canBeReplaced` | not asked: the pack is private |
| B17 | How far a thing stacks, on the server and depending on its wear | `IItemExtension.getMaxStackSize` | not asked |
| B35 | How long a thing lasts, asked each time | `IItemExtension.getMaxDamage` | not asked |
| B6 | What a decorated pot and a comparator hold and their type, and how long a hopper still waits | `Level.getBlockEntity` | not asked |
| B6 | A menu that closes when its block is replaced by another that keeps something | `Container.stillValidBlockEntity` | not asked |
| B29 | Reading what a command puts in a mod's block | `BlockEntity.loadAdditional` | not asked |
| B26 | What a mod's block holds, for `/loot ... mine` and for breaks without a player | `LootContextParams.BLOCK_ENTITY` | not asked |
| B30 | Checking a mod's component when an item is loaded | the component's `Codec` | not asked |
| B32 | Sending a server's settings to its players | `ModConfig.Type.SERVER` | not asked; ours sends them itself |

## Speed and threads

- At the end of each server tick the mod looks at one yes or no: whether the
  settings changed.
- Each tick, a package in a player's inventory is asked whether the game knows its block and has all its properties. That
  builds one small list per package.
- Packing asks each player in the world whether they have that block open.
- The settings are behind a lock that is held only to copy three numbers, so regions can read them at the same time.
- What a pot, a comparator or a hopper holds waits between two steps of one click, on one thread.
- What was measured is in `MOD.md`, "What could be faster". A bag full of packages wasn't.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the thirteen mixins checked again on the next one |
| A chest is known by its property `type` with `single`, `left` and `right` | Another mod's block with the same three that isn't a chest would be treated as one |
| The six kinds that only operators may fill are a list in `rules.rs` | A later Minecraft or another mod may add one |
