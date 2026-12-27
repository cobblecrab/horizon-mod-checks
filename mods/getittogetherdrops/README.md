# Get It Together, Drops!-H

Dropped items merge into one stack from further apart. A port of
[bl4ckscor3's mod](https://modrinth.com/mod/get-it-together-drops) to Horizon, for Minecraft 26.4.1.

The H stands for Horizon. The original is "Get It Together, Drops!" by bl4ckscor3.

It is a native mod made for one Horizon build, `nightly-2026-12-25-0342a42`. It won't build on another one. Only the
server needs it (or your own game, in single player). Players who join don't.

## Settings

Change them on the mod's page in Options > Mods, or in `config/getittogetherdrops-server.toml` in the game's folder. All
worlds share that file. A world can have its own copy in its `serverconfig/` folder, which then wins. Changes to the
file apply within about a second, and changes on the page within about two, once the game isn't paused.

| Setting | Default | What it does |
| --- | --- | --- |
| `radius` | `2.0` | How many blocks around an item to look for others, from 0.5 to 500. Walls don't matter. 0.5 is normal Minecraft. |
| `checkY` | `true` | Also look that far above and below. `false` is normal Minecraft. |

## Item tags

Add items to these from a data pack:

- `getittogetherdrops:do_not_combine`: never merge.
- `getittogetherdrops:ignored`: merge as in normal Minecraft. Wins over `do_not_combine`.

## Differences from the original

The codes match the rows in `PORT.md`.

- Merging runs just after all items have moved for the tick, not as each one moves. It works out where every item was at
  its turn: 20,000 random ticks gave the same result as Java's rules. An item picked up or destroyed in that same tick
  can no longer merge first (B9). It can't run any earlier, because Horizon doesn't let mods into the middle of its
  item tick.
- An item on its very last tick is searched for just before the tick, so when many items crowd together a different
  neighbour can save it, or in about 1 in 5,000 random cases none does where Java's would (B13).
- The settings page has a slider in steps of 0.1 where the original has a text box. Use the file for finer values.
  Horizon has no text box for mod settings (B12).
- The page changes the shared file, never a world's own copy, and unusable values are corrected only in the shared file.
  Horizon can't write a world's copy (B11, B12).
- Something with an item riding it, sent to another place in the same level by a command, doesn't make that item search
  at once. It searches on its next turn, within 2 seconds. Between levels it works as in Java (B10).
- With Horizon's region ticking on, items in two different regions don't see each other. Regions are several chunks
  apart, so this only matters with a very large radius. An item sent into another region searches there a few ticks
  after it arrives (B14).
- The description of the `ignored` tag shows up in game. The original has a typo there.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which versions it was made from.
