# Test models

A small mod for both games that GeckoLib is tested with, because GeckoLib does nothing by itself. It never goes in the pack: only the
twin run and the speed check put it beside GeckoLib. `tools/twin/scripts/geckolib/original.toml` asks for it with `helper`.

| Thing | What it is |
| --- | --- |
| `testmodels:model` | A block with a controller called `main` |
| `testmodels:mob` | A husk that GeckoLib moves |
| `testmodels:wand` | An item that GeckoLib moves, in the hand or worn on the head |
| `/testmodels WHAT HOW` | Does one thing with one of them, as a mod would |

- WHAT: `block` is the one where the command stands. `mob` is the mob that runs it, `other` any mob or player that gets a model in the
  place of its own, `item` what it has in its main hand, and `worn` what it wears on its head.
- HOW, with the names of a controller: `start`, `find` (GeckoLib finds the controller), `unknown`, `end`, `end_controller`,
  `end_animation`, `end_all`.
- HOW, without a controller: `once`, `loop`, `hold`, `long` (a row of four), `empty`, `still`, `still_long`. `play` does what the file of the
  movement says at the end: **in Java that throws everybody out who sees the thing**.
- HOW, for items: `number` only gives the item its number.

`neoforge/` is for the original, on NeoForge 26.1.2. `tools/twin/setup.py` turns it into a jar. `horizon/` is for our port, and Horizon's
launcher builds it together with it. Change something in one? Change it in the other as well, or the twin run compares two different tests.
