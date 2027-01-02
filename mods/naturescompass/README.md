# Nature's Compass-H

A compass that points to any biome you choose. A port of
[ChaosTheDude's mod](https://www.curseforge.com/minecraft/mc-mods/natures-compass) to Horizon, for Minecraft 26.4.1.

- Make it from a compass, four saplings and four logs.
- Use it to open a list of every biome. Pick one and press Search, or click it twice.
- The needle then points to the nearest one, and the lines at the top left say where it is and how far.
- **Search for Next** looks for another one of the same biome.
- **Teleport** takes you there, if you may use commands.
- Crouch and use it to stop a search and empty the compass.
- In the search box, `$` looks in the tags and `@` in the mods the biomes come from.

The H stands for Horizon. The original is "Nature's Compass" by ChaosTheDude.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. The server and every player need it.

## Settings

`config/naturescompass-common.toml`, for the server:

| Setting | What it does |
| --- | --- |
| `allowTeleport = true` | Whether anybody can teleport to a biome that was found |
| `maxNextSearches = 25` | How often you can search for the next one. 0 turns it off |
| `displayCoordinates = true` | Whether the place and the distance are told |
| `radiusModifier = 2500` | How far it looks: four times this many blocks |
| `sampleSpaceModifier = 16` | How far apart the points are that it looks at: four times this many blocks |
| `biomeBlacklist = []` | Biomes that can't be searched. `*` and `?` stand for any letters |
| `defaultXpLevels = 0` | How many levels a search costs, 3 at most |
| `perBiomeXpLevels = []` | The same for single biomes, such as `"minecraft:deep_dark,3"` |
| `maxSamples = 50000` | How many points it looks at before it gives up |
| `compassDurability = 0` | How many biomes it finds before it breaks. 0 means never |

`config/naturescompass-client.toml`, for each player:

| Setting | What it does |
| --- | --- |
| `displayWithChatOpen = true` | Whether the lines stay while you chat |
| `fixBiomeNames = true` | Writes ForestHills as Forest Hills |
| `overlayLineOffset = 1` | How many lines down they start |
| `overlaySide = "LEFT"` | `LEFT` or `RIGHT` |

## Differences from the original

Five allowed ones. Nothing here was seen in the game yet, so there may be more.

- (B41) `"true"` and `"false"` in quotes in the settings files work. The original stops the game on them.
- (B42) The list takes the new size when the window changes. In the original it keeps its old size until you use the compass again.
- (B43) A Search for Next that finds nothing new always says Not Found. The original can go on saying Searching.
- (B44) Commands can't check what the compass saved, such as `/clear` with only a compass that found something. We wait for Horizon.
- (B45) Each copy of a compass remembers its own found places. In the original copies share them until the world is opened again.
- **Written, not seen in the game yet:** B1, B2, B3, B4, B5, B6, B7, B8, B9, B10, B11, B12, B13, B14, B15, B16, B17, B18, B19,
  B20, B21, B22, B23, B24, B25, B26, B27, B28, B29, B30, B31, B32, B33, B34, B35, B36, B37, B38, B39, B40. The codes match the
  rows in `PORT.md`.
- Biomes have the tags that NeoForge gives them where the original runs, 26.1.2. The biomes that are new in 26.4 have NeoForge's
  tags of 26.4.1.
- It keeps the original's mistakes, such as one search for the whole server. `MOD.md` lists them.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
