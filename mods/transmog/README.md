# Transmog-H

Makes your gear look like something else, without changing what it does. A port of
[Hidoni's mod](https://www.curseforge.com/minecraft/mc-mods/transmog) to Horizon, for Minecraft 26.4.1.

- Build a **transmogrification table**. Put in an item, the item it should look like and an amethyst
  shard. One shard is enough for three changes, and the look item stays yours.
- With a **void fragment** as the look, the item isn't drawn at all.
- Put only the changed item in the table to get its own look back.
- The tooltip says what an item was made to look like.

The H stands for Horizon. The original is "Transmog" by Hidoni.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. The server and every player need it.

## Settings

In `config/transmog.json`, and in Options > Mods.

| Setting | Values | What it does |
| --- | --- | --- |
| `renderOption` | `OFF`, `IN_WORLD`, `EVERYWHERE` | Where the looks are drawn. `EVERYWHERE` is in windows too |
| `tooltipDetailLevel` | `NONE`, `MINIMAL`, `FULL` | How much the tooltip tells about the look |
| `pvpDisableDuration` | 0 to 120 | For how many seconds looks are away after a fight with a player. 0 is off |

## Differences from the original

The codes match the rows in `PORT.md`.

- (B24) The settings are on Horizon's own page for mods. It saves each change at once and has no Cancel. It shows 0 where the
  original shows "OFF", and has no explanation for each choice.
- (B22) An item that looks like one with a hidden tooltip doesn't stop the game. The maker mended that in 1.8.1.
- (B28) The number kept inside a look never changes by itself, and two looks with different numbers don't stack. Only
  commands show it.
- (B29) Treasure, recipes and item modifiers of a data pack that give an item with a look always work. In the original they are
  missing after every start of the server, until a `/reload`.
- (B30) Food that looks like a void fragment throws no crumbs when you eat it. The original throws black and purple squares.
- (B31) Two looks that hide the same tooltip lines in another order don't stack. Only commands show it.
- (B27) A changed ring or belt in a Curios slot is drawn on your body as what it looks like. The original wants that too, but it
  stopped working in May 2025. When it looks like something that nobody wears, such as an apple, nothing is drawn.

Built to be the same as the original, but nobody has seen it in the game yet:
(B1), (B2), (B3), (B4), (B5), (B6), (B7), (B8), (B9), (B10), (B11), (B12), (B13), (B14), (B15), (B16), (B17), (B18),
(B19), (B20), (B21), (B23), (B25), (B26).

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
