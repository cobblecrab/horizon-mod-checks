# Charging Gadgets-H

A station that burns fuel to charge your powered items. A port of
[Direwolf20's mod](https://www.curseforge.com/minecraft/mc-mods/charging-gadgets) to Horizon, for Minecraft 26.4.1.

- Four iron ingots, two redstone, two lapis and a coal block make a Charging Station.
- Put fuel in the slot with the flame. Anything a furnace burns works, and it burns 50 times as fast.
- Put a powered tool or a battery in the other slot. It gets up to 2,500 power a tick.
- The station keeps up to 1,000,000 power, also when you break it and carry it away.
- Other machines can put power in from any side. Nothing can take it out.
- Hoppers bring fuel and items, and take out what lies in it.
- `config/charginggadgets-server.toml` sets how much a station holds.

The H stands for Horizon. The original is "Charging Gadgets" by Direwolf20 and ErrorMikey.

It is a native mod made for one Horizon build, `nightly-2026-12-25-0342a42`. It won't build on another one. The server and
every player need it.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B30) A command that reads a station's saved data shows its two slots as `Items`. The original says `inv`.
- (B32) A stack of fuel that leaves something behind burns one at a time, as in a furnace. The original loses the whole stack.
- (B33) The power bar is right for stations of any size. In the original it's wrong above about 30 million.
- (B3, B5, B23, B24, B25) Not looked at on a screen yet: the creative tab, the pictures and translations, the station's screen,
  and the texts on the bar and on the item.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
