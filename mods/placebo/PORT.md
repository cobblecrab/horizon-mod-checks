# Port: Placebo

- Original: Placebo 10.0.2, NeoForge, Minecraft 26.1.2, https://modrinth.com/mod/placebo
- Licence: MIT / MIT -> publishable (this pack stays private). Its maker doesn't want their art used, so none is in here
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, one module and five mixins. A library: other mods write `use placebo::...`
- Scope of this version: everything a player or a data pack notices but for B20 and B21, and what the maker's other mods use.

## Parts list

Every package of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| Its settings | `PlaceboConfig` | B2 |
| Settings files | `config` | B1 |
| Commands | `commands` | B3, B4, B5, B6, B23 |
| Files from data packs | `dynreg/DynamicRegistry`, `DynamicHolder`, `DynRegBiMap`, `RegistryCallback`, `RegistrySerializer`, `SyncManagement` | B7, B9, B24 |
| Kinds of files | `dynreg/SubtypedSerializer`, `codec/CodecMap` | B7 |
| Tags of those files | `dynreg/tag`, `DynamicHolderSet` | B8 |
| Sending them to players | `dynreg/DynRegPayloads`, `TagSyncPayload` | B10 |
| Picking by chance | `dynreg/WeightedDynamicRegistry` | B11 |
| Brewing recipes | `systems/mixes` | B12 |
| Armour sets | `systems/gear`, `json/WeightedItemStack`, `json/OptionalStackCodec`, `json/OptionalTemplateCodec` | B13 |
| Effects and attributes from files | `json/ChancedEffectInstance`, `json/RandomAttributeModifier`, `util/RandomRange`, `util/StepFunction` | B14 |
| Tasks | `util/PlaceboTaskQueue` | B15 |
| An anvil that lands | `events/AnvilLandEvent`, `mixin/AnvilBlockMixin` | B16 |
| Experience | `util/EnchantmentUtils` | B17 |
| Moving colours | `color/GradientColor`, `PlaceboUtil.registerCustomColor` | B18, B21 |
| Things on the screen | `screen/TickableTextList`, `util/DrawsOnLeft`, `util/Offset`, `util/SpecialTooltipItem`, `PlaceboClient` | B19 |
| Wings and trails | `patreon`, `payloads/PatreonDisablePayload` | B20 |
| Long messages in the log | `mixin/client/ChatComponentMixin` | B22 |
| A button in a window | `payloads/ButtonClickPayload` | B10 |
| What was worked out from an item | `util/CachedObject`, `mixin/ItemStackMixin` | B25 |
| Names in nine languages | `lang` | not carried over but for the files: only the keys and key names of the wings use them |
| `assets/minecraft/atlases/blocks.json` | adds the pictures of the wings | carried over; without wings it adds nothing |
| Windows with slots | `menu`, `cap/InternalItemHandler`, `screen/PlaceboContainerScreen`, `mixin/client/AbstractContainerScreenMixin` | not needed: Horizon has its own way for windows, slots, numbers and quick moves |
| Blocks that tick | `block_entity` | not needed: Horizon asks a mod's block for its own tick |
| Reading files with codecs | `codec/CodecProvider`, `MapBackedCodec`, `PlaceboCodecs`, `json/JsonUtil`, `json/NBTAdapter` | not needed: Rust has no codecs. What they accept is in the rows that use them |
| Adding things to the game | `registry`, `util/DeferredSet`, `tabs`, `network/PayloadHelper`, `PayloadProvider`, `VanillaPacketDispatcher` | not needed: Horizon's own calls |
| Making data files while programming | `datagen`, `util/data`, `mixin/DataProviderMixin`, `DatagenModLoaderMixin`, `HashCacheMixin` | not needed: never runs in the game |
| Help for programmers | `events/ResourceReloadEvent`, `util/PlaceboUtil`, `LinearEquation`, `AbstractBiMap`, `RunnableReloader`, `screen/ScreenUtil` | not needed: a line of Rust or a hook of Horizon does each |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. "Beside Java" means the same data pack, the same small try mod
and the same commands on a NeoForge server with the original and in Horizon's real window.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | A mod's `config/<mod>.cfg`: read, checked and written as the original does, to the letter. A right file stays as it is; one that can't be read is put aside with the time in its name | observed: original source and its files | `cfg.rs`, `clock.rs` | rule:a_file_that_is_right_stays rule:everything_a_file_can_hold rule:what_breaks_a_file played:0342a42 the file it writes is the same as Java's | done |
| B2 | `placebo.cfg` has `Clear Generic Trades` and `Clear Rare Trades`, both off. Neither does anything, as in the original | observed: original source, nothing asks for them | `lib.rs` | rule:placebos_own_file_is_the_originals played:0342a42 beside Java | done |
| B3 | `/placebo hand`, for everybody: the held item as JSON with four spaces, in the chat. An empty hand breaks the command, and the mouse on that message shows Java's reason | observed: original source | `commands.rs`, `json.rs` | rule:numbers_and_signs_look_like_javas played:0342a42 seen in the chat | done |
| B4 | `/placebo get_dimension_type`, for everybody: the kind of dimension you're in | observed: original source | `commands.rs` | played:0342a42 beside Java | done |
| B5 | `/placebo serialize_loot_table <table>`, for level 2: writes the table to a file in the game's folder and says where. A table may also be typed out, and then the original says it isn't found. All three commands give 0, also to `execute store` | observed: original source | `commands.rs`, mixins `loot_table`, `answer_zero`, `table_argument`, `table_kind`, `typed_table` | played:0342a42 beside Java: a good table, a wrong name, `execute store result` | done |
| B6 | What is in that file: the table as Minecraft 26.4.1 itself writes it, which isn't how 26.1.2 did. Allowed because Minecraft changed (map, D155) | vanilla: 26.4.1's own classes, asked for all 1,473 tables | `loot.rs` | rule:a_table_with_every_habit_is_written_as_java_wrote_it played:0342a42 1,472 of 1,473 the same to the letter. In the last one Java's own order changes at each start | done |
| B7 | Files in `data/<pack>/<registry>/`: read in the same order, with NeoForge's conditions (also `always`, `never`, `registered` and `tag_empty`, which Horizon doesn't know or can't answer there), lenient JSON, the top pack wins, a field that is `null` isn't there, an empty or wrong file is left out. Also when only a part of an item is wrong, such as a sound that doesn't exist. Two things aren't the same: fireworks with a `flight_duration` over 255 are refused, because Horizon can't have them, and a tag that another mod only hands over while the game runs isn't known yet (nobody does that with items today) | observed: original source, played | `registry.rs`, `gson.rs`, `subtyped.rs`, module `data_module` | rule:the_top_pack_wins_and_tags_add_up played:0342a42 beside Java, the same files refused and the same order | done |
| B8 | Tags of such files, also tags in tags and things that may be missing. What a tag names and isn't there is left out, the rest of the tag stays, and the log says what | observed: original source, played | `registry.rs` | rule:a_set_is_a_tag_or_a_list rule:a_tags_line_as_java_tells_it played:0342a42 beside Java, the same line | done |
| B9 | Everything is read again at `/reload`, and mods that asked for it are told | observed: original source | `registry.rs` | played:0342a42 the try mod was told, with 9 sets | done |
| B10 | A player gets the files and tags of the server when joining and after a reload, and gives them back when leaving. A mod's button tells the server its number | observed: original source | `net.rs` | | coded |
| B11 | Picking by chance: weight and quality with luck, and only in the dimensions a file names. Equal starts give equal picks | observed: original source, played | `weighted.rs` | rule:picks_what_java_picks played:0342a42 beside Java, 90 picks with luck 0, 2 and -9 | done |
| B12 | `placebo/brewing_mixes`: brewing recipes from data packs, for potions and for bottles, tried after Minecraft's own. A potion of no kind isn't brewed: 26.1.2 brews it into itself for ever and uses up the ingredient, and since 26.2 Minecraft's own recipes name every potion, so nothing starts. The same goes for a bottle without a potion, and for a glass bottle or an apple that holds one, which only commands can make. A file that the game can't read as a recipe is left out, as in Java. One whose ingredient can never be anything (all of a list taken off itself) is left out too and the log says so: Java keeps it, and nobody can brew it | observed: original source, played | `mixes.rs`, mixin `brewing_order` | rule:a_container_mix_keeps_the_potion played:0342a42 beside Java, 14 of 14 brewing stands the same | done |
| B13 | `placebo/gear_sets`: what mobs wear and hold, each piece with its own chance to drop, by weight, or only those of a tag | observed: original source, played | `gear.rs` | played:0342a42 beside Java, on a zombie, a cow and an armour stand | done |
| B14 | Effects and changes of attributes that a file describes, each with its chance, and numbers that go up in steps | observed: original source, played | `effects.rs`, `step.rs` | played:0342a42 beside Java, on a zombie and a cow | done |
| B15 | Tasks at the end of a server tick, at once or later, until they're done. One that fails is told in the log and stops | observed: original source, played | `tasks.rs` | played:0342a42 beside Java, the same ticks | done |
| B16 | A mod is told when a fallen anvil has become a block | observed: original source, played | `anvil.rs`, mixin `anvil` | played:0342a42 beside Java, on stone, in the air, on an anvil, on a torch and as sand | done |
| B17 | A player's experience as one number, and paying from it. The levels come out the same | observed: original source | `xp.rs` | played:0342a42 paid 100 from four amounts, compared with the source's arithmetic | done |
| B18 | A text that a mod draws goes through colours, and rainbow | observed: original source | `color.rs` | | coded |
| B19 | Text letter by letter, a tooltip left of a window, a spot on the screen that a player sets, and Shift with the wheel through the pages of a tooltip | observed: original source | `text_list.rs`, `left.rs`, `place.rs`, `scroll.rs` | rule:next_to_the_window_or_against_the_edge | coded |
| B20 | Wings and trails of the maker's supporters, with two keys to turn them off. Left out by the pack owner (map, D106) | observed: original source | | | dropped |
| B21 | `"color": "rainbow"` in a text that somebody types in a command. In Java it moves through all colours. Here Minecraft says it doesn't know that colour. Allowed by the pack owner (map, D106) | observed: original source | | | dropped |
| B22 | A chat message of several lines is one line in the log, with `\n` where a line ends. The original writes it as several lines. Allowed by the pack owner (map, D106) | observed: original source, played | not changed | played:0342a42 | adapted |
| B23 | The order of a few fields in the file of B5: what `set_components` sets, what an item must have, and the parts of an entity. In Java as in the original file, here by the alphabet. Allowed by the pack owner (map, D106) | vanilla: 26.4.1's own classes | `loot.rs` | rule:a_table_with_every_habit_is_written_as_java_wrote_it | adapted |
| B24 | Why a file of a data pack is wrong is told in one line of our own words. In Java it's the error with where it was in the code. Allowed by the pack owner (map, D106) | observed: played in Java | `registry.rs` | played:0342a42 beside Java | adapted |
| B26 | `/placebo hand` shows the parts of an item in the order of the alphabet. In Java in the order in which they were set. Allowed by the pack owner (map, D106) | observed: played in Java | `commands.rs` | rule:an_item_starts_with_its_name | adapted |
| B27 | A list without its letter in a `.cfg` file, `name <` where `S:name <` belongs, doesn't stop the game: the file is written and the game goes on. In Java it stops with an error when it saves. Allowed by the pack owner (map, D106) | observed: the original's own class, outside of the game | `cfg.rs` | | adapted |
| B28 | When `/placebo hand` breaks down in a data pack's function, the rest of the function still plays: Horizon does so with every command. In Java the rest is left out. Allowed by the pack owner (map, D106) | observed: played in both games | not changed | played:fbf1ec3, run 52683788680 | adapted |
| B25 | What a mod worked out from an item is kept until the item changes | observed: original source | `cached.rs` | rule:worked_out_once played:fbf1ec3 beside Java: once for each item, however often it's asked | done |

