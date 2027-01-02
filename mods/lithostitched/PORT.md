# Port: Lithostitched

- Original: Lithostitched 1.8.1, NeoForge, https://modrinth.com/mod/lithostitched
- Licence: MIT / MIT -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native, with mixins and modules in the game
- Scope of this version: everything the original does for data packs and other mods. The rows say what works differently.

## Parts list

Every file of the original, at the commit in `MOD.md`, by its folder under `dev/worldgen/lithostitched`.

| Part | In the original | Covered by |
|---|---|---|
| Settings file | `config/ConfigState`, `Lithostitched` | B1 |
| Packs that come with it, switched by the settings | `platform/neoforge`, `overlay.breaks_seed_parity`, debug suite | B2 |
| Reading its seven kinds of data files | `registry`, `api/registry`, `impl/registry` | B3, B4 |
| "Only load when" | `api/predicate`, `impl/predicate`, `mixin/common/predicate` | B5 |
| Order of the changes | `impl/worldgen/modifier/ModifierManager`, `Modifier`, `NoOpModifier` | B6 |
| What a change is aimed at | `api/worldgen/modifier/target`, `impl/worldgen/modifier/target` | B7 |
| Features in biomes | `AddFeaturesModifier`, `RemoveFeaturesModifier`, `StackFeatureModifier`, `BiomeGenerationSettingsAccessor`, `PlacedFeatureAccessor` | B8 |
| Creatures in biomes | `AddBiomeSpawnsModifier`, `RemoveBiomeSpawnsModifier`, `AddSpawnCostsModifier`, `MobSpawnSettingsAccessor`, `WeightedSpawnerData` | B9 |
| Weather and colours of biomes | `ReplaceClimateModifier`, `ReplaceEffectsModifier`, `BiomeClimate`, `BiomeEffects`, `BiomeEffectsBuilder`, `LithostitchedNeoforgeBiomeModifiers`, `BiomeAccessor` | B10 |
| New biomes in old places | `api/worldgen/biomeinjector`, `impl/worldgen/biomeinjector`, `mixin/common/mnbs`, `duck/mnbs`, `ChunkGeneratorAccessor`, `MultiNoiseBiomeSourceAccessor`, `BiomeSourceInvoker` | B11, B12 |
| Regions, and working beside TerraBlender | `impl/worldgen/biomeinjector/region`, `mixin/common/compat/terrablender`, `IntegratedServerMixin`, `DedicatedServerMixin`, `GameTestServerMixin`, `LevelStorageSourceMixin` | B13 |
| Density functions | `impl/worldgen/densityfunction`, `api/worldgen/densityfunction`, `mixin/common/density`, `NoiseWiringHelper`, `RandomStateMixin`, `RandomStateAccessor`, `NoiseChunkAccessor` | B14 |
| Fast noise | `FNL`, `FastNoiseConfig`, `impl/worldgen/fastnoise` | B15 |
| Changing the terrain's own functions | `WrapDensityFunctionModifier`, `WrapNoiseRouterModifier`, `DensityFunctionInjectorHelper`, `marker`, `RereferenceNoiseSettingsModifier`, `NoiseGeneratorSettingsAccessor`, `NoiseBasedChunkGeneratorAccessor` | B16 |
| Painting the ground | `AddSurfaceRuleModifier`, `SurfaceRuleManager`, `impl/worldgen/surface`, `api/worldgen/surface`, `SurfaceRulesContextMixin`, `ContextAccessor`, `ContextBiomeAccessor` | B17 |
| Striped layers | `api/worldgen/bandlands`, `impl/worldgen/bandlands`, `mixin/common/bandlands`, `SurfaceSystemAccessor` | B18 |
| Ores, wells, dungeons, dripstone, vines, placed buildings | `worldgen/feature` | B19 |
| Features that choose other features | `CompositeFeature`, `SelectFeature`, `SimplePlacedFeature`, `WeightedSelectorFeature` | B20 |
| Block pickers | `worldgen/stateprovider` | B21 |
| Questions about blocks | `worldgen/blockpredicate`, `StatePropertiesPredicate` | B22 |
| Where a feature may stand | `worldgen/placementcondition`, `worldgen/placementmodifier` | B23 |
| Trees with branches and large roots | `impl/worldgen/tree`, `SetTreeDecoratorsModifier`, `TreeConfigurationAccessor` | B24 |
| Structure sets, pools and lists of templates | `AddStructureSetEntriesModifier`, `RemoveStructureSetEntriesModifier`, `AddTemplatePoolElementsModifier`, `AddStructureTemplatesModifier`, `StructureSetAccessor`, `StructureTemplatePoolAccessor`, `StructureTemplatePoolMixin` | B25 |
| Pool aliases | `SetPoolAliasesModifier`, `RandomEntries`, `PoolAliasLookupMixin`, `JigsawStructureAccessor` | B26 |
| Pieces with rules | `worldgen/poolelement`, `api/worldgen/poolelement`, `SinglePoolElementAccessor` | B27 |
| The larger jigsaw structure | `AlternateJigsawStructure`, `AlternateJigsawGenerator`, `AlternateJigsawConfig`, `BoxOctree`, `MaxDistanceFromCenter`, `SurfaceSnap`, `JigsawStructureMixin`, `BeardifierMixin` | B28 |
| Structures with a condition | `DelegatingStructure`, `worldgen/structure/DelegatingConfig`, `SetStructureSpawnConditionModifier` | B29 |
| Changing the blocks of a building | `impl/worldgen/processor`, `worldgen/processor/condition`, `api/worldgen/processor`, `api/worldgen/processorcondition`, `worldgen/blockentitymodifier`, `AddProcessorListProcessorsModifier`, `SetPoolElementProcessorsModifier`, `StructureProcessorListAccessor` | B30, B31 |
| The same for the game's own buildings | `mixin/common/processor`, `NonTemplateProcessorHelper`, `LithostitchedProcessorLists` | B32 |
| Other templates for the game's own buildings | `worldgen/modifier/template`, `LithostitchedTemplates`, `mixin/common/template`, `CompileRawTemplatesModifier`, 20 ships | B33 |
| Sky, fog and sound in a building | `SetStructureAttributesModifier`, `StructureAttributeHandler`, `ApplyStructureAttributesPacket`, `LithostitchedEnvironmentAttributes`, `ClientLevelMixin`, `EnvironmentAttributeSystemMixin`, `MusicManagerMixin`, `ChunkMapMixin` | B34, B35, B36, B37 |
| Sky of a biome, a dimension and the time of day | `SetBiomeAttributesModifier`, `SetDimensionAttributesModifier`, `SetTimelineTracksModifier`, `DimensionTypeAccessor`, `TimelineAccessor` | B38, B39 |
| A time of day for one biome | `SetBiomeTimelineModifier`, `PositionalTimeBasedLayer`, `mixin/common/timeline` | B40 |
| Which clothes villagers wear in a new biome | `mixin/common/villager`, `LithostitchedBiomeTags` | B41 |
| The line on the F3 screen | `LithostitchedNeoforgeClient` | B42 |
| For other mods | `api/event`, `impl/event`, `LithostitchedInternalHooks`, `ServerLifecycleHooksMixin` | B43 |
| Tags and data that come with it | `api/tag`, `data/lithostitched`, `data/minecraft` | B44 |
| Loader start-up, helpers, and the ways in that only Java needs | `platform/fabric`, `LithostitchedRegistrations`, `util`, `duck`, `MappedRegistryAccessor`, `HolderReferenceAccessor`, `LithostitchedCodecs` | not needed: Horizon's own calls do this |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. `done` needs `host:` or `played:`;
rows without `played:` are delivered as never seen in the game.

