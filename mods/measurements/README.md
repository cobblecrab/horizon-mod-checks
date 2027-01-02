# Measurements-H

A tape measure to see how far things are apart. A port of
[Mrbysco's mod](https://www.curseforge.com/minecraft/mc-mods/measurements) to Horizon, for Minecraft 26.4.1.

- Use the tape measure on a block to begin, and on another one to finish. A box shows the space from the first to the last block, with its
  length, height and width as numbers beside it.
- One corner of the box shows the directions: red for x, green for y and blue for z.
- Make as many boxes as you like. Crouch and use the tape to take the last one away. Put the tape away and they are all gone.
- Only you see your boxes.
- Craft it from grey wool, yellow wool and an iron ingot. It's in Tools & Utilities.
- `config/measurements-client.toml` sets the colours, the size of the numbers and how thick the lines are. The same settings are in the
  list of mods, under Config.

The H stands for Horizon. The original is "Measurements" by Mrbysco.

It is a native mod made for one Horizon build, `nightly-2026-12-29-fbf1ec3`. It won't build on another one. The server and every player
need it.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B22) The settings page is Horizon's own. It has sliders where the original has boxes to type a number in, saves at once, and has no
  Undo or Reset. The settings file takes any number the original takes.
- (B12) On the block you look at, the game's black outline and the box share the same edges. In Java some black dots show through the
  yellow line. In ours the line is whole.
- (B23) Very far from the middle of the world Java's numbers drift off their lines, by up to a block at 10 million blocks. Ours stay.
- Written but not seen in the game yet: the lines come one picture after the numbers (B15), as in Java. That is too short to see.
- Tried with a second player beside the first. Not tried yet: a server with many players.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which versions it was made from.
