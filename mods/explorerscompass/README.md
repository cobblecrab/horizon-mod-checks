# Explorer's Compass-H

A compass that finds any structure you choose. A port of
[ChaosTheDude's mod](https://modrinth.com/mod/explorers-compass) to Horizon, for Minecraft 26.4.1.

The H stands for Horizon. The original is "Explorer's Compass" by ChaosTheDude (MattCzyr).

It is a native mod made for one Horizon build, `nightly-2026-12-29-fbf1ec3`. It won't build on another one. The server and every
player need it.

## How to use it

- Make it from a compass, four cobwebs and four cracked stone bricks.
- Use it to open a list of structures. Pick one and press Search, or search for its whole group.
- The needle then points to it, and the screen says how far it is.
- Use it while crouching to empty it.

## Settings

The original has no settings page, so this has none either. The files are in the game's `config/` folder, with the original's names.
Changes apply while the game runs.

`explorerscompass-common.toml` is for the server:

| Setting | Default | What it does |
| --- | --- | --- |
| `allowTeleport` | `true` | Shows a Teleport button to operators, and in single-player worlds with commands |
| `maxNextSearches` | `100` | How often you can search for the next one. 0 takes the button away |
| `displayCoordinates` | `true` | Shows the coordinates and the distance |
| `maxRadius` | `10000` | How many blocks away it searches |
| `structureBlacklist` | empty | Structures that aren't in the list. `*` and `?` can be used |
| `defaultXpLevels` | `0` | Levels a search costs, up to 3 |
| `perStructureXpLevels` | empty | Levels for one structure, such as `minecraft:mansion,3` |
| `maxSamples` | `100000` | How many places it looks at before it gives up |
| `compassDurability` | `0` | After how many finds it breaks. 0 is never |

`explorerscompass-client.toml` is for each player:

| Setting | Default | What it does |
| --- | --- | --- |
| `displayWithChatOpen` | `true` | Keeps the text on the screen while the chat is open |
| `translateStructureNames` | `true` | Uses translated names where there are any |
| `overlayLineOffset` | `1` | How many lines down the text begins |
| `overlaySide` | `LEFT` | `LEFT` or `RIGHT` |

## Differences from the original

- When the game's window changes size, the list of structures stays. In the original it goes away until you use the compass again
  (B48, D106).
- `"true"` and `"false"` in quotes in a settings file work like `true` and `false`. In the original they stop the game (B49, D106).
- A command that looks at what a compass found, such as `/execute if items` or `/clear` with `[explorerscompass:compass_state=2]`, gives an
  error. Horizon can't do that yet (B50, D106).
- Every copy of a compass remembers its own places. In the original, copies share what they found (B51, D106).
- When a command takes a compass away while it searches, the server's log has two extra lines (B52, D106).

The other bugs of the original that we know of are in it too, on purpose: `MOD.md` lists them.

Most of the parts below were played beside the original: on servers by programs, and the window, the needle and the text on the screen in
both real games next to each other. `TESTING.md` says which steps nobody has played by hand. What the narrator reads, and a game for one
player that stands still behind the list, weren't compared with Java in the play test. The codes match the rows in `PORT.md`:

B1, B2, B3, B4, B5, B6, B7, B8, B12, B13, B14, B15, B16, B18, B19, B21, B24, B25, B26, B27, B28, B29, B30, B31, B32, B33, B34,
B35, B36, B37, B38, B39, B40, B41, B42, B43, B44, B45, B46, B47.
