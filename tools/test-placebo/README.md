# Test mod for Placebo

Placebo does nearly nothing by itself: other mods call it. This small mod for both games calls each part and says what came out, so the
twin run can compare it. It never goes in the pack. `helper = "tools/test-placebo"` in Placebo's `original.toml` puts it beside Placebo.

`/pt ask <what> [text]` answers in one line, and `/pt to <who> <what> [text]` does something to somebody.

| What | What it shows |
| --- | --- |
| `ask sets`, `ask things` | Everything in the gear sets, and in a registry of this mod's own with two kinds of files, weights, dimensions and tags |
| `ask tag T`, `ask holder ID` | What is in a tag of gear sets, and whether an id is there now |
| `ask pick SEED LUCK [#TAG or IDS]`, `ask pick_things SEED LUCK DIMENSION` | 20 picks by chance |
| `ask task NAME DELAY TIMES`, `ask broken NAME DELAY`, `ask told NAME` | A task at the end of ticks, one that fails, and at which ticks after it was handed in it ran |
| `ask landed X Y Z` | The anvils that Placebo said landed there |
| `ask step JSON` | A number that goes up in steps |
| `ask settings`, `ask file PATH`, `ask files FOLDER` | What it read from `config/placebotest.cfg`, a file in the game's folder, and the names in a folder, with N for numbers |
| `to WHO gear ID`, `gear_of SEED TAG`, `modify JSON`, `effect JSON` | A set, one of a tag, a change of an attribute and an effect on somebody |
| `to WHO pay N` | Takes experience, and says how much there was before and after |
| `to WHO held` | The name of what is held, worked out twice in a row, and how often that really happened |
| `to WHO window`, `to WHO clicked` | Opens a window with buttons, and which ones were clicked |

Change something in one half? Change it in the other as well, or the twin run compares two different tests.
