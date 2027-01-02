# Test machines

A small mod for both games that machines of our mods are tested with. It never goes in the pack: only the twin run and the speed
check put it beside the mod they play. A mod asks for it with one line in its `tools/twin/scripts/<mod>/original.toml`:

```toml
helper = "tools/test-machines"
```

| Thing | What it does |
| --- | --- |
| `testmachines:power_tester` | A block. Every tick it offers `push` power to each of its six neighbours, from the side it stands on, and then asks each for `pull` power. `pushed` and `pulled` count all that really went. `amount` and `capacity` are what the block below says it has and holds, -1 when it has no power |
| `testmachines:liquid_tester` | The same with liquid: it pushes water, and pulls whatever the neighbour's first tank holds, in thousandths of a bucket. `amount` and `capacity` are of the first tank below |
| `testmachines:liquid_tank` | Holds 5 buckets of one liquid. Everybody can put in and take out |
| `testmachines:battery` | Holds 10,000. Takes and gives all of it at once. One in a slot |
| `testmachines:slow_battery` | Holds 1,000, takes 30 at a time |
| `testmachines:deep_battery` | Holds 2,000,000,000, so it's never full. For measuring how much charging costs |
| `testmachines:small_battery` | Holds 1,000, and 16 lie in one slot |
| `testmachines:coal_battery` | Holds 10,000 and burns as long as coal |
| `testmachines:ash`, `twig` | Burn 49 and 99 ticks in a furnace |
| `testmachines:jar` | Burns 200 ticks and leaves a glass bottle. 16 lie in one slot |

`push` and `pull` are set with a command, in both games the same: `/data merge block ~ ~1 ~ {push:1000}`. They start at 0,
and then nothing moves. What a battery holds is in the item's `testmachines:energy`.

- `neoforge/` is for the original, on NeoForge 26.1.2. `tools/twin/setup.py` turns it into a jar.
- `horizon/` is for our port. It's built together with it, by Horizon's launcher.

Change something in one? Change it in the other as well, or the twin run compares two different tests.
