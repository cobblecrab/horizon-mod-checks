# Port: Macaw's Fences and Walls

- Original: Macaw's Fences and Walls 1.2.1, NeoForge, https://www.curseforge.com/minecraft/mc-mods/macaws-fences-and-walls
- Licence: MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with six mixins: the recipe book's search, players far apart, true shapes, and three for what barbed wire hurts
- Scope of this version: everything the original does.

## Parts list

Every part of the original's file for 26.1. Its code was read out of that file, because the public source stops earlier
(`MOD.md`). `tools/macaw/generate.py` writes the data, pictures and texts from the file.

| Part | In the original | Covered by |
|---|---|---|
| 188 blocks and their items | `init/BlockInit`, `init/ItemInit` | B1, B2, B3, B4 |
| Hedges | `objects/FenceHitbox` | B4 |
| Metal fences | `objects/MetalFence`, `objects/MetalFenceMiddle` | B5 |
| Curved and metal gates | `objects/DoubleGate` | B6, B7 |
| The other gates | the game's own `FenceGateBlock` | B8, B14 |
| Barbed wire and spikes | `objects/WiredFence`, `objects/StoneWiredFence`, `init/DamageInit` | B9 |
| Grey lines | `util/StackableTooltip`, `util/FuelItemBlockStackable` | B10 |
| Fuel | `objects/FuelItemBlock` | B11 |
| Creative tab | `init/TabInit` | B17 |
| Recipes and what shows them | `data/mcwfences/recipe`, `advancement` | B12, B13, B18 |
| Loot and tags | `data/mcwfences/loot_table`, `data/*/tags` | B16, B2 |
| Models, pictures, languages | `assets/mcwfences` | B19 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | 188 fences, walls, hedges and gates | observed: the original's code | `horizon/block` | played:0342a42 both real games side by side: 901 pictures of blocks and every item icon the same, to within a few dots | done |
| B2 | Hardness, resistance, map colour, sounds, which tool: those of the block each is made of. Every gate sounds like wood, also one of stone. A pickaxe is quick on hedges and curved gates too | observed: real Java | `horizon/block`, `data/minecraft/tags` | played:0342a42 every number of every state the same as in real Java (`facts.py`) | done |
| B3 | What a fence, wall or hedge joins, and what joins it | observed: real Java | the template `minecraft:oak_fence`, `metal.rs` | played:0342a42 13 kinds beside about 70 blocks, both orders: the same, apart from honey, where 26.4.1's own fences differ from 26.1.2 too | done |
| B4 | Shapes: as high as a block to look at, and too high to jump over. Hedges are thicker. What stands or hangs on them, redstone, light and mobs follow the shape | observed: real Java, every state asked (`tools/macaw/Shapes.java`) | `shapes.rs`, mixin `true_shapes` | played:0342a42 the tables of the running game are the same as the original's for all 6,160 states. A zombie walks around 103 kinds, or stays behind them, the same way (fbf1ec3) | done |
| B5 | Metal fences stack: a middle piece turns into one when another stands on it | observed: real Java | `metal.rs` | played:0342a42 placed by hand and broken again in every order: the same | done |
| B6 | Curved and metal gates open together with every gate of their kind that touches them, up, down and beside | observed: real Java | `gate.rs` | rule:every_gate_that_touches_goes_along_and_no_other played:0342a42 stacks of many sizes: the same | done |
| B7 | Which side the hinge is on follows from where you click and from what stands beside it | observed: real Java | `gate.rs` | rule:the_hinge_is_on_the_side_of_the_click played:0342a42 every gate placed from every side: the same | done |
| B8 | The other gates open by hand and by redstone, with the sounds of their wood | observed: real Java | the template of each wood's fence gate | played:0342a42 all 39 of them: the same | done |
| B9 | Wired fences and spikes hurt what is in them by 2, as a cactus does by 1 | observed: real Java | `wired.rs`, mixins `wired_cells`, `wired_carts`, `wired_crystals` | played:0342a42 mobs, players with and without armour, items, boats, minecarts, crystals and orbs, tick by tick: the same. 33 kinds of mobs over 60 ticks: the same (fbf1ec3) | done |
| B10 | Metal fences and tall gates say in grey that they can be stacked. Both searches find them by it | observed: real Java | `told.rs`, `item_tooltip`, mixin `searching` | played:0342a42 both real games: the same lines, and the same finds in the creative menu and the recipe book | done |
| B11 | Fuel: wooden fences and gates burn 300 ticks, also the gates of stone and metal. Hedges don't burn. The maker meant 50 for all of wood or leaves. It stays like real Java (map, D145) | observed: real Java's furnace | `horizon/item` | played:0342a42 the burning time of every item is the same (`facts.py`), and all 188 in a real furnace | done |
| B12 | A recipe shows up in the recipe book with its material. In the original any item shows all 184, because its files use a word that Minecraft gave up (map, D155) | data: the original's files; observed: real Java | `data/mcwfences/advancement` | played:0342a42 an oak log shows 8 recipes, leaves 11, iron 19, deepslate 10. In Java dirt shows all of them | adapted |
| B13 | 4 recipes that the original forgot show up too: cherry hedge, pale oak hedge, modern deepslate wall, deepslate railing wall (map, D106) | observed: real Java | `data/mcwfences/advancement` | host:every_recipe_shows_up_in_the_recipe_book | adapted |
| B14 | Water leaves an open wooden gate alone. In the original on 26.1.2 it breaks it. 26.4.1 keeps everything in its list of fence gates (map, D106) | observed: real Java | `data/minecraft/tags` | played:0342a42 two kinds of gate, open and closed, beside real Java | adapted |
| B15 | Pistons, turning and mirroring | observed: real Java | the templates, `gate.rs` | played:0342a42 36 pushes and 192 turns and mirrors: the same, apart from B14 | done |
| B16 | What each block drops | data: the original's files, in 26.4.1's format | `data/mcwfences/loot_table` | played:0342a42 every block with four tools beside real Java: the same | done |
| B17 | A creative tab with 188 things in the original's order | observed: real Java | `horizon/creative_tab` | played:0342a42 both real games: the same things in the same order | done |
| B18 | Recipes for the crafting table and the stonecutter | data: the original's files, in 26.4.1's format | `data/mcwfences/recipe` | played:0342a42 every recipe the same as in Java (`facts.py`) | done |
| B19 | Models, pictures, names in every language of the original | data: the original's files | `assets/mcwfences` | played:0342a42 both real games side by side. Texts compared by `facts.py` | done |
| B20 | Rain and snow stop at the top of an open highley, pyramid or curved gate. **Different, as decided (map, D106):** in the original they fall through it. 26.1.2 asks each state, 26.4.1 a list of blocks | observed: real Java, the game's own height for rain. Real rain wasn't looked at | `data/minecraft/tags` | played:fbf1ec3 the height for rain above open and closed gates | adapted |
| B21 | Fire doesn't burn any of them, wood and hedges too | observed: real Java, 20 of each beside a fire for ten minutes | `lib.rs` (`fire_odds`) | played:fbf1ec3 `fire beside each of them`, all 188 beside real Java | done |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| serde 1, serde_json 1 | Reads and rewrites the rows of this mod in the tables Horizon has written | Registry crates: a native mod may use them |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B4 | A block's own shape doesn't count for what follows from it: what hangs on it, redstone, light, mobs | `BlockBehaviour.getShape` counts everywhere | not asked |
| B9 | A block isn't told about boats, minecarts, end crystals and experience orbs in it | `BlockBehaviour.entityInside` hears of everything | not asked: the pack is private |
| B9 | A block can hurt only with a damage of no kind while something is in it | `Entity.hurt` takes any | not asked: the hurting waits for the end of the same tick of that world or region |
| B10 | The recipe book's search looks only in what an item's own file says | Java searches every line the item shows | not asked: the pack is private |

## Speed and threads

- A fence runs no code of ours while it stands there. Code runs when one is placed, when its neighbour changes, or when a gate is clicked.
- Barbed wire runs code only for what is in it. Boats, minecarts, end crystals and orbs look in the few blocks they touch, each tick.
- What was hurt is written down by the region it stands in, for itself, and is hurt when that region has had its tick. Nobody waits for another.
- The corrected shapes are put in Horizon's tables once, when the game starts. While playing nothing is asked.
- With players far apart `region_blocks` tells each region which blocks have code.
- The search and the grey lines only run while a screen shows them.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| `tools/macaw/shared` is copied into each of the four mods by `generate.py` | A change made in one mod only is overwritten the next time it runs |