"Beside Java" means: the same data pack and the same seed in the original on a real 26.1.2 server and in ours, and every block of
100 chunks compared. What stays different there also differs without the mod, because the two Minecraft versions differ.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | `config/lithostitched.json` is read once at the start and written again. A file it can't read stops the start. | observed: original source | `settings.rs` | rule:the_file_is_the_originals rule:a_file_somebody_wrote | coded |
| B2 | `breaks_seed_parity` switches the other ships and lists, `enable_debug_suite` five odd changes for trying the mod. The debug suite is a pack of its own in `/datapack list` | observed: original source; both suites beside Java | `lib.rs`, `gather.rs` | rule:where_files_belong played:fbf1ec3 the debug suite's fog, creatures and jungle, in both windows | coded |
| B3 | Its data files lie in `data/<name>/lithostitched/<kind>/`: bandlands, biome_injector, fast_noise_config, region, surface_rule, template_list and worldgen_modifier. A later pack wins | observed: original source | `gather.rs`, `world.rs` | rule:what_wins | coded |
| B4 | A mistake in a data file is named in the log and only that file is left out, also a ground rule that can't be read; the world still starts. In Java it doesn't start. Allowed by the pack owner (map, D106) | observed: a wrong word in a modifier, on a real 26.1.2 server with the original and in ours | `engine.rs`, `modifiers.rs`, `surface.rs`, `compile.rs`, `game/pieces.rs` | rule:only_what_changed_is_handed_back rule:a_rule_that_cant_be_read_is_left_out_alone | adapted |
| B5 | A file whose `predicate` says no is skipped: all_of, any_of, loader, mod_loaded, not, pack_format, true. That goes for the files of every mod | observed: original source | `predicate.rs` | rule:predicates rule:one_that_cannot_be_read_counts_as_none rule:a_file_whose_predicate_says_no_is_skipped | coded |
| B6 | Changes are made by priority, and those with the same priority in the order of Java's own hash table | observed: original source; the order of a real server | `modifiers.rs`, `java_order.rs` | rule:priority_then_javas_order rule:hashes_are_javas rule:a_bucket_keeps_its_order_and_the_table_grows | coded |
| B7 | Targets: any, a list or tag, a pattern, biomes by climate, biomes with a feature | observed: original source | `target.rs`, `regex.rs` | rule:targets | coded |
| B8 | Features are added to and taken from biomes, and one can be put on top of another | observed: original source; beside Java | `biomes.rs`, `modifiers.rs` | rule:features_come_and_go rule:features | coded |
| B9 | Creatures and their costs are added to and taken from biomes | observed: original source | `biomes.rs` | rule:creatures | coded |
| B10 | Climate and effects of biomes are replaced. Effects that aren't named go back to the usual | observed: original source; beside Java and in both windows | `biomes.rs` | rule:weather_and_looks | coded |
| B11 | Five ways to put a biome in the world: add_points, dispatch_alternate_layout, force_placement, replace_fully, replace_partially, in that order of checking. A list of biomes (`multi_noise_biome_source_parameter_list`) can have places of its own under `lithostitched:biomes` | observed: original source; all five beside Java, 0 biome cells different | `injectors.rs`, `game/sampling.rs`, `game/engine.rs` | rule:each_kind_in_its_turn rule:a_value_is_asked_once rule:other_sources | coded |
| B12 | An injector can ask the climate, a region and any density function | observed: original source; beside Java | `injectors.rs` | rule:each_kind_in_its_turn | coded |
| B13 | Regions share the world by weight, sorted by their name | observed: original source; beside Java | `injectors.rs`, `data/lithostitched` | rule:each_kind_in_its_turn | coded |
| B14 | Density functions: axis, ceil, floor, sin, cos, sqrt, mix, select, shift, cellular, fast noise and the markers. `mix` keeps the original's mistake in its largest value: the game leaves out what it thinks can't matter, and so do we | observed: original source; beside Java | `density.rs`, `bounds.rs`, `leaf.rs`, `game/types.rs` | rule:small_ones rule:a_shift_cuts_towards_nought rule:cells_are_javas rule:a_cell_that_is_refused_gives_the_other_value rule:our_own_functions_in_the_games rule:the_old_seeds_reach_our_functions_through_a_name | coded |
| B15 | Fast noise: cellular, perlin and simplex, with every fractal and warp | observed: numbers from the original's own code | `fast_noise.rs` | rule:every_kind_gives_javas_numbers rule:wrong_files_are_refused | coded |
| B16 | A density function or a part of the noise router can be wrapped, more than once | observed: original source; beside Java | `density.rs`, `modifiers.rs` | rule:wrapping_twice_knows_the_first_and_the_last rule:a_wrapper_that_names_its_target_gets_it_as_it_was rule:the_router_and_where_players_start_get_the_wrapped_one | coded |
| B17 | Ground rules before or after a dimension's own, a rule by name, and the questions all_of, any_of, biome, slope and sample_density, in front of any rule, also the game's own stripes | observed: original source; beside Java | `surface.rs`, `modifiers.rs` | rule:conditions_say_the_same_in_the_games_words rule:our_own_rules_get_a_name rule:surface_rules_go_around_the_dimensions_own rule:the_games_stripes_under_a_slope | coded |
| B18 | Striped layers from a file: base, repeating and wrapped bands | observed: original source; beside Java | `surface.rs` | rule:bandlands_at_every_height | coded |
| B19 | Features: dungeon, large_dripstone, ore, structure_template, vines, well. A structure_template that is cut off joins its fences to the bare land beyond, as in Java | observed: original source; beside Java | `features.rs`, `game/pieces.rs` | rule:ore_in_stone_only rule:dripstone_between_floor_and_ceiling rule:vines_hang_down_a_wall rule:a_dungeon_with_chests_and_a_spawner rule:a_well | coded |
| B20 | Features that choose: composite (three ways to stop), select, placed and weighted_selector | observed: original source; beside Java | `compile.rs` | rule:choosing_features_goes_as_in_the_original rule:steps_and_whole_entries | coded |
| B21 | Block pickers: weighted and random_block, also inside each other, around the game's own pickers and in the game's own features | observed: original source; beside Java, the same blocks | `compile.rs`, `asked.rs`, `draws.rs`, `predicates.rs` | rule:pickers_become_the_games_own rule:a_long_list_is_drawn_from_as_the_original_does rule:picking_blocks | coded |
| B22 | Questions about blocks: block_state, grid, in_structure, matching_biomes, multiple_of, offset, random_chance, also in the game's own features | observed: original source; beside Java | `predicates.rs`, `compile.rs`, `asked.rs` | rule:questions_say_the_same_in_the_games_words rule:counting_blocks_around rule:states_places_and_chances | coded |
| B23 | Ten conditions for where a feature stands, and the steps condition, noise_slope and offset. A density function can be a name or be written out. On a flat world sample_density and sample_noise_router always say no, as in Java | observed: original source; beside Java | `placement.rs`, `density.rs` | rule:conditions rule:steps rule:a_condition_can_ask_our_functions | coded |
| B24 | Trees with a branched jungle or pine crown and with large mangrove roots, and decorators added to trees | observed: original source; beside Java | `game/trees/` | | coded |
| B25 | Entries are added to and taken from structure sets, pieces added to pools, and templates to lists | observed: original source; beside Java | `modifiers.rs` | rule:structure_sets rule:pools_and_their_processors | coded |
| B26 | Pool aliases are set on structures, also a group that picks the same place in several lists. Of two for the same pool the last wins | observed: original source; beside Java | `modifiers.rs`, `jigsaw.rs` | rule:pools_and_their_processors | coded |
| B27 | Pieces of a pool with rules: delegating (condition, how many, how far, how high, kept back until needed), guaranteed, limited and feature. A piece that one change file puts in several lists is counted once for all of them | observed: original source; beside Java | `jigsaw.rs`, `game/pieces.rs` | | coded |
| B28 | `lithostitched:jigsaw`: larger, with its own height, a cut at the ground, and rules for how far from the middle. The land and `/place structure` make the same building | observed: original source; beside Java | `jigsaw.rs`, `game/structures.rs` | | coded |
| B29 | A structure can have a condition for where it starts | observed: original source; beside Java | `structures.rs`, `game/structures.rs` | rule:structures_get_a_shell_for_conditions_and_attributes rule:a_wrapped_village_becomes_one_of_ours | coded |
| B30 | Processors: apply_random, block_swap, reference, condition, discard_input, schedule_tick, set_block, with the conditions all_of, any_of, matching_biomes, matching_blocks, not, position, random_chance and true, and two ways to change what is in a block. Also for `/place structure` | observed: original source; beside Java | `processors.rs`, `placing.rs`, `game/pieces.rs` | rule:each_changes_what_it_should rule:chance_goes_by_block_piece_or_structure rule:conditions_ask_about_the_block_and_its_place | coded |
| B31 | `schedule_tick` does nothing while land is made, and a placed building is cut off when it is too large, as in Java. The log says so in the same words. 26.4.1 skips blocks outside the chunk by itself, so each block is named once where 26.1.2 repeats it for every chunk. Horizon stops after 100 of the same lines a minute, for every mod | observed: a real 26.1.2 server with the original, all lines of three packs compared | `processors.rs`, `game/pieces.rs`, `game/land.rs` | | coded |
| B32 | The game's own buildings (mineshaft, stronghold, fortress, monument, mansion, ships, igloo, ruins, portals, fossils, end city, temples) go through a list of processors of their own | observed: original source; beside Java | `game/changed.rs`, `game/others.rs`, `game/kinds.rs`, `game/mansion.rs`, `game/monument.rs` | | coded |
| B33 | Ships, ruined portals, fossils and mansion rooms take their templates from lists, and ships get other wood | observed: original source; beside Java, blocks and chests | `ships.rs`, `game/ships.rs`, `game/mansion.rs` | rule:blocks_look_at_each_other played:fbf1ec3 three ships of the same woods, and a mansion | coded |
| B34 | In a structure with attributes the sky, stars, clouds, fog, water and light change over 40 ticks | observed: both real windows side by side, at three times of day | `atmosphere.rs`, `game/sky.rs`, mixins `sky_*` | rule:a_sky_comes_and_goes rule:attributes_replace_or_add rule:a_long_text_goes_in_pieces rule:only_our_kind_of_structure_has_attributes played:fbf1ec3 sky, fog, water and light at three times of day | coded |
| B35 | The game looks once in 5 ticks, with one counter for all dimensions together. In Java it therefore only ever looks in the 5th and the 10th when there are exactly 5 or 10 dimensions, and the sky in the buildings of the others never changes. In ours each dimension then has a counter of its own. Allowed by the pack owner (map, D106) | observed: a test player in both, with 4 dimensions and with 5 | `atmosphere.rs` | rule:every_dimension_has_its_turn rule:dimensions_are_in_the_servers_order | adapted |
| B36 | A structure that got its attributes or its condition from a change file is still found by the game: its sky changes and commands see that you are in it. In Java it isn't found any more. The maker mended that in 2.0.8. Allowed by the pack owner (map, D106) | observed: a test player on a real 26.1.2 server with the original; the maker's branch 26.4 | `structures.rs` | rule:only_our_kind_of_structure_has_attributes played:fbf1ec3 the sky changes in ours and not in Java | adapted |
| B37 | In a building three small things keep their usual look: the colour of night vision, whether the ground hides the sky below the world, and the usual drops from dripstone | observed: Horizon has no place to change them; nobody saw the difference in the game. Allowed by the pack owner (map, D106) | none | | adapted |
| B38 | Attributes of biomes and dimensions are set, over or beside the old ones | observed: both real windows side by side | `biomes.rs`, `engine.rs`, mixins `skies*` | rule:attributes_replace_or_add | coded |
| B39 | Tracks of a time of day are set. `append: false` does nothing, as in the original: the old tracks always stay | observed: original source; both real windows side by side | `engine.rs` | rule:attributes_replace_or_add | coded |
| B40 | A biome can have a time of day of its own. All that Minecraft asks a biome follows it: the look, music, sounds and particles, and rules for creatures, blocks, beds, anchors, buckets, raids and spawning. Four tiny things don't follow it exactly: at the biome's border firefly and creaking sounds and dripping lava go by where the player stands, bees that may leave in the rain also visit flowers then, a villager told to do something rare wanders, and cats that come with a new village don't look at the biome's moon. Allowed by the pack owner (map, D106) | observed: both servers with the same pack, by day and at night (`tools/tries/lithostitched-beside-java/hours.py`), and both real windows. The four from the source, not played. Music and sounds weren't listened to | `game/hours.rs`, `game/hours_creatures.rs`, `game/sky.rs`, `atmosphere.rs`, mixins `hour_*` | | adapted |
| B41 | Tags say which clothes a villager wears in a biome of another mod. The original's code names a tag `has_villager_type/snowy` that nothing asks: only `has_villager_type/snow` counts, in ours too | observed: original source; a new villager in both | `data/lithostitched/tags`, `biomes.rs`, mixin `villager_clothes` | | coded |
| B42 | The F3 screen can show the region you are in, only in a world of your own | observed: both real windows side by side | `atmosphere.rs` | | coded |
| B43 | Other mods add modifiers, biome injectors, regions, load predicates and kinds of modifiers from their own code | observed: original source; no other mod of ours uses it yet | `api.rs` | rule:other_mods_add_their_own rule:from_the_code_of_other_mods | coded |
| B44 | Its own tags, lists, regions and noises | data: files identical to the original's, some rewritten in 26.4's words | `data/lithostitched` | | coded |
| B45 | `override_terrain_adaptation` of the original's structures does nothing. That is a mistake of the original on NeoForge, and it is in ours too | observed: a real 26.1.2 server with the original, with and without it the same land | `structures.rs` | | coded |
| B46 | Four things that stop Java while it makes land do no harm here: a wrapped piece without anything in it, ground rules for two dimensions with the same settings, an alias to an empty tag, and a feature added to a biome that has it already. Allowed by the pack owner (map, D106) | observed: all four tried on a real 26.1.2 server with the original, and in ours. The alias was only read in ours, no village was looked at | `modifiers.rs`, `biomes.rs`, `game/pieces.rs` | | adapted |
| B47 | "true" and "false" in quotes in the settings file count as true and false. In Java such a line counts as not there, so the setting stays as it is at first. Allowed by the pack owner (map, D107) | observed: original source. Not played in Java | `settings.rs` (`Settings::of`) | rule:a_file_somebody_wrote | adapted |
| B48 | Two biomes with their own time of day may have different rules. In Java the world then doesn't open: "Timeline has no track for". A repair is in the maker's branch for 26.3 (#160). Allowed by the pack owner (map, D106) | observed: a real 26.1.2 server with the original stopped; in ours a zombie and a player crossed the border and back, also after opening the world again (`border.py`) | `game/hours.rs` | | adapted |
| B49 | Players always see a biome's own time of day. In Java a server only tells their game about it when something else changed that Minecraft biome too. The maker's other changes to biomes do tell it. Allowed by the pack owner (map, D106) | observed: both real windows, with and without another change. Only on a server, not in single player | `atmosphere.rs` | | adapted |
| B50 | Biomes that a file adds with `add_points` come only in the world that the file names. In Java they also come in every other world with the same list of biomes. Allowed by the pack owner (map, D106) | observed: two worlds with the overworld's list, both servers: 24 of 24 spots in the second one in Java, 0 of 24 in ours | `injectors.rs` | rule:each_kind_in_its_turn | adapted |
| B51 | Processors that a file gives to the pieces of a list reach only that list, once. In Java they also reach other lists that got the same piece from one change file, and run twice when both are named. Allowed by the pack owner (map, D106) | observed: new land with the same pieces in two lists, both servers | `modifiers.rs` | rule:pools_and_their_processors | adapted |

## Libraries

| Library | What this mod uses from it | Decision and reason |
|---|---|---|
| ApolloLib (inside the original's file) | The settings file, and conditions for packs in it | Written here: the settings are two switches |
| FastNoiseLite (copied in the original) | Its noise | Written here in Rust from the same source, MIT |
| TerraBlender (optional) | Not getting in its way | Not needed: Horizon does that mod's work itself |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B14, B17 | Density functions and ground questions of a mod that know the seed and the noises | `RandomState`, `SurfaceRules.Context` | not asked |
| B28, B32 | Kinds of structures of a mod | `StructureType` | not asked |
| B34 | One place where every attribute of the sky is asked | `EnvironmentAttributeSystem` | not asked |
| B37 | The same for night vision and dripstone | `EnvironmentAttributeProbe` | not asked |
| B40 | One place where every rule of a biome is asked, with where. Horizon works many of them out of the time of day itself, so this mod changes 46 places and copies how creatures tick | `EnvironmentAttributeSystem` | not asked |

## Speed and threads

Seconds for 256 new chunks on one computer, both servers warmed up, the same data pack:

| Pack | Java | Ours |
|---|---|---|
| Features and pickers (`w1`) | 6.5 to 8.2 | 1.6 to 1.8 |
| Large ores (`big`) | 3.3 to 3.7 | 1.5 to 1.7 |
| Painted ground (`surface`) | 6.8 to 7.5 | 4.6 to 7.3 |
| Without a pack | not measured | 2.1 to 2.5, and Horizon without the mod 2.2 to 3.1 |

Buildings were only measured in ours: 1.5 to 1.8. Land is made by many threads at once. What they share is read only, but for what
waits for a chunk that isn't there yet (`game/waiting.rs`), which is behind a lock.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| With `log_debug_messages` on, the line about a chain of fallback pools is missing | One line fewer in the log than in Java |
| Mods can't add their own conditions, targets, bands or pickers from code yet | A mod that does so in Java needs it here first. None that we know of |
| `neoforge:overlays` in the packs of others aren't read by Horizon | A pack that switches folders by this mod's settings shows only its main folder |
| For structures of other mods the place of a condition is known to 4 blocks only | A condition that differs within 4 blocks can say something else |
| Horizon's options for old worlds and its own salt for structures don't reach `lithostitched:jigsaw` | Old worlds have no soft edge around these structures |
| The mixins and modules fit one Horizon build only | The build must be kept, or they are checked again on the next one |
| A named ground rule that worlds of the old and the new kind of chance both use gets the overworld's stripes, where they stand under a slope or a density | Stripes at another height in such a second world. No pack we know of does it |
| The wrong largest value of `mix` isn't followed through splines, the game's blended noise, and noises whose range the game works out by itself | Java leaves out a part of the land there that ours makes. Only with a `mix` inside one of those |
| Music and sounds of a building and of a biome's own time of day were never listened to | A mistake there would only be heard |
| `game/hours_creatures.rs` is a copy of how Horizon ticks creatures | After a new Horizon it has to be made again with `tools/tries/lithostitched-beside-java/creatures.py`, or creatures there behave as in the old one |
