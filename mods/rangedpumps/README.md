# Ranged Pumps-H

A pump that empties all the liquid around it. A port of
[Refined Mods' mod](https://www.curseforge.com/minecraft/mc-mods/ranged-pumps) to Horizon, for Minecraft 26.4.1.

- Place the pump above a lake, a lava sea or any other liquid and give it power. It goes down below itself, then around itself in
  bigger and bigger squares, up to 64 blocks away.
- It takes every source it finds and leaves stone in its place, so that nothing flows back.
- Its tank holds 32 buckets. It fills every tank or cauldron beside it by itself, and pipes can take liquid out.
- Use it to read what it's doing. Redstone stops it.
- `config/rangedpumps-server.toml` sets how far and how fast it goes, how much it holds, what it costs, and which block it
  leaves behind.

The H stands for Horizon. The original is "Ranged Pumps" by Refined Mods.

It is a native mod made for one Horizon build, `nightly-2026-12-29-fbf1ec3`. It won't build on another one. The server and
every player need it.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B22) A pump that holds a liquid of a mod you took out is empty. In the original it stops the game.
- (B14) A block name in the settings that can't be one leaves air. In the original it stops the game.
- (B11) A pump on the lowest layer of the world finds nothing and says it's done. In the original it goes on looking below the
  world forever.
- (B25) Liquid that a pipe took stays taken after a restart. In the original it can come back.
- (B24) `"true"` and `"false"` in quotes work in the settings. In the original they stop the game.
- (B3, B6) Not looked at on a screen yet: the tab, the pictures and the translations.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
