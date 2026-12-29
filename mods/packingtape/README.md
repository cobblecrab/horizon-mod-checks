# Packing Tape-H

Pack up a chest or machine with everything in it, and move it. A port of
[gigaherz's mod](https://www.curseforge.com/minecraft/mc-mods/packing-tape) to Horizon, for Minecraft 26.4.1.

- One slime ball, one string and one paper make a roll of tape. It lasts eight times.
- Sneak and use it on a chest, furnace, barrel or most other blocks that keep something. It becomes a package. That takes one
  paper from your inventory.
- Break the package, carry it, and place it somewhere else. Use it to get the block back, turned to where you stood.
- Beds, signs, spawners, banners, heads and some more can't be packed.
- `config/packingtape-server.toml` sets how long a roll lasts, whether it takes paper, and how much a package can hold.

The H stands for Horizon. The original is "Packing Tape" by gigaherz (David Quintana).

It is a native mod made for one Horizon build, `nightly-2026-12-25-0342a42`. It won't build on another one. The server and
every player need it.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B14) Packing always takes one paper. The original takes two when you hold some in your off hand,
  unless that is your last one.
- (B34) `consume_paper = "false"` in quotes works. In the original it stops the game while it starts.
- (B17) A used roll also carries `max_stack_size: 1`. You only see it in `/data`. A roll that got damage from a command, and
  nothing else, stacks with others like it.
- (B29) A package made by a command with a block but no contents is empty at once. In the original `/data` gives an error
  until the next start.
- (B30) A package with a machine of a mod that is gone forgets it, as in the original. In a chest that happens when a player
  takes it out, not when the chest loads.
- (B33) A package with `unpacking=true`, which only a command can make, can't be built over.
- (B5, B31) Not looked at on a screen yet: the pictures, the translations and the text on a package.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