## Libraries

| Library | What the original uses it for | Decision and reason |
|---|---|---|
| Gson | Reading and writing JSON | Own code with the same answers: `gson.rs`, `json.rs` |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B7, B8 | The files of all data packs with their conditions, one by one | `SimpleJsonResourceReloadListener` | not asked: the pack is private |
| B5 | A whole loot table, and a command that gives another number than 1 | `ReloadableServerRegistries`, Brigadier | not asked |
| B12 | The order of brewing recipes | `RegisterBrewingRecipesEvent` | not asked |
| B16 | That an anvil landed | `AnvilBlock.onLand` | not asked |
| B13 | A mob's chance to drop what it wears | `Mob.setDropChance` | not asked: done with `data modify` |
| B21 | Own names for colours | `TextColor.NAMED_COLORS` | not asked |
| B24 | A log for mods | SLF4J | not asked: `logging.rs` hands the lines over |

## Speed and threads

Nothing was measured yet. Files are read when a world opens and at `/reload`, once. After that a tick asks two lists that are empty most
of the time. The lists are shared by all regions and locked only for as long as it takes to look; nothing calls the game while one is
locked. An anvil that landed and what a command asks for stay on the
thread of their own region. A gear set's drop chances cost one command for each mob that gets them.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| The mixins and the module fit one Horizon build only | The build must be kept, or they are checked again on the next one |
| B10 (what a player's game makes of it), B18 and B19 have no player yet | The first mod that uses one has to look at it beside Java |
| Windows with slots are left to Horizon | The first mod with such a window may still want a shared piece |
