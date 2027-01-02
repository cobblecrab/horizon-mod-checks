# Port: Ranged Pumps

- Original: Ranged Pumps 2.0.0, NeoForge, https://www.curseforge.com/minecraft/mc-mods/ranged-pumps
- Licence: MIT -> publishable (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with four mixins (players far apart, the world's own settings file, waking up after new settings, what a
  command wrote) and one loop slot (pumps with nothing to do)
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The pump: block, item, name | `RangedPumps`, `PumpBlock` | B1, B2 |
| Creative tab | `RangedPumps` | B3 |
| Recipe | `data/rangedpumps/recipe/pump.json` | B4 |
| What it drops, and what digs it | `loot_table/blocks/pump.json`, `mineable/pickaxe.json` | B5 |
| Models, pictures, nine languages | `assets/rangedpumps` | B6 |
| Using it: two lines of text | `PumpBlock.useWithoutItem`, `PumpState`, `PumpBlockEntity.getMessage` | B7, B8 |
| Its way through the land | `updateCurrentPosition`, `getColumn` | B9 to B11 |
| Taking a source, and what comes in its place | `drain`, `drainFluidAt`, `tryReplaceLiquidWithBlock` | B12 to B16 |
| Power | `PumpEnergy`, `fillWithEnergyIfEnergyUsageIsDisabled` | B17, B18 |
| The tank, and filling what stands beside it | `PumpTank`, `fillNeighbors` | B19, B20 |
| What it saves | `saveAdditional`, `loadAdditional` | B21, B22 |
| Settings | `ServerConfig` | B23 |
| `package-info` | four files | not needed: only words for programmers |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | A block and an item, 64 to a stack: Pump. Hardness and resistance 1.9, sounds of stone, no colour of its own on a map | observed: original source (`PumpBlock`) | `data/rangedpumps/horizon/block`, nine tags in `data/minecraft/tags/block` | rule:a_pump_is_solid played:0342a42 placed, and dug with an iron pickaxe in the same time. played:fbf1ec3 looked at in both real windows. The sounds were not heard, and the map not looked at | done |
| B2 | It has no directions and no states: how it looks never shows what it does | observed: original source (`PumpBlock`) | `data/rangedpumps/horizon/block` | played:0342a42 | done |
| B3 | A tab of its own, "Ranged Pumps", with the pump in it and as its picture | observed: original source (`RangedPumps`) | `data/rangedpumps/horizon/creative_tab` | played:fbf1ec3 the same in both real windows | done |
| B4 | Obsidian in the corners, an iron pickaxe above and below, a lava bucket left, a water bucket right, a block of diamond in the middle. The recipe book never offers it, because the original forgot to say what unlocks it | data: `recipe/pump.json`; there is no advancement | `data/rangedpumps/recipe` | played:0342a42 a crafter makes one, and leaves two buckets. played:fbf1ec3 by hand in both windows; with `/recipe give` both books show it | done |
| B5 | It drops itself, empty, however it's broken. An explosion may destroy it, by the usual chance. A pickaxe is quicker, and no tool is needed | data: `loot_table/blocks/pump.json`, `mineable/pickaxe.json` | `data` | played:0342a42 without a tool, with a pickaxe, dug by a player and broken by a command | done |
| B6 | Looks and translations: English, French, Hungarian, Italian, Korean, Portuguese, Russian, Turkish, Chinese | data: files identical to the original's | `assets` | rule:every_text_exists. played:fbf1ec3 English and French in both real windows; the other languages only as files | done |
| B7 | Using it, with any item that does nothing by itself or an empty hand, tells two lines in the chat: what it does, then what it holds. A bucket isn't emptied and a block isn't placed, unless the player sneaks | observed: original source (`useWithoutItem`) | `BlockPart::use_without_item`, `use_item_on_block` | played:0342a42 with an empty hand, a lava bucket and dirt: the same texts and the same things in the hand | done |
| B8 | What it does, the first that fits: done, stopped by redstone, no power, tank full, or where it looks and how far it is. The tank counts as full when no bucket more fits | observed: original source (`getState`) | `pump.rs` (`state`), `game.rs` (`message`) | rule:states_come_in_the_order_of_the_original played:0342a42 all five, with lava, water and nothing in the tank | done |
| B9 | It starts right below itself, goes down to the lowest layer of the world, and then takes the next column: first the one below, then the 8 around it, the 16 around those and so on, up to the range. Each square starts in the north-west and goes round with the clock | observed: original source (`updateCurrentPosition`, `getColumn`) | `pump.rs` (`Scan`) | rule:it_goes_through_the_columns_in_the_same_order rule:it_goes_down_each_column_and_ends_after_the_last played:0342a42 a whole room, tick by tick | done |
| B10 | One block each 8 ticks, or as the setting says; 0 and 1 are both every tick. The count starts when it's placed or its land is loaded, and goes on while it stands still | observed: original source (`tick`) | `pump.rs` (`is_time`, `visit`), `loops/pumps.rs` | rule:a_pump_with_nothing_to_do_sleeps played:0342a42 speeds 0, 1 and 8, with pauses by redstone and without power | done |
| B11 | On the lowest layer of the world it goes through its columns, one look below the world for each, finds nothing and is done. In the original it goes down below the world for good, and never gets to the next column. Allowed by the pack owner (map, D106) | observed: original source; played in Java | `pump.rs` (`Scan`) | rule:from_the_lowest_layer_it_goes_through_its_columns_and_ends played:0342a42 | adapted |
| B12 | It takes water, lava and any mod's liquid, when it stands still and is a block of its own. Not from waterlogged blocks, plants, bubbles or what flows | observed: original source (`drainFluidAt`) | `game.rs` (`source`) | played:0342a42 water, lava, 3 waterlogged blocks, seagrass, bubbles, a cauldron, ice and flowing water. No other mod's liquid was tried | done |
| B13 | A source that doesn't fit, because the tank holds another liquid, stays. The pump never comes back for it | observed: original source (`drain`) | `pump.rs` (`tick`) | rule:it_leaves_a_source_that_does_not_fit played:0342a42 | done |
| B14 | In its place comes the block from the settings, stone at first, in its first state. A name without a mod counts as Minecraft's. A name that doesn't exist leaves air. A name that can't be one, such as `Cobble Stone`, stops the game in the original; ours leaves air too. Allowed by the pack owner (map, D106). The pump stays with the first block it found, also when the setting changes, until its land is loaded again | observed: original source (`tryReplaceLiquidWithBlock`) | `game.rs` (`replacement`, `take`) | played:0342a42 stone, stairs without a mod's name, a name that doesn't exist, `Not Valid!`, and with it off | adapted |
| B15 | It reaches land that isn't loaded: that is loaded, or made, for it | observed: original source; vanilla: `Level.getBlockState` | `game.rs` (`look`, `take`) | played:0342a42 500 blocks away, also where the water around flows on over the border of a chunk , and in land of another player with several threads | done |
| B16 | Taking a source tells the blocks around it, so liquid beside it starts to flow | observed: original source (flags 11 and 3) | `game.rs` (`take`) | played:0342a42 the same with a room of water whose sources come back | done |
| B17 | It holds 32,000 power. Others can put it in from every side, as much at once as fits, and nobody can take it out. A look costs 0, a source 100. The last bit of power is enough for a whole source | observed: original source (`PumpEnergy`) | `energy_store.rs`, `game.rs` (`power`), `pump.rs` (`spend`) | rule:it_uses_up_the_last_power played:0342a42 power from a command, and from the test block `power_tester`, more than fits, just enough and too little; it got none out | done |
| B18 | With `useEnergy = false` it's filled up in each tick | observed: original source | `pump.rs` (`tick`) | rule:without_energy_use_it_is_always_full_of_power played:0342a42 | done |
| B19 | Its tank holds 32,000 (32 buckets). Others can take liquid out from every side, and can't put any in. The original forgot one way: a block that names the place in the tank can put liquid in, and so it can in ours | observed: original source (`PumpTank`) | `game.rs` (`Outlet`) | played:0342a42 the test blocks `liquid_tester` and `liquid_tank` take from it, put in and get filled | done |
| B20 | In every tick it offers what it holds to everything beside it that has to do with liquids, below first, then above, north, south, west, east. Each is offered the same share, also those that take none. What isn't taken stays for the next tick | observed: original source (`fillNeighbors`) | `pump.rs` (`fill_neighbours`), `game.rs` (`tanks`, `give`) | rule:everybody_beside_it_is_offered_the_same_share played:0342a42 cauldrons on five sides, another pump, a barrel and tanks, with water and lava | done |
| B21 | Saved: `energy`, `stacks`, `range`, `columnIndex`, and `currentPos` once it moved. The numbers a pump can hold are the settings from when it was placed or its land was loaded | observed: original source; vanilla: NeoForge's `StacksResourceHandler` | `pump.rs` (`read`, `write`, `limits`), mixin `after_a_command` | rule:what_is_written_is_read_again rule:new_limits_count_after_loading played:0342a42 the server stopped halfway through every situation; ten things written by commands | done |
| B22 | A pump that holds a liquid of a mod that's gone stops the game in the original, each time its land is loaded. Ours is empty then. Allowed by the pack owner (map, D106) | observed: Java's crash report (`IndexOutOfBoundsException` in `fillNeighbors`) | `game.rs` (`known`) | played:0342a42 in ours it goes on, empty | adapted |
| B23 | Settings in `config/rangedpumps-server.toml`, or the world's own copy in `serverconfig`: nine, with the original's words. Read again while playing | observed: original source (`ServerConfig`); docs: NeoForge's server settings | `settings.rs`, `config_file.rs`, mixins `which_world`, `wake_pumps` | host:the_settings_file_is_read_while_the_game_starts rule:the_first_file_is_right_and_has_the_defaults played:0342a42 seven different files, a world's own copy beside the common one, and a change while playing | done |
| B24 | `useEnergy` and `replaceLiquidWithBlock` in quotes, such as `"false"`: the original takes it for right and then stops the game. **Different, as decided (map, D107):** ours reads the word | observed: NeoForge's `BooleanValue`, as in Packing Tape | `settings.rs` (`switch`) | rule:a_yes_or_no_in_quotes_counts | adapted |
| B25 | Liquid that another block took is saved. The original forgets to say that something changed: when nothing else in that chunk did, the liquid is back after a restart, and there twice. Ours saves it. Allowed by the pack owner (map, D106) | observed: Java gave 11,500 out of 9,000 over a restart; `PumpTank` has no `onContentsChanged` | Horizon does it by itself | played:0342a42 9,000 out of 9,000 over a restart | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| toml_edit 0.25 | In our own code: puts a wrongly written settings file right | From the Rust registry; the same as Drops, GeOre and Packing Tape |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B10 | Letting a mod's machine sleep, and waking it | none: Java has no such thing | not asked: the pack is private |
| B15 | Asking whether a chunk belongs to this thread | none | not asked |
| B21 | Hearing that a command wrote in a block | `BlockEntity.loadAdditional` | not asked |

## Speed and threads

- A pump without power, or one that is done, sleeps. It takes no time until something changes. New settings wake them all.
- Our loop gives each pump its tick in place of Horizon, which would copy all that a pump saves each time. A pump that waits for
  its next move is asked only for a few numbers, and one that looks at a block without liquid changes only a few.
- With 5,000 pumps in one place (a first short reading, in thousandths of a second for each tick): looking for liquid 3.2 and in
  Java 3.3 to 3.7, full with a full cauldron beside them 12 to 13 and in Java 16 to 20. 10,000 without power: 1.1 and in Java 4.2.
- With regions on, a pump whose next block lies in another thread's land asks that thread to take the source. The answer
  comes one to three ticks later, and the pump doesn't move on before. It remembers the block that was put there, as for a source of its own land.
- What all threads share is listed in `tools/twin/scripts/rangedpumps/shared.toml`.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins and the loop checked again on the next one |
| A liquid block is known by its `level` of 0 and no `waterlogged` | A mod's block that holds a source, has a `level` and isn't a liquid would be pumped |
| How much a cauldron takes is written in `game.rs` | On a Horizon that fixes its cauldrons it does nothing any more |
