# Port: Macaw's Paths and Pavings

- Original: Macaw's Paths and Pavings 1.1.1, NeoForge, https://www.curseforge.com/minecraft/mc-mods/macaws-paths-and-pavings
- Licence: MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with three mixins: the recipe book's search, players far apart, true shapes
- Scope of this version: everything the original does.

## Parts list

Every part of the original's file for 26.1. Its code was read out of that file, because the public source stops earlier
(`MOD.md`). `tools/macaw/generate.py` writes the data, pictures and texts from the file.

| Part | In the original | Covered by |
|---|---|---|
| 316 blocks and their items | `init/BlockInit`, `init/ItemInit` | B1, B2 |
| Low paths | `objects/PathBlock`, `objects/FacingPathBlock` | B3, B4 |
| Engraving and flattening | `objects/EngravedBlock`, `objects/FlattenedBlock` | B5, B6 |
| Grey lines | `util/EngravedBlockTooltip`, `util/FlattenedBlockTooltip` | B7 |
| Fuel | `util/FuelItemBlock` | B8 |
| Creative tab | `init/TabInit` | B9 |
| Recipes and what shows them | `data/mcwpaths/recipe`, `advancement` | B10 |
| Loot and tags | `data/mcwpaths/loot_table`, `data/*/tags` | B11, B2 |
| Models, pictures, languages | `assets/mcwpaths` | B12 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | 316 paths, pavings, slabs, stairs and bricks | observed: the original's code | `horizon/block` | played:0342a42 both real games side by side: every block and every item icon the same, to within a few dots | done |
| B2 | Hardness, resistance, map colour, sounds, light, slipperiness, which tool: those of the block each is made of | observed: real Java | `horizon/block`, `data/minecraft/tags` | played:0342a42 every number of every state the same as in real Java (`facts.py`) | done |
| B3 | 155 low paths, a pixel high to look at and with a shape of 0.99 pixel. What stands or hangs on them, redstone, light and mobs follow that shape. The pale oak planks path alone doesn't count as solid, so water washes it away | observed: real Java, every state asked (`tools/macaw/Shapes.java`) | `shapes.rs`, mixin `true_shapes`, tag `washed_away_by_fluids` | played:0342a42 torches, redstone and light beside every kind of path: no difference. Mobs were not played | done |
| B4 | 25 paths are laid a quarter turn from where you look, and a structure turns them along. Mirroring leaves them as they are | observed: real Java | `facing.rs` | rule:a_player_looks_where_java_says played:0342a42 laid from every side, turned and mirrored: no difference | done |
| B5 | A pickaxe engraves 52 kinds of brick and paving and undoes it again: a stonecutter's sound, a pixel lower, 1 wear, none in creative | observed: real Java | `lib.rs` (`Worked`) | played:0342a42 every such block with tools of each sort, in both hands, in survival and creative: the same as real Java | done |
| B6 | A shovel does the same to 5 paths, with its own sound | observed: real Java | `lib.rs` (`Worked`) | played:0342a42 as B5 | done |
| B7 | Those blocks say in grey what the tool does. Both searches find them by it | observed: real Java | `told.rs`, `item_tooltip`, mixin `searching` | played:0342a42 both real games: the same lines, and the same finds in the creative search. None of these is crafted by hand, only at the stonecutter, so the recipe book has nothing of them to find | done |
| B8 | Nothing of this mod burns in a furnace. The original meant its wooden paths to burn, but its code for that is never asked in 26.1.2. It stays so (map, D145) | observed: real Java's furnace | `horizon/item` | played:0342a42 the burning time of every item is the same (`facts.py`) | done |
| B9 | A creative tab with 316 things in the original's order | observed: real Java | `horizon/creative_tab` | played:0342a42 both real games: the same things in the same order | done |
| B10 | Recipes for the crafting table and the stonecutter, and what shows them in the recipe book | data: the original's files, in 26.4.1's format | `data/mcwpaths/recipe`, `advancement` | played:0342a42 every recipe the same as in Java (`facts.py`) | done |
| B11 | What each block drops | data: the original's files, in 26.4.1's format | `data/mcwpaths/loot_table` | played:0342a42 every block, and every double slab, asked with four tools beside real Java: the same | done |
| B12 | Models, pictures, names in every language of the original | data: the original's files | `assets/mcwpaths` | played:0342a42 both real games side by side: every block and every item icon the same, to within a few dots. Texts compared by `facts.py` | done |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| serde 1, serde_json 1 | Reads and rewrites the rows of this mod in the tables Horizon has written | Registry crates: a native mod may use them |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B3 | A block's own shape doesn't count for what follows from it: what hangs on it, redstone, light, mobs | `BlockBehaviour.getShape` counts everywhere | not asked |
| B4 | A block with a declared shape is mirrored to its default state | `BlockBehaviour.mirror` leaves it alone | not asked |
| B7 | The recipe book's search looks only in what an item's own file says | Java searches every line the item shows | not asked: the pack is private |

## Speed and threads

- A path runs no code of ours while it lies there. Only a click with a pickaxe or shovel does, and it changes one block.
- The corrected shapes are put in Horizon's tables once, when the game starts. While playing nothing is asked.
- With players far apart `region_blocks` tells each region which blocks have code.
- The search and the grey lines only run while a screen shows them.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| `tools/macaw/shared` is copied into each of the four mods by `generate.py` | A change made in one mod only is overwritten the next time it runs |
