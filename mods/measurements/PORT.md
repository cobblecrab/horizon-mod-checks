# Port: Measurements

- Original: Measurements 4.0.0, NeoForge 26.1, https://www.curseforge.com/minecraft/mc-mods/measurements
- Licence: MIT -> publishable with credit (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with two changes to the game itself: its debug lines, and what the crosshair is on at the start of a tick
- Scope of this version: everything the original does

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The tape measure | `TapeItem`, `MeasurementRegistry` | B1, B2, B3, B4, B5, B6, B17 |
| The list of boxes | `BoxHandler`, `ClientClass`, `ClientHandler` (`PlayerTickEvent.Post`, `RenderLevelStageEvent.AfterTranslucentBlocks`; its `registerRenderPipeline` is empty) | B7, B8, B9, B10 |
| The box and its numbers | `MeasurementBox` | B11, B12, B13, B14, B15, B23 |
| Boxes go when a player joins or leaves | `LoginHandler` (`ClientPlayerNetworkEvent.LoggingIn` and `LoggingOut`) | B16 |
| Settings | `MeasurementConfig`, `LineColor`, `TextColor`, `MeasurementConfigHandler` (`ModConfigEvent.Loading` and `Reloading`, which only write a line for the maker) | B19, B20, B21 |
| The settings page | `MeasurementsNeoForge` (`ConfigurationScreen`) | B22 |
| Creative tab | `MeasurementsNeoForge` (`addTabContents`, `BuildCreativeModeTabContentsEvent`) | B17 |
| Recipe, its unlocking, model, pictures, names | `src/generated`, `MeasurementsDataGen` (`GatherDataEvent.Client`), `assets/measurements` | B17, B18 |
| `tape_measure2.png` | `assets/measurements` | not needed: nothing in the original uses it. It is in our files too |
| Loader start-up and its helpers | `CommonClass`, `Constants`, `Services`, `IPlatformHelper`, `NeoForgePlatformHelper`, `RegistrationProvider`, `RegistryObject`, `NeoForgeRegistrationFactory` | not needed: Horizon's own calls do this |
| The Fabric version | `fabric/` | not needed: All the Mods 11 has the NeoForge one |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

"Both real games" means: the same clicks in a window of the real Java game with the original and in one of Horizon with ours, and the
pictures compared dot by dot. That was a try while building, with one player. The twin run only plays what a server knows of the mod: B4 to B6, B17 and B18.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | Used on a block, the tape begins a box there. Used again, it finishes it. A box holds both blocks | observed: original source (`TapeItem.useOn`) | part `TapeMeasure`, `tape.rs` | played:0342a42 both real games | done |
| B2 | Measuring doesn't swing the arm, and the other hand doesn't get its turn | observed: original source (`FAIL`) | part `TapeMeasure` | played:0342a42 both real games: no swing, and a stone in the other hand isn't placed | done |
| B3 | Crouching and using it on a block takes the last box away, also an unfinished one, and swings the arm. With no boxes left only the arm swings | observed: original source (`undo`) | part `TapeMeasure`, `tape.rs` | played:0342a42 both real games | done |
| B4 | A block with its own use, such as a chest, goes first unless the player crouches | vanilla: `ServerPlayerGameMode.useItemOn` | Horizon | played:0342a42 both real games: a chest opens and no box begins; crouching takes a box away | done |
| B5 | It works from either hand. What the main hand can do goes first | observed: original source; vanilla: the main hand's use comes first | part `TapeMeasure` | played:0342a42 both real games: from the off hand, and a stone in the main hand is placed | done |
| B6 | In adventure mode and beyond the world border it does nothing | vanilla: `mayBuild`, `mayInteract` | Horizon | played:0342a42 both real games | done |
| B7 | An unfinished box follows the block under the crosshair, each tick. The sky or a mob in the way leaves it as it was, also a mob that is too far to hit | observed: original source (`ClientClass`); vanilla: `LocalPlayer.pick` | mixin `aimed_at`, `tape.rs` | played:0342a42 both real games: ground, sky, a pig near and one too far to hit | done |
| B8 | It also follows while a screen is open | observed: played in Java | mixin `aimed_at` | played:0342a42 both real games: moved by a command with the inventory open | done |
| B9 | All boxes go as soon as neither hand holds the tape | observed: original source (`onPlayerTick`) | `player_tick_post` | played:0342a42 both real games: another slot and back | done |
| B10 | A box belongs to the dimension it was begun in and is drawn only there. It can be finished from another one | observed: original source | `tape.rs` | played:0342a42 both real games: begun in the overworld, finished in the Nether, and seen after coming back | done |
| B11 | Twelve lines around the box, behind water and glass and hidden by blocks. The lowest corner has a red, a green and a blue tint | observed: original source (`MeasurementBox.render`); vanilla: `CuboidGizmo` | `drawing.rs`, mixin `box_lines` | rule:a_box_holds_both_blocks played:0342a42 both real games: 27 views in the open, of which four had one or two other dots and the rest none, four more in the fog with none, and 10 in a room with glass and water. There 8 to 1282 dots differed. In the two worst views, looked at closely, those were the game's own glass, water and ceiling | done |
| B12 | On the block under the crosshair the game's black outline has the same edges as the box. Both games draw the box over it. In Java rounding lets some black dots through; in ours the line is whole. Allowed by the pack owner (map, D106) | observed: both real games; vanilla: `LayeringTransform.VIEW_OFFSET_Z_LAYERING` | `drawing.rs`, `Line::pulled` | rule:lines_come_a_hair_nearer_to_the_eye played:0342a42 both real games: 57 to 88 other dots in four views | adapted |
| B13 | The lines are as thick as `lineWidth`, and `lineWidthMax` when the middle of the box is more than 48 blocks away | observed: original source | `drawing.rs` | rule:lines_get_their_other_width_beyond_48_blocks played:0342a42 both real games, on both sides of 48 blocks | done |
| B14 | Three numbers, for x, y and z, each at the edge nearest to the eye and moving along it. They show through everything | observed: original source (`drawLength`) | `drawing.rs`, `render_level_stage` | played:0342a42 both real games: the same dots, with three sizes, but for B23 | done |
| B15 | The lines are one picture behind the numbers | observed: original source and the order in Java's `LevelRenderer` | `tape.rs`, `due_lines` | rule:the_lines_come_one_picture_after_the_numbers | coded |
| B16 | Joining and leaving a world takes all boxes away. Dying doesn't, when the tape is kept | observed: original source (`LoginHandler`) | `client_player_logging_in`, `client_player_logging_out` | played:0342a42 dying in both real games; leaving and joining again only in ours | done |
| B17 | The item: 64 to a stack, the last one in Tools & Utilities, with the original's name, model and picture | observed: original source; data: the original's files | `horizon/item`, `build_creative_mode_tab_contents`, `assets` | played:0342a42 both real games: tab, name and picture. English only | done |
| B18 | The recipe: three grey wool, an iron ingot and two yellow wool. It is unlocked as in the original | data: the original's files in 26.4.1's format | `data` | played:0342a42 both games: a crafter makes one, and none with gold. The twin run plays the unlocking | done |
| B19 | The settings file is the original's, comments and all, and counts while playing. A wrong one is put right as NeoForge does, with a back-up | observed: the file Java writes | `settings.rs`, `config_file.rs` | rule:the_first_file_holds_the_originals_defaults host:the_settings_file_is_read_while_the_game_starts played:0342a42 both real games: 12 wrong files end word for word the same, and so does the box | done |
| B20 | Colours: 16 dyes, other shades for the numbers than for the lines. `XYZRGB` gives each number the colour of its direction | observed: original source (`TextColor`) | `colours.rs` | played:0342a42 both real games: four of the dyes and `XYZRGB` compared, the others only read | done |
| B21 | `RANDOM` picks a colour for each new box, one for its lines and one for its numbers. A changed setting only counts for new boxes, sizes for all | observed: original source | `colours.rs`, `tape.rs` | played:0342a42 both real games: six boxes. Which colours come is chance in both | done |
| B22 | The settings are on Horizon's own page for mods. It has sliders for the two numbers that Java has a box to type in for, in steps of 0.001 and 0.1, saves each change at once, and has no Undo or Reset. The five settings, their names, limits, order of colours and explanations are the original's. Allowed by the pack owner (map, D106) | observed: opened in the real Java game | `page.rs` | rule:what_a_player_picks_is_all_that_changes rule:the_page_starts_as_the_file_does played:0342a42 both real games: the same file after the same change | adapted |
| B23 | Far from the middle of the world the numbers of B14 stay on their lines. In Java they drift, up to a block at 10 million blocks, and jump when the player moves. Allowed by the pack owner (map, D106) | observed: both real games | `drawing.rs`, `render_level_stage` | played:fbf1ec3 both real games: 100,000, 1 million and 10 million blocks out | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| none | | |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B11, B12 | Lines in the world that are behind water and in front of mobs | `Gizmos.cuboid` | not asked: the pack is private |
| B7 | What the crosshair is on at the start of a tick | `Minecraft.hitResult` | not asked |
| B22 | A number box, Undo and Reset on the settings page | NeoForge's `ConfigurationScreen` | not asked |

## Speed and threads

- Everything is on the player's own game. A server only knows the item.
- Without the tape in a hand there is one look at both hands each tick and each picture.
- The boxes are in one list behind a lock, for the game's tick and for drawing.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the two changes checked again on the next one |
