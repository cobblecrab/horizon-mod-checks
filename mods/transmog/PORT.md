# Port: Transmog

- Original: Transmog 1.8.0+26.1, NeoForge, https://www.curseforge.com/minecraft/mc-mods/transmog
- Licence: MIT / MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with mixins and modules in the game
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The table, its shape and what it is made of | `TransmogrificationTableBlock`, `ModBlocks`, block tag, loot table | B1, B2 |
| What the table keeps | `TransmogrificationTableBlockEntity` | B3, B4 |
| The turning void fragment on it | `TransmogrificationTableBlockEntityRenderer`, `TransmogrificationTableBlockRenderState`, `MathUtils` | B5 |
| Void fragment | `ModItems` | B6 |
| Creative tab | `ModCreativeModeTabs` | B7 |
| Recipes, their unlocking and the fuel tag | `data`, `ModItemTags` | B8 |
| The look an item keeps | `TransmogAppearanceItem`, `ModDataComponents`, `TransmogUtils` | B9, B28 |
| The table's window and its rules | `TransmogMenu`, `ModMenus` | B10, B11, B12, B13 |
| The window as it is drawn | `TransmogScreen` | B14 |
| Looks in the world | `LivingEntityMixin`, `ItemModelResolverMixin`, `GameRendererMixin`, `RenderUtils` | B15, B16, B17, B18 |
| Looks in windows | `GuiGraphicsMixin`, `InventoryScreenMixin` | B19, B20 |
| Tooltip | `ItemStackMixin`, `TransmogAppearanceItem.addToTooltip` | B21, B22 |
| No looks after a fight | `PlayerMixin`, `LivingEntityMixin`, `TransmogUtils.startPvP` | B23 |
| Settings page | `ConfigScreen` | B24 |
| Settings file | `Config`, `TransmogRenderOption`, `TooltipDetailLevel` | B25 |
| Models, pictures and four languages | `assets/transmog`, `TranslationKeys` | B26 |
| Curios | `CuriosLayerMixin` | B27 |
| Loader start-up, registries and the programs that made the data | `Transmog*`, `platform`, `registry`, `data`, `ModMenuApiImpl` | not needed: Horizon's own calls do this |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | The table: 16x12x16, purple on maps, amethyst sounds, hardness 1.5, drops only for a pickaxe. Water and lava wash it away. It is no solid block: a sign, banner or cake finds no hold on it, a cactus beside it stays, and so do farmland and a path under it | observed: original source and the blocks of a real 26.1.2 server | `data/transmog/horizon/block`, tags, loot table; `solid.rs`, mixin `not_solid` | rule:only_the_table_stops_being_solid | coded |
| B2 | Using it opens the window, for spectators too | observed: original source | `use_without_item`, mixins `using`, `spectating`, `interactable` | | coded |
| B3 | It keeps its fuel as one byte, and its custom name. Data from a command or on a placed item is read the same: anything else in it goes. Nothing of it is sent to players who only stand near | observed: original source | `block.rs`, mixin `loaded` | rule:fuel_is_read_as_minecraft_does rule:only_the_fuel_and_the_name_are_kept | coded |
| B4 | A name given in an anvil becomes the window's title and stays on the item when the table is broken | observed: original source | `on_block_placed_by`, `block_entity_collect_components` | | coded |
| B5 | A void fragment without glint floats above the table and turns after a target angle | observed: original source | `spin.rs`, `block_entity_submit` | rule:it_turns_on_without_a_jump rule:it_floats_up_and_down_a_little | coded |
| B6 | Void fragment: rare, always glints | observed: original source | `data/transmog/horizon/item` | | coded |
| B7 | Own creative tab with a void fragment without glint as its picture, then the fragment and the table | observed: original source | `data/transmog/horizon/creative_tab` | | coded |
| B8 | Two recipes, their two unlockings, and amethyst shards as the only fuel, from a tag | data: the original's files. Three say the same in the words of 26.4: how the two recipes are unlocked, and what the table drops | `data/transmog` | | coded |
| B9 | An item keeps the whole other item as its look in `transmog:appearance_item`. A command that names a look which is no whole item is refused | observed: original source | `component_types`, `changed`, mixin `given` | | coded |
| B10 | Three inputs and an output. Fuel goes in when none is left. Taking the output costs one item and one fuel, and the look stays in the table. An empty look slot takes a look off | observed: original source | `table.rs` | rule:a_shard_burns_when_the_last_one_is_used_up rule:the_output_follows_what_is_in_the_table rule:taking_the_output_costs_one_item_and_one_fuel rule:an_empty_click_on_the_table_burns_a_waiting_shard | coded |
| B11 | Shift-click, double click, throwing and number keys, as the original's slots answer them | observed: original source | `table.rs` | rule:shift_clicking_the_output_goes_on_until_something_runs_out rule:throwing_with_ctrl_makes_and_throws_all_of_them rule:shift_clicking_shards_fills_the_fuel_first rule:shift_clicking_fills_the_item_then_the_look_then_changes_rows rule:shift_clicking_the_table_gives_things_back rule:a_double_click_gathers_the_output_too | coded |
| B12 | Several players at one table have slots of their own and share the fuel | observed: original source | `open.rs`, `game/menu.rs` | rule:an_output_somebody_else_used_the_fuel_of_is_free rule:a_table_is_kept_until_it_is_taken | coded |
| B13 | Closing gives everything back, or drops it for a player who is dead or gone. The window closes when the player is too far or the table is gone | observed: original source | mixins `closing`, `leaving`, `leaving_...`, `still_valid` | | coded |
| B14 | The window: picture, title and the fuel bar | observed: original source | `game/screen.rs`, mixin `window` | | coded |
| B15 | On mobs, armour stands and players the look is drawn in place of what they wear, and nothing for a void fragment | observed: original source | mixins `world`, `own_armour`, `own_armour_without_helmet`, `cape`, `wings` | rule:a_step_starts_once_until_it_ends | coded |
| B16 | The same for what they hold and wear on the head, for things on the ground, in frames and in item displays, and for the totem's animation | observed: original source | mixins `resolving`, `resolving_anew`, `head_item`, `held_item`, `displays` | rule:an_answer_is_worked_out_once | coded |
| B17 | A held look is never "in use": a bow with a look isn't drawn as being pulled. Its arms move as the real item's in first person, and as the look's for others | observed: original source (`ItemModelResolverMixin` hands over another item than the one in use) | `resolve`, mixins `arms`, `rod` | | coded |
| B18 | A map in a frame and in the hand is the real one | observed: original source | nothing changes them | | coded |
| B19 | With `EVERYWHERE` icons in windows show the look with the real item's number, damage bar and cooldown. A void fragment's look shows the real item | observed: original source | mixins `icon`, `hotbar_icon` | rule:an_icon_ends_with_the_outer_one | coded |
| B20 | The player and the mount in their windows show looks | observed: original source | mixins `preview`, `mount_preview` | | coded |
| B21 | The tooltip ends with what the item was made to look like: nothing, only the name, or the look's own tooltip without the lines about damage, components and warnings | observed: original source, and its lines printed on a real 26.1.2 server | mixins `tooltip`, `before_others` | | coded |
| B22 | A look whose tooltip is hidden, or ends with an empty line of the game's own, shows what it has and nothing breaks. In Java 1.8.0 pointing at such an item stops the game. This is the maker's own fix from 1.8.1. Allowed by the pack owner (map, D106) | observed: Java's NoSuchElementException on a real 26.1.2 server; the maker's change 41d7693 | `whole_look` | | adapted |
| B23 | Hitting a player or being hit by one takes all looks away for `pvpDisableDuration` seconds of real time; another hit starts it over | observed: original source | `fight.rs`, mixins `hit`, `hurt`, `hurt_by`, `say_who` | rule:looks_are_away_only_for_the_time_that_was_set | coded |
| B24 | The settings are on Horizon's own page for mods. It saves each change at once and has no Cancel, shows 0 for "OFF" and a bare number for "30 Seconds", and explains no single choice. The original has its own page. Allowed by the pack owner (map, D106) | observed: original source; Horizon: `SettingSpec` has no text for a value and one tooltip for each setting | `page.rs` | rule:what_a_player_picks_is_all_that_changes | adapted |
| B25 | `config/transmog.json` is read at the start and written again. A word it doesn't know breaks the first item drawn, and a file it can't read stops the start (map, D107) | observed: 113 odd files read by the original's own code and by ours | `settings.rs`, `gson.rs` | rule:the_file_is_written_as_the_original_writes_it rule:what_is_left_out_stays_as_it_was rule:a_word_it_does_not_know_leaves_nothing rule:a_number_may_be_written_in_more_ways rule:yes_or_no_is_no_word rule:a_file_written_by_hand_is_read_as_gson_would rule:an_empty_file_says_nothing rule:a_broken_file_is_an_error | coded |
| B26 | Models, pictures and four languages. The Japanese file has a comma missing, so the game skips it and shows English | data: files identical to the original's; vanilla: `ClientLanguage.loadFrom`; Horizon: `read_lang_file` | `assets/transmog` | | coded |
| B27 | A thing worn in a Curios slot is drawn on the body with the drawing of what it looks like, and not at all when that has none, such as an apple. The own arm keeps the drawing of the thing itself. The original means the same, but its link has done nothing since Curios moved its class in May 2025. The pack owner wanted it repaired (map, D106) | observed: original source; five worn things in the real Java game, as it is and with the link repaired in a throwaway copy | `worn.rs`, `drawing::choose` in Curios-H | rule:a_changed_item_says_what_it_looks_like played:0342a42 five worn things look as in the repaired Java game, by eye | adapted |
| B28 | The number kept inside a look stays as it was. In Java 1.8.0 drawing its icon with `EVERYWHERE` can change it, which the maker mended in 1.8.1. Two items whose looks differ only in that number don't stack; in Java they do. Only commands show either. Allowed by the pack owner (map, D106) | observed: original source; the maker's change 6ac6d79 | `icon`, `component_types` | | adapted |
| B29 | A data pack's treasure, recipes and item modifiers that give an item with a look always work. In Java they are missing after every start, until a `/reload`: the mod reads the look before Minecraft 26.1 has its items ready. Allowed by the pack owner (map, D106) | observed: Java's log on a real 26.1.2 server, "does not have components yet", and all three played before and after `/reload` | `packs.rs`, mixins `packed`, `stored` | rule:a_look_in_a_loot_table_is_one_whole_item | adapted |
| B30 | Eating food whose look is a void fragment throws no crumbs. In Java it throws black and purple squares, the sign for a missing picture. The same goes for a hidden thing that breaks. Allowed by the pack owner (map, D106) | observed: a hidden apple eaten in both real windows; the breaking only read in the code | nothing: Horizon draws none | | adapted |
| B31 | Two items whose looks hide the same parts of the tooltip in another order don't stack; in Java they do. Horizon compares and saves them as a list in the order they were given, also for Minecraft's own items. Only commands show it, and the table itself doesn't mind the order. Allowed by the pack owner (map, D106) | observed: the same two sticks given on both real servers | `in_order` | | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| Curios (optional) | Looks on what it draws | Curios-H 0.1.1 or later, and only when it's there (B27) |
| Mod Menu (Fabric only) | A button to the settings | Not needed: Horizon lists the page itself |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B10, B12 | A window with slots for each player and own rules for each click | `AbstractContainerMenu` | not asked |
| B15, B16, B19 | One place to change which item is drawn | `ItemModelResolver.updateForTopItem` | not asked |
| B24 | A setting's text for each value, and an explanation for each choice | `OptionInstance` | not asked |

## Speed and threads

Read from the code, nothing was measured. The server does nothing for this mod until a table's window is open. Drawing looks
at each item's data once and remembers the answer. A mob is only changed for a frame when it wears a look. Open tables sit
behind one lock that all regions share and hold for a moment. Measured: a worn thing in a Curios slot costs 3 nanoseconds in
each picture, and 150 when it was changed.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| The mixins and modules fit one Horizon build only | The build must be kept, or they are checked again on the next one |
| A number in the settings file written as `0x1p3` or in Arabic digits | Java reads it, ours stops the start. Nobody writes it |
