# GuideME-H

Guide books inside the game, with 3D scenes. A port of [GuideME](https://github.com/AppliedEnergistics/GuideME) by Applied Energistics to
Horizon, for Minecraft 26.4.1.

- Other mods and resource packs bring the guides. This mod has none of its own, so alone it does nothing.
- A guide has pages with pictures, recipes, items and small 3D scenes that you can turn and move.
- Hold G on an item in your inventory to open the page about it.
- The magnifying glass searches all pages, in 27 languages.
- `/guidemec <guide> open` opens a guide. Operators can open one for others with `/guideme open` and hand out its book with `/guideme give`.
- For guide writers, alone in a world: `/guideme importstructure`, `exportstructure` and `placeallstructures` load and save buildings for scenes.
- `config/guideme.toml` has five switches. The same ones are in the list of mods, under Config.

The H stands for Horizon. The original is "GuideME" by Applied Energistics.

It is a native mod made for one Horizon build, `nightly-2026-12-29-fbf1ec3`. It won't build on another one. The server and every player
need it.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B86) The settings page is Horizon's own. It saves at once and has no Undo or Reset.
- (B88, B89) The three helpers for guide writers are switched on in a file, `config/guideme-writers.txt`. See below.
- (B90) The tool that turns a guide into a website is left out.
- (B91) Other mods can add a guide, open it and add tags in a line of text (`guideme::api`). Other kinds of content by code, such as
  recipes and indexes, aren't there yet.
- (B95, B106) A page or a link that can't be read only breaks itself. In Java a page can switch off all resource packs.
- (B96, B97, B98, B113) Searches that find nothing in Java work here: pages with `</B>` in their text, the game in Finnish, `*` with very long
  pages, and small words such as "the".
- (B99) Search results that fit equally well stand in the order of their names.
- (B100) A guide over another mod's own screen doesn't lead back there.
- (B102) Large items are sharper, and the stars of End portals and gateways in scenes look a little different.
- (B103) On Linux the window to pick a file needs one of six usual programs, such as zenity or kdialog.
- (B105, B110) A link can lead to a place on its own page, and a picture can be a link.
- (B107, B112) Giving a guide to several players says so, and the narrator doesn't call every search "AE2".
- (B108, B109) A guide's own colors aren't swapped, and the buttons beside a scene say what they do.
- (B111, B114) Code keeps its empty lines and its width.
- (B115, B117) Animals in scenes stand still, and a goat looks forward. In Java they jump back and forth between two poses, and a goat looks over
  its back.
- (B119) Armour and saddles on animals in scenes are whole. In Java parts of them are missing.
- (B118) Deleting a translated page from a writer's folder brings back the page in the guide's own language.
- (B116) A writer's folder that doesn't exist is only named in the log. In Java that switches off all resource packs.
- (B125) `/clear` and `/execute if items` with a guide name that can't be, such as `a:b:c`, find nothing. In Java red text says what is wrong.
- (B126) With regions on, giving a guide to players far apart writes a line for each group, and a command that names two players far apart finds
  nobody. Horizon's own `/give` does the same.
- (B127) What you type on a sign after a guide opened over it is saved, when you play alone or host the world.
- (B129) The buttons beside a scene stay out of the bar with the title when you scroll.
- Not tried yet: the windows to pick a file on Windows and Mac.

## For guide writers

Put these lines in `config/guideme-writers.txt` and start the game. The names are those of the original's start options, also with `-D` in front.

```
guideme.my_pack.my_guide.sources=/home/me/my_guide
guideme.showOnStartup=my_pack:my_guide!my_pack:index.md#a-place
guideme.validateAtStartup=my_pack:my_guide,my_pack:another
```

- `sources`: the pages in this folder go before those of the pack. Saved changes show at once in the open guide, a changed picture with the next
  change of the page. `guideme.my_pack.my_guide.sourcesNamespace` is for a folder with pages of another namespace.
- `showOnStartup`: opens this guide in front of the title screen. The page behind `!` needs its namespace.
- `validateAtStartup`: puts all pages from the folder together once and writes what is wrong with them in the log.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which versions it was made from.
