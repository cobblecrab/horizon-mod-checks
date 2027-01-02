# Port: Macaw's Trapdoors

- Original: Macaw's Trapdoors 1.1.5, NeoForge, https://www.curseforge.com/minecraft/mc-mods/macaws-trapdoors
- Licence: MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with one mixin: the recipe book's search
- Scope of this version: everything the original does.

## Parts list

Every part of the original's file for 26.1. Its code was read out of that file, because the public source stops earlier
(`MOD.md`). `tools/macaw/generate.py` writes the data, pictures and texts from the file.

| Part | In the original | Covered by |
|---|---|---|
| 195 trapdoors | `init/BlockInit` | B1, B2, B3, B4 |
| 12 prints and the trapdoors' items | `init/ItemInit`, `objects/FuelItemBlock` | B5, B8 |
| The grey line of a print | `objects/ToolTip` | B6 |
| Creative tab | `init/TabInit` | B7 |
| Recipes and what shows them | `data/mcwtrpdoors/recipe`, `advancement` | B10, B12 |
| Loot | `data/mcwtrpdoors/loot_table` | B9 |
| Tags | `data/minecraft/tags` | B2, B8 |
| Models, pictures, languages | `assets/mcwtrpdoors` | B11, B13 |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | 195 trapdoors, in every wood of the game with pale oak, and of metal | observed: the original's code | `horizon/block`, made like Minecraft's own trapdoors | played:0342a42 both real games side by side: every block and every item icon the same, to within a few dots | done |
| B2 | Hardness, resistance, map colour, sounds, light, what burns, which tool | observed: real Java | `horizon/block`, `data/minecraft/tags` | played:0342a42 every number of every state the same as in real Java (`facts.py`) | done |
| B3 | They open by hand, by redstone, under water, and make the sound of their wood. The three metal ones open by redstone only | observed: real Java | the game's own trapdoor | played:0342a42 each of the 195 clicked and powered under the same circumstances in real Java: the same, with their sounds | done |
| B4 | Placed on any side and in any half, turned and mirrored by a structure, with light and redstone passing as in Java | observed: real Java | the game's own trapdoor | played:0342a42 placed from every side, turned, mirrored, hung on, powered and lit beside real Java: no difference | done |
| B5 | 12 prints, crafting ingredients that do nothing by themselves | observed: the original's code | `horizon/item` | played:0342a42 every number of every state the same as in real Java (`facts.py`) | done |
| B6 | A print says in grey that it is a crafting ingredient. Both searches find it by that line | observed: real Java | `told.rs`, `item_tooltip`, mixin `searching` | played:0342a42 both real games: the same line, and the same finds in the creative search. The recipe book's search was typed in ours and finds them; for Java it was only read in the code | done |
| B7 | A creative tab with 207 things in the original's order | observed: real Java | `horizon/creative_tab` | played:0342a42 both real games: the same things in the same order | done |
| B8 | In a furnace a wooden trapdoor burns 300 ticks, a print doesn't burn. The original meant prints to burn, but its code for that is never asked in 26.1.2. It stays so (map, D145) | observed: real Java's furnace | `horizon/item` | played:0342a42 the burning time of every item is the same (`facts.py`) | done |
| B9 | Every trapdoor drops itself. **Different, as decided (map, D106):** the original's pale oak blossom trapdoor drops the dark oak one | observed: real Java | `data/mcwtrpdoors/loot_table` | rule:every_block_drops_itself played:0342a42 each of the 195 broken in both games: only this one differs | adapted |
| B10 | Every recipe shows up in the recipe book once you have what the others of its kind ask for. **Different, as decided (map, D106):** the original forgot 17: the bamboo print, nine mesh trapdoors of the normal woods, both mesh ones of the Nether, and five bark, swamp and barrel ones. They could always be crafted | observed: real Java, 6 tried; the others seen in its files | `data/mcwtrpdoors/advancement/recipes/forgotten` | rule:every_recipe_shows_up_in_the_recipe_book played:0342a42 each one shows up when a player gets the ingredient | adapted |
| B11 | Names in every language of the original. **Different, as decided (map, D106):** the Korean file misses a comma, so in Java all of it is skipped and the names are English. Ours has the comma | observed: real Java's log | `assets/mcwtrpdoors/lang` | rule:every_language_can_be_read_and_everything_has_an_english_name played:0342a42 every text of every other language is the same, and the Korean ones are there (`facts.py`) | adapted |
| B12 | Recipes for the crafting table and the stonecutter | data: the original's files, in 26.4.1's format | `data/mcwtrpdoors/recipe` | played:0342a42 every recipe the same as in Java (`facts.py`) | done |
| B13 | Models, pictures and names | data: the original's files | `assets/mcwtrpdoors` | played:0342a42 both real games side by side: every block and every item icon the same, to within a few dots | done |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| none | | |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B6 | The recipe book's search looks only in what an item's own file says | Java searches every line the item shows | not asked: the pack is private |

## Speed and threads

- The trapdoors run no code of ours. They are the game's own trapdoors with other numbers and pictures.
- The grey line and the search only run while a screen shows them.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| `tools/macaw/shared` is copied into each of the four mods by `generate.py` | A change made in one mod only is overwritten the next time it runs |
