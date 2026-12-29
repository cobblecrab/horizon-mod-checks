# imfast-H

The server no longer pulls you back for moving very fast. A port of
[Gabriel-Hiss's mod](https://modrinth.com/mod/im-fast) to Horizon, for Minecraft 26.4.1.

- On foot, flying or gliding, you can go as fast as your game takes you.
- The same for a boat, a horse, a happy ghast or anything else you steer.
- There is nothing to set up, and the world's own rules stay as they are.
- You still can't end up inside a block.

The H stands for Horizon. The original is "imfast" by Gabriel-Hiss.

It is a native mod made for one Horizon build, `nightly-2026-12-25-0342a42`. It won't build on another one. Only the
server needs it (or your own game, in single player). Players who join don't.

**For whoever runs a server:** these limits also stop some cheats. Without them, a changed game can walk through walls, as with the
original in Java. Horizon's own cheat detector still writes very fast players to `logs/anticheat.log`. As it comes, it only writes. Set
stricter, it may stop them.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B12) In one step of many blocks you fly past fire, lava, an End portal, a tripwire or a far cactus. In Java they still catch you.
  Horizon only looks where you land, also without this mod. A Nether portal only differs in creative mode: in survival both games let
  you pass.
- Written but not tried in the game yet: your own single-player world, for getting past something you can't walk through (B9).

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which versions it was made from.
