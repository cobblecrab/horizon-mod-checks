# Placebo-H

Shared code for the mods of Shadows_of_Fire, such as Toast Control. On its own it adds three commands for people who make data packs. A
port of [Placebo](https://modrinth.com/mod/placebo) to Horizon, for Minecraft 26.4.1.

- `/placebo hand` shows what the item in your hand is made of.
- `/placebo get_dimension_type` tells which kind of dimension you're in.
- `/placebo serialize_loot_table <table>` writes a loot table to a file.
- Data packs can add brewing recipes in `data/<pack>/placebo/brewing_mixes/` and armour sets in `data/<pack>/placebo/gear_sets/`. Only
  another mod gives those sets to mobs.

The H stands for Horizon. The original is by Shadows_of_Fire, see `NOTICE`.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. The server and every player need it. The two settings in
`config/placebo.cfg` do nothing, in the original either.

## For a mod that needs it

Write `[dependencies] placebo = "^0.1"` in its `horizon-mod.toml`, and `use placebo::...` in its code. `Cargo.toml` stays as it is.

| What you need | Start with |
| --- | --- |
| Things from data packs, with tags | `placebo::registry::Registry`, and `register` |
| Picking one of them by chance | `placebo::weighted` |
| A `.cfg` file | `placebo::cfg::Config` |
| Armour sets, effects and attributes from files | `placebo::gear`, `placebo::effects`, `placebo::step` |
| Something at the end of a tick, or later | `placebo::tasks` |
| Paying with experience | `placebo::xp` |
| Text and tooltips on the screen | `placebo::text_list`, `left`, `color`, `scroll`, `place` |

A mod's `log::info!` and `log::error!` lines come in the game's log as soon as Placebo is there.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B20) The wings and trails of the maker's supporters are left out, with their two keys.
- (B21) The colour `rainbow` doesn't work in a text that you type in a command. Mods can still draw it.
- (B22) A long chat message is one line in the log file, with `\n` where a new line starts.
- (B23) In the file of a loot table a few fields are in the order of the alphabet, not in the order somebody wrote them.
- (B26) `/placebo hand` shows what's in an item in the order of the alphabet, not in the order it was added.
- (B24) When a data pack has a mistake, the log says why in other words.
- (B27) A list without its letter in a settings file (`name <` where `S:name <` belongs) doesn't stop the game. The original stops with an
  error when it saves that file.
- (B28) When `/placebo hand` breaks down in a function of a data pack, the rest of the function still plays, as Horizon does with every
  command. Java leaves the rest out.
- Minecraft itself changed how it writes loot tables, and its own brewing recipes are files now. So the file looks like Minecraft
  26.4.1 wants it, and recipes that a data pack adds are recipes like all others.

Built to be the same as the original, but no mod uses it yet, so nobody has seen it in the game: (B10), (B18), (B19), (B25).

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
