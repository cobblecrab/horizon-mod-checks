# Toast Control-H

You decide which pop-ups come in the corner of your screen, where, how many and how they look. A port of
[Toast Control](https://modrinth.com/mod/toast-control) to Horizon, for Minecraft 26.4.1.

- As it comes, pop-ups of advancements, recipes and the tutorial are gone. Messages of the game itself still come.
- What does come has a half see-through background.
- The key **J** takes away all that's there.

The H stands for Horizon. The original is by Shadows_of_Fire, see `NOTICE`.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. Only you need it, not the server. It needs Placebo-H.

## Settings

In `config/toastcontrol-client.toml`. A change counts at once.

| Setting | What it does |
| --- | --- |
| `advancements`, `recipes`, `tutorial` = true, `system` = false | `true` hides that kind |
| `global_vanilla`, `global_modded`, `global` = false | Hides all of Minecraft's own, all of other mods, or everything |
| `blocked_classes` = [] | Hides kinds by their Java name, such as `"net.minecraft.client.gui.components.toasts.SystemToast"` |
| `force_time` = 0 | Keeps each at least this many frames on the screen, 4000 at most |
| `translucent` = true, `transparent` = false | Half see-through, or no background at all |
| `toast_count` = 3 | How many at once, 1 to 7 |
| `x_offset`, `y_offset` = 0 | Moves them right and down |
| `no_slide` = false | They're there at once |
| `start_left`, `top_down` = false | On the left, or coming from above |
| `print_classes` = false | Writes the kind of each pop-up in the log |

The song that plays can't be hidden, as in the original.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B3) Every pop-up that another mod makes counts as "from a mod". In Java one that looks just like Minecraft's own counts as Minecraft's.
- (B5) For a pop-up of another mod, `print_classes` only tells that it is one.
- (B16) `"true"` and `"false"` in quotes work. The original stops the game on them.
- (B23) Horizon puts one more heading with the mod's name above its key in Controls, and the list of mods has a page with that key. Allowed by the pack owner (map, D161).
- (B24) A number or another typing mistake in `blocked_classes` is skipped, and the log says so. The original stops the game on it.
- (B25) A settings file that isn't saved as UTF-8 is ignored without a word, as Horizon does for every mod. The original warns in the log and
  writes a fresh one.
- (B26) A settings file with a section in double brackets, and a setting of that section typed again elsewhere, is replaced by the usual one.
  The old one is kept as a copy. The original stops the game on it.
- (B27) The log also warns about a name in `blocked_classes` that is a part of Minecraft but no pop-up. The original says nothing then.
- (B28) A settings file with `nan` in place of a number is saved once. The original saves it again and again.
- (B29) When the settings file has a mistake and can't be saved, ours uses the mended settings and the original the ones from before. When a
  folder has the name of the safety copy, ours makes no copy.

Built to be the same as the original, but nobody has seen it in the game yet: the sounds (B19), and a song together with other pop-ups
(B21).

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
