# Port: Macaw's Doors

- Original: Macaw's Doors 1.1.5, NeoForge, https://www.curseforge.com/minecraft/mc-mods/macaws-doors
- Licence: MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with five mixins: the recipe book's search, players far apart, true shapes, the sliding doors' sound, long texts
- Scope of this version: everything the original does.

## Parts list

Every part of the original's file for 26.1. Its code was read out of that file, because the public source stops earlier
(`MOD.md`). `tools/macaw/generate.py` writes the data, pictures and texts from the file.

| Part | In the original | Covered by |
|---|---|---|
| 266 doors | `init/BlockInit` | B1, B2, B3, B4 |
| Sliding and stable doors | `objects/JapaneseDoors`, `objects/StableDoor` | B5, B6 |
| Garage doors | `objects/GarageDoor` | B7 to B9, B14, B15 |
| 12 prints and the doors' items | `init/ItemInit`, `util/FuelItemBlock` | B10, B12 |
| Grey lines | `util/ToolTip`, `util/MetalToolTip`, `util/GarageToolTip` | B11 |
| Sounds | `init/SoundsInit`, `sounds.json` | B6, B8 |
| Creative tab | `init/TabInit` | B13 |
| Recipes and what shows them | `data/mcwdoors/recipe`, `advancement` | B16, B17 |
| Loot and tags | `data/mcwdoors/loot_table`, `data/*/tags` | B4, B2 |
| Models, pictures, languages | `assets/mcwdoors` | B18 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | 266 doors: 210 ordinary ones, 26 sliding, 24 stable and 6 garage doors | observed: the original's code | `horizon/block` | played:0342a42 both real games side by side: every block and every item icon the same, to within a few dots | done |
| B2 | Hardness, resistance, map colour, sounds, light, what burns, which tool | observed: real Java | `horizon/block`, `data/minecraft/tags` | played:0342a42 every number of every state the same as in real Java (`facts.py`) | done |
| B3 | Doors open by hand and by redstone, and make the sound of their material. Which ones need redstone is the original's choice | observed: real Java | the game's own door | played:0342a42 each of the 210 clicked and powered beside real Java: the same, with their sounds | done |
| B4 | Placing, the hinge, turning and mirroring; a door drops itself | observed: real Java | the game's own door, `facing.rs` | played:0342a42 placed from every side, turned and mirrored beside real Java: no difference. Each of the 210 ordinary ones broken in both games: the same | done |
| B5 | A sliding or stable door has a thin shape of its own and nothing is in the way when it's open. What hangs on it, redstone, light and mobs follow that shape | observed: real Java, every state asked (`tools/macaw/Shapes.java`) | `shapes.rs`, mixin `true_shapes` | played:0342a42 torches, redstone and light beside every kind of door: no difference. Villagers walk through 14 kinds the same way (fbf1ec3) | done |
| B6 | Sliding and stable doors make a sound of their own, as a sound of a block, whoever or whatever opens them | observed: real Java | `shapes.rs`, mixin `shoji_sound` | played:0342a42 opened by hand, beside and by redstone: the same sounds. The volume slider was only read in the code | done |
| B7 | A garage door is a rail. A click or redstone rolls it down through the air to the ground and up again, and the door beside it goes along | observed: real Java and the original's code | `garage.rs` | host:the_whole_door_closes_to_the_ground_and_opens_from_any_piece played:0342a42 scenes with clicks and redstone beside real Java: the same apart from B14 and B15 | done |
| B8 | Its rolling sound, half as loud, a little lower than usual. Only a click makes it | observed: real Java | `garage.rs` | played:0342a42 the same sounds as real Java, with the clicks and without them | done |
| B9 | Breaking the top piece gives the door, with any tool; the other pieces give nothing. An explosion or `/setblock destroy` gives nothing | observed: real Java and the original's code | `garage.rs` (`on_destroyed_by_player`) | played:0342a42 48 ways of breaking, the same as real Java. 96 explosions of TNT beside white garage doors: no item in either game (fbf1ec3) | done |
| B10 | 12 prints, crafting ingredients that do nothing by themselves | observed: the original's code | `horizon/item` | played:0342a42 every number of every state the same as in real Java (`facts.py`) | done |
| B11 | Prints, metal doors and garage doors have a grey line. Both searches find them by it. The garage doors' line is long and is broken up when it doesn't fit in the window | observed: real Java | `told.rs`, `long_lines.rs`, mixins `searching` and `tooltip_place` | played:0342a42 both real games: the same lines, broken at the same words, and the same finds in the creative search. The recipe book's search was typed in ours and finds them; for Java it was only read in the code | done |
| B12 | In a furnace a wooden door burns 200 ticks, a print doesn't burn. The original meant 300 for all of them, but its code for that is never asked in 26.1.2. It stays so (map, D145) | observed: real Java's furnace | `horizon/item` | played:0342a42 the burning time of every item is the same (`facts.py`) | done |
| B13 | A creative tab with 278 things in the original's order | observed: real Java | `horizon/creative_tab` | played:0342a42 both real games: the same things in the same order | done |
| B14 | A garage door over a void. **Different, as decided (map, D106):** ours stops at the lowest layer of the world. The original looks for ground for ever, and the game hangs | observed: real Java stops answering | `garage.rs` (`toggle`) | rule:it_stops_at_the_bottom_of_the_world played:0342a42 over a void, up and down again | adapted |
| B15 | A garage door with redstone or a button on a lower piece. **Different, as decided (map, D106):** the whole door rolls up. The original puts one piece back, which stays in the air | observed: real Java | `garage.rs` (`neighbor_changed_v2`) | played:0342a42 a button on each piece: nothing stays behind | adapted |
| B16 | Every recipe shows up in the recipe book once you have what the others of its kind ask for. **Different, as decided (map, D106):** the original forgot 6: two glass doors of the Nether's wood, both portcullises, the sliding glass door and the store door. They could always be crafted | observed: real Java, 6 of all 23 tried; the others seen in its files | `data/mcwdoors/advancement/recipes/forgotten` | rule:every_recipe_shows_up_in_the_recipe_book played:0342a42 each one shows up when a player gets the ingredient | adapted |
| B17 | Recipes for the crafting table and the stonecutter | data: the original's files, in 26.4.1's format | `data/mcwdoors/recipe` | played:0342a42 every recipe the same as in Java (`facts.py`) | done |
| B18 | Models, pictures, names in every language of the original | data: the original's files | `assets/mcwdoors` | played:0342a42 both real games side by side: every block and every item icon the same, to within a few dots. Texts compared by `facts.py` | done |
| B19 | A click on a garage door swings the arm at once. The door itself moves when the server says so, a moment later than in Java, where the player's own game rolls it too | observed: the original's code | `lib.rs` (`use_item_on_block`) | played:0342a42 a real click: one sound, and nothing in the hand is used. The moment was not measured | done |
| B20 | Rain and snow stop at the top of an open sliding, Japanese, stable or jail door. **Different, as decided (map, D106):** in the original they fall through it. 26.1.2 asks each state, 26.4.1 a list of blocks | observed: real Java, the game's own height for rain. Real rain wasn't looked at | `data/minecraft/tags` | played:fbf1ec3 the height for rain above open and closed doors, in all four directions | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| serde 1, serde_json 1 | Reads and rewrites the rows of this mod in the tables Horizon has written | Registry crates: a native mod may use them |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B5 | A block's own shape doesn't count for what follows from it: what hangs on it, redstone, light, mobs | `BlockBehaviour.getShape` counts everywhere | not asked |
| B4 | A block with a declared shape is mirrored to its default state | `BlockBehaviour.mirror` leaves it alone | not asked |
| B11 | The recipe book's search looks only in what an item's own file says | Java searches every line the item shows | not asked: the pack is private |
| B6 | A sound started by redstone doesn't ask a mod for its volume slider | `SoundType` and `playSound` carry the source | not asked |
| B11 | A long line of an item isn't broken up | `ClientHooks.gatherTooltipComponents` | not asked |

## Speed and threads

- Ordinary doors run no code of ours.
- The corrected shapes are put in Horizon's tables once, when the game starts. While playing nothing is asked.
- A garage door only works when it is clicked or something beside it changes. It looks at its own column and the next ones, and
  keeps nothing in memory, so regions can't get in each other's way. With players far apart `region_blocks` tells each region
  which blocks have code.
- The search, the grey lines and the long texts only run while a screen shows them.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| `tools/macaw/shared` is copied into each of the four mods by `generate.py` | A change made in one mod only is overwritten the next time it runs |
