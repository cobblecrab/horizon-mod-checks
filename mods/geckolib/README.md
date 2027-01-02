# GeckoLib-H

Moving 3D models for mobs, machines, items and armour. On its own it does nothing you can see: other mods draw with it. A port of
[GeckoLib](https://modrinth.com/mod/geckolib) to Horizon, for Minecraft 26.4.1.

- It reads the same model, animation and picture files as the original, so a mod brings its files along unchanged.
- It plays the movements, also those a server starts, and mixes them the way the original does.

The H stands for Horizon. The original is by Gecko, Tslat and others, see `NOTICE`.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. The server and every player need it.

## For a mod that needs it

Write `[dependencies] geckolib = "^0.2"` in its `horizon-mod.toml`, and `use geckolib::...` in its code. `Cargo.toml` stays as it is.

| What moves | Start with |
| --- | --- |
| A block | `geckolib::block::Blocks` |
| A mob, or something thrown | `geckolib::entity::Entities`; `Entities::replace` for a mob of the game |
| An item | `geckolib::item::Items`, and `geckolib:geckolib` as its special model |
| Armour | `geckolib::armor::Armor` |
| Anything else | `geckolib::object::Objects` |

How it looks is a `geckolib::render::Renderer`, what goes over it a `geckolib::layers::Layer`, how it moves an
`AnimationController`. `geckolib::network` starts a movement from the server.

Two things are in the file of the mob's own type and not in the code: `shadow_radius` and `minecraft:scale`. Its name is seen from
256 blocks by itself, as in the original.

Sounds that an animation file names are played with `AnimationController::on_sound(geckolib::sounds::auto_play)`.

In the original a mob answers formulas about itself, such as `query.health`. Here your mod answers them, in `Subject::query`. What it
doesn't answer is 0.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B30) A file or a mod with a mistake that stops the original's game only stands still here, and the log says why.
- (B31) `query.actor_count` gives the same number as the original, but for a few special things at the edge of the picture, such as the
  beam of a guardian or a mob on a lead.
- (B32) A whole model drawn as a glowing layer shows its nearest side. In the original it's by chance which side is in front.
- (B33) Tiny differences in light: see-through items, stretched items, and edges of flat parts that flicker.
- (B34) Two equal items move in step until a mod gives them a number, and keep moving when they change place. In the original
  each starts over at every change of place.
- (B35) Two items with different numbers don't stack, and half of a stack keeps the number.
- (B36) Left out, because none of the mods we looked at uses them: ordinary armour on the bones of a model, armour with parts you
  can dye one by one, blocks that hang on a held item, and the events with which one mod changes another one's models.
- (B37) Mobs and armour with the Glowing effect get a line around them, like every other mob. The original leaves it out by mistake.
- (B40) When a server starts a movement that should end as its file says, nothing happens and the log says why. The original throws out
  everybody who sees the thing.
- (B41) A sound in an animation file that can't be read isn't played, and the log says so. The original stops the game.

Built to be the same as the original, and compared with the original's own answers, but not looked at one by one in the game:
(B4), (B6), (B7), (B9), (B10).

Built to be the same as the original, but nobody has seen it in the game yet: (B26), (B27), (B39), (B43), (B45).

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
