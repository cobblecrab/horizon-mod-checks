# Lithostitched-H

Lets mods add landscapes, structures and ores to the world. A port of
[Apollo's mod](https://modrinth.com/mod/lithostitched) to Horizon, for Minecraft 26.4.1.

By itself it only gives shipwrecks more kinds of wood. Other mods and data packs need it to:

- put new biomes, ores, trees, creatures and buildings in the world without getting in each other's way
- change how the ground is shaped and painted
- change the blocks, rooms and chests of the game's own buildings
- give a building, a biome or a dimension its own sky and fog

The H stands for Horizon. The original is "Lithostitched" by Apollo.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. The server and every player need it.

## Settings

In `config/lithostitched.json`, read when the game starts.

| Setting | At first | What it does |
| --- | --- | --- |
| `breaks_seed_parity` | `true` | Shipwrecks come in more kinds of wood. The same seed then gives other ships than the game alone |
| `log_debug_messages` | `false` | More lines in the log |
| `enable_debug_suite` | `false` | A few odd things to try the mod with, such as islands in the sky. Every player becomes a spectator |

## Differences from the original

The codes match the rows in `PORT.md`.

- (B4) A mistake in a data file is named in the log and that file is left out. The original stops the world.
- (B46) Four mistakes that crash the original while it makes land do no harm here.
- (B47) `"true"` and `"false"` in quotes in the settings file count.
- (B35) The sky in such a building also changes with exactly 5 or 10 dimensions. In the original it hardly ever does.
- (B36) A building that got its own sky from another mod is still found by the game. In the original it isn't.
- (B37) Three small things in such a building keep their usual look: night vision, the sky below the world and dripstone drops.
- (B40) A biome with its own time of day follows it in everything but four tiny things, mostly sounds right at its border.
- (B48) Two such biomes may have different rules. The original's world then doesn't open.
- (B49) Players always see such a biome's sky. In the original they sometimes don't.
- (B50) A biome that a data file adds to one world stays in that world. In the original it can also turn up in another.
- (B51) Blocks that a data file changes in one kind of building stay in that kind. In the original other buildings can change too.

Built to be the same as the original, but only tested by our own programs, not played through by a person:
(B1), (B2), (B3), (B5), (B6), (B7), (B8), (B9), (B10), (B11), (B12), (B13), (B14), (B15), (B16), (B17), (B18), (B19), (B20),
(B21), (B22), (B23), (B24), (B25), (B26), (B27), (B28), (B29), (B30), (B31), (B32), (B33), (B34), (B38), (B39), (B41), (B42),
(B43), (B44), (B45).

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
