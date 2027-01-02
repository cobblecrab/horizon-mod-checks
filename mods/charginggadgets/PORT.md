# Port: Charging Gadgets

- Original: Charging Gadgets 1.16.1, NeoForge, https://www.curseforge.com/minecraft/mc-mods/charging-gadgets
- Licence: MIT -> publishable (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with eleven mixins: players far apart, the world's own settings file, the screen's title, `/loot`, how far you
  may walk from an open screen, shift-click, double-click, and four for commands that read or change the station. One loop lets a
  station with nothing to do sleep
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The station: block, item, names | `BlockRegistry`, `ChargingStationBlock`, `blockstates`, `lang` | B1, B2, B5 |
| Creative tab | `ChargingGadgets.registerTab` | B3 |
| Recipe, and what unlocks it | `data/charginggadgets/recipe`, `advancement` | B4 |
| Burning fuel | `ChargingStationTile.tryBurn`, `initBurn` | B6 to B11 |
| Charging an item | `ChargingStationTile.chargeItem` | B12, B13 |
| Power from other machines | `ChargerEnergyStorage` | B14, B15 |
| The two slots | `ChargerItemHandler`, `ChargingStationContainer` | B16 to B19 |
| The menu and who may use it | `ChargingStationContainer`, `useWithoutItem` | B20 to B22 |
| The screen | `ChargingStationScreen`, `MagicHelpers`, `ClientSetup` | B23, B24 |
| Text on the item | `ChargingStationItem.appendHoverText` | B25 |
| Placing, breaking | `updateCustomBlockEntityTag`, `getDrops`, `preRemoveSideEffects`, `loot_table`, `mineable/pickaxe` | B26, B27 |
| The item's power | `CGDataComponents` | B26, B27 |
| Setting | `Config` | B28 |
| What a station saves | `loadAdditional`, `saveAdditional` | B29, B30 |
| `charging_station_fronton`, a picture nothing uses | `textures/block` | not needed: no model names it |
| Data generators, `package-info` | `DataGenerators` | not needed: only what they made is in the mod |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | One block, hardness and resistance 2, stone sounds, no tool needed though a pickaxe is faster. No light, no answer to a comparator | observed: original source (`ChargingStationBlock`) | `data/charginggadgets/horizon/block`, `data/minecraft/tags/block` | played:0342a42 dug up, blown up, washed at, pushed, with a comparator beside it: the same in both games. The sounds were not listened to | done |
| B2 | Its front looks at who places it | observed: original source (`getStateForPlacement`) | `BlockPart::state_for_placement` | played:0342a42 placed while looking four ways played:fbf1ec3 placed four ways in both real windows | done |
| B3 | A creative tab of its own with the station in it | observed: original source (`ChargingGadgets`) | `data/charginggadgets/horizon/creative_tab` | played:fbf1ec3 the same tab, picture and name as in Java | done |
| B4 | Four iron ingots, two redstone, two lapis and a coal block around an empty middle make one, by the common tags | data: `recipe/charging_station.json`, `advancement` | `data/charginggadgets/recipe`, `advancement` | played:0342a42 made in a crafter | done |
| B5 | Looks and translations: English, Korean, Brazilian. The item's name is English in all three, because only the English file has it | data: files identical to the original's | `assets` | The files are the original's played:fbf1ec3 the block from all sides, the item, and every text in all three languages | done |
| B6 | While something burns the station gets 625 power each tick. What doesn't fit is lost | observed: original source (`tryBurn`) | `rules.rs` (`try_burn`) | rule:what_does_not_fit_is_lost played:0342a42 coal, tick by tick, also with a tiny and a huge station | done |
| B7 | A fuel burns a 50th of the ticks it does in a furnace | observed: original source (`initBurn`) | `rules.rs` (`light`) | played:0342a42 a dozen fuels, tick by tick | done |
| B8 | The next fuel is lit in the tick in which the last one ends, also when the station is full by then | observed: original source (`tryBurn`) | `rules.rs` (`try_burn`) | rule:the_next_one_is_lit_in_the_last_tick played:0342a42 coal | done |
| B9 | A fuel of less than 50 ticks gives one tick of power, and one is used up each tick | observed: original source (`initBurn`) | `rules.rs` | rule:something_that_burns_short_goes_one_each_tick played:0342a42 a test fuel of 49 ticks, and one of 99 | done |
| B10 | A full station doesn't burn anything and waits with what already burns | observed: original source (`tryBurn`) | `rules.rs` (`try_burn`) | rule:a_full_station_waits played:0342a42 the small station | done |
| B11 | Lava leaves its bucket | observed: original source (`initBurn`) | `station.rs` (`FuelSlot`) | played:0342a42 a lava bucket | done |
| B12 | What lies in the other slot gets up to 2,500 power a tick, less when it takes less, and the station loses as much | observed: original source (`chargeItem`) | `station.rs` (`charge`) | played:0342a42 four kinds of batteries, tick by tick, until they are full | done |
| B13 | A pile of batteries is never charged: the original asks whether 1 goes in, and a pile only takes as many as it has batteries | observed: original source (`chargeItem`), and seen in Java | `station.rs` (`charge`) | played:0342a42 a pile of the small battery | done |
| B14 | Other machines can put power in from every side, as much as fits | observed: original source (`ChargerEnergyStorage`) | `energy_store.rs`, `lib.rs` (`register`) | rule:power_goes_in_up_to_the_capacity played:0342a42 one machine until it is full, and six at once | done |
| B15 | Nothing can take power out | observed: original source (extract 0) | `station.rs` (`limits`) | played:0342a42 a machine that pulls gets nothing | done |
| B16 | The fuel slot takes what burns, and a bucket. The other one takes what holds power | observed: original source (`ChargerItemHandler`) | `station.rs` (`takes`), `MenuPart::menu_slot_rules` | played:0342a42 clicks with both kinds, a bucket and a stone. For a moment Java's screen shows a refused item in the slot; ours refuses it at once | done |
| B17 | Hoppers and pipes put in and take out from all sides, also what isn't used yet | observed: original source (`registerCapabilities`) | `station.rs` (`Slots`) | played:0342a42 hoppers above, beside and below | done |
| B18 | A hopper puts something to charge in only when that slot is empty | observed: original source (`ChargerItemHandler`) | `station.rs` (`Slots::insert`) | played:0342a42 | done |
| B19 | Shift-click: out of the station to the hotbar first; into it to the charging slot when it holds power, also when it burns, else to the fuel | observed: original source (`quickMoveStack`) | mixin `shift_click`, `station.rs` (`quick_move`) | rule:a_stack_goes_to_its_own_kind_first_and_then_to_the_first_empty_slot played:0342a42 also with a full inventory | done |
| B20 | Using the station opens its menu. A spectator can't open it | observed: original source (`useWithoutItem`) | `container_opened` | played:0342a42 survival, creative and spectator | done |
| B21 | The menu closes when the feet are more than 8 blocks from its middle, or when the station is gone | observed: original source (`stillValid`) | mixin `in_reach` | played:0342a42 walked away step by step, and broken while two look | done |
| B22 | The slots of the menu lie in the order station, hotbar, inventory. Only a double-click shows it: it takes from the hotbar first | observed: original source (`ChargingStationContainer`) | mixin `double_click`, `station.rs` (`gather`) | rule:a_double_click_takes_from_full_stacks_last played:0342a42 double-clicks, drags and number keys. The player's own game guesses the order for a moment, until the server answers; nobody looked for that on a screen played:fbf1ec3 a double-click in both real windows | done |
| B23 | The screen: the station's picture, a flame that shrinks, a red bar for the power, and its title "Charging Station" | observed: original source (`ChargingStationScreen`) | `screen.rs` | rule:the_bars_grow_from_below. The numbers behind it are the same in both games in every tick Very big stations: B33 played:fbf1ec3 nine amounts of power and fuel, ten moments while it charged, full slots, two players, and opened while the clock stands still: the same dots as in Java | done |
| B24 | Pointing at the bar tells the power, the most it holds and how many seconds the fuel lasts, or that there is none. Numbers are written the way of the computer's language | observed: original source (`MagicHelpers`), and Java's own answers for every language | `words.rs`, `numbers.rs`, `computer.rs` | rule:numbers_are_written_as_java_does rule:all_numbers_a_station_has_are_written_as_java_does rule:a_german_computer_writes_a_comma rule:seconds_have_one_tenth played:fbf1ec3 the same, also with a stack on the pointer and at the edges of the bar | done |
| B25 | A station's item with power in it says so in green | observed: original source (`appendHoverText`) | `ItemPart::tooltip` | rule:words_go_in_their_places played:fbf1ec3 eight amounts of power, three languages, and on a server with another setting | done |
| B26 | Broken, it drops itself with its power, also when that is 0, and its two slots fall out. So one that was broken doesn't stack with a new one | observed: original source (`getDrops`, `preRemoveSideEffects`) | `block_drops`, `station.rs` (`carry`), mixin `looted` | played:0342a42 dug, blown up, and with `/loot` played:fbf1ec3 with a pickaxe and by hand in both real windows | done |
| B27 | Placed again, it has the power of its item, up to what fits | observed: original source (`updateCustomBlockEntityTag`) | `ItemPart::on_block_placed_by` | played:0342a42 full and empty ones, and one that carries more than fits played:fbf1ec3 placed again in both real windows | done |
| B28 | `chargerMaxEnergy` in `config/charginggadgets-server.toml`, or in the world's own copy in `serverconfig`: 1,000,000, from 0 to 2,147,483,647. Each station keeps the number of the moment it was placed or loaded. Read again while playing | observed: original source (`Config`); docs: NeoForge's server settings | `settings.rs`, `config_file.rs`, mixin `which_world`, message `charginggadgets:settings` | rule:the_first_file_is_right_and_has_the_default rule:a_number_outside_its_range_moves_to_its_end rule:players_hear_of_a_change_once played:0342a42 worlds with 0, a tiny, the usual and the biggest number. Changed while somebody plays: the old station keeps 5,000 and a new one holds 9,000 played:fbf1ec3 the file changed three times while playing on a server | done |
| B29 | Saved: `energy`, `counter` and `maxburn`, as whole numbers. A command may give other kinds of numbers. Anything else is forgotten. Power below 0 is refused | observed: original source (`loadAdditional`), and seen in Java | `rules.rs` (`load`), mixins `given_data`, `commanded_data`, `changed_data` | rule:a_station_keeps_only_what_it_knows rule:a_new_station_saves_zeros rule:any_kind_of_number_counts played:0342a42 placed, changed and copied by commands. A world that was closed and opened again was not tried yet | done |
| B30 | **Different, the pack owner said yes on December 29, 2026 (map, D106):** the two slots are saved as `Items`, the way Horizon does for every mod's block. The original says `inv`. Only commands that read or write a block's data show it | observed: original source (`saveAdditional`) | Horizon's own | played:0342a42 the numbers were compared, the slots' own place in the data was left out | adapted |
| B31 | For commands the station isn't a container: `/item`, `/loot insert` and `execute if items` say so | observed: seen in Java | mixin `no_container` | played:0342a42 the same three answers | done |
| B32 | **Different, the pack owner said yes on December 29, 2026 (map, D106):** of a stack of fuel that leaves something behind, one is used at a time, as in a furnace, and what the last one leaves stays in the slot. So a hopper can bring the next one only after somebody took that out, also as in a furnace. In the original the whole stack turns into what one of them leaves, and that is lost too when it isn't fuel or a bucket | observed: original source (`initBurn`), and seen in Java: 5 test jars, 1 burns, all 5 are gone | `station.rs` (`FuelSlot`) | played:0342a42 one, 3 and 5 test jars beside the original, and 3 that a hopper brings | adapted |
| B33 | **Different, the pack owner said yes on December 29, 2026 (map, D106):** the power bar is right for a station of any size. The original's sum gets too big above 30,678,337, and then the bar is wrong or gone | observed: original source (`ChargingStationScreen`); the sum was done in Java | `screen.rs` (`parts`) | rule:a_very_big_station_has_a_right_bar played:fbf1ec3 64 million: full in ours, a thin line in Java. The same as Java at 30,678,337 | adapted |
| B34 | A structure or a structure block that places it turned or mirrored leaves its direction as it is, and it keeps its power and items | observed: original source (no `rotate` or `mirror` in `ChargingStationBlock`), and seen in Java | `BlockPart::rotate`, `BlockPart::mirror` | played:0342a42 four directions, turned three ways, mirrored two ways, and by a structure block that does both | done |
| B35 | **Different, allowed by the pack owner (map, D163):** many stations that charge an item at the same time cost more than in Java. Horizon translates the item back and forth for each question, and charging in bigger steps wouldn't be exact | observed: measured in both games, 500 stations on Horizon fbf1ec3: 5.2 ms a tick, and 2.0 in Java | `station.rs` (`charge`) | played:fbf1ec3 the speed scene `stations that burn and charge all the time` | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| toml_edit 0.25 | In our own code: puts a wrongly written settings file right | From the Rust registry; the same as Packing Tape |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B19 | Saying that a whole stack went with a shift-click | `AbstractContainerMenu.quickMoveStack` | not asked: the pack is private |
| B22 | The order of a menu's slots: Horizon always has the hotbar last | `AbstractContainerMenu.addSlot` | not asked |
| B23 | The title of a block's menu, which a screen reader says | `MenuProvider.getDisplayName` | not asked; the mixin `title` does it |
| B21 | Where the player's feet are, for the question whether a menu may stay open | `AbstractContainerMenu.stillValid` | not asked |
| B26 | What a mod's block holds, for `/loot ... mine` | `LootContextParams.BLOCK_ENTITY` | not asked |
| B29 | What a mod's block keeps of the data a command gives it | `BlockEntity.loadAdditional` | not asked |
| B31 | Saying that a block with slots is no container for commands | a block entity that isn't a `Container` | not asked |
| B28 | Sending a server's settings to its players | `ModConfig.Type.SERVER` | not asked; ours sends them itself |

## Speed and threads

- A station with nothing to burn and nothing to charge sleeps, and costs nothing until something changes it: a click, a hopper,
  power from outside or a command.
- One that only burns gets its tick in a loop slot, `src/loops/stations.rs`, which writes three numbers and copies nothing.
- One that lights a fuel or charges an item gets Horizon's own tick for a mod's block, `station.rs`. Horizon copies the block for it.
- The settings are behind a lock that is held only to copy one number, so regions can read them at the same time.
- What the checks pause at is in `tools/twin/scripts/charginggadgets/shared.toml`: seven things that threads could share.
- What the mod costs per tick, on a computer with 4 cores: the game with the scene, minus the game with plain blocks in its place.

  | Stations | Java | Ours |
  | --- | --- | --- |
  | 1,000 with nothing to do | 0.9 ms | 0.2 ms |
  | 1,000 that burn | 1.4 to 1.8 ms | 0.8 ms |
  | 500 that burn and charge an item | 0.7 to 1.1 ms | 8.9 to 9.7 ms |

- Charging is slower because Horizon translates the item back and forth for each question a mod asks it: five times a tick. The pack
  owner said on December 29, 2026 to keep it exact for now (map, D163). The faster idea is in `MOD.md`. On Horizon
  fbf1ec3, 500 such stations cost 5.2 ms on one test computer and 8.9 on a slower one, and 2.0 and 3.1 in Java. 0.5 and 0.7 cost the same on
  one computer, 6.9 and 7.0. That is row B35, and the speed check allows
  it up to 12 ms.
- Taking in power from another machine: of 500 stations that get some in every tick, Horizon's profiler gives about 1 ms to the
  station's own code. Only our own test machine gave power, and most of the time was its own, so this isn't compared with Java.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the eleven mixins checked again on the next one |
| No mod with real powered items was tried, only our own test batteries | One that answers in an unusual way may be taken or refused differently |
