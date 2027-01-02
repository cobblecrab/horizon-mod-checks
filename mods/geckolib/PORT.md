# Port: GeckoLib

- Original: GeckoLib 5.5.3, NeoForge, Minecraft 26.1.2, https://modrinth.com/mod/geckolib
- Licence: MIT / MIT -> publishable (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native, with mixins and modules in the game. A library: other mods write `use geckolib::...`
- Scope of this version: what the original does for the mods in this pack, but for B36 and what the rows below call `adapted` or `coded`.

## Parts list

Every package of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| Reading model files | `loading/definition/geometry`, `cache/model`, `BakedModelCache` | B1 |
| Reading animation files | `loading/definition/animation`, `cache/animation`, `BakedAnimationCache` | B2 |
| Finding files, reloading | `loading/loader`, `GeckoLibResources`, `model` | B3 |
| Formulas in files | `loading/math` | B4, B5 |
| Easing | `EasingType`, `EasingState` | B6 |
| Animations one after another | `RawAnimation`, `LoopType`, `AnimationTimeline`, `DefaultAnimations` | B7 |
| Playing them | `AnimationController`, `AnimationPoint`, `AnimationProcessor`, `ControllerState`, `AnimationTest` | B8, B9 |
| Sounds, particles and instructions in an animation | `cache/animation/keyframeevent`, `KeyFrameEvent`, `keyframehandler` | B10, B41 |
| Who moves apart from whom | `animatable`, `animatable/instance`, `animatable/manager` | B11 |
| Movements without a controller | `animatable/stateless` | B12 |
| What a renderer knows | `constant/dataticket`, `DataTickets`, `GeoRenderState`, `RenderStateUtil` | B13 |
| Drawing a model | `GeoRenderer`, `RenderPassInfo`, `BoneSnapshots`, `PerBoneRender`, `RenderUtil`, `mixin/client/ModelFeatureRendererMixin` | B14, B15 |
| Pictures | `renderer/texture`, `TextureManagerMixin` | B16 |
| Blocks | `GeoBlockRenderer`, `GeoBlockEntity` | B17 |
| Mobs and thrown things | `GeoEntityRenderer`, `DirectionalProjectileRenderer`, `GeoEntity`, `EntityRendererMixin` | B18, B19, B20, B43, B44 |
| Mobs with another look | `GeoReplacedEntityRenderer`, `GeoReplacedEntity` | B21 |
| Items | `GeoItemRenderer`, `GeckolibItemSpecialRenderer`, `GeoItem`, `SpecialModel*Mixin` | B22 |
| Armour | `GeoArmorRenderer`, `HumanoidArmorLayerMixin`, `HumanoidModelMixin`, `PlayerModelMixin`, `VanillaModelModifier` | B23, B24 |
| Anything else | `GeoObjectRenderer`, `StatelessGeoObject` | B26 |
| Layers | `TextureLayerGeoLayer`, `AutoGlowingGeoLayer`, `CustomBoneTextureGeoLayer`, `BlockAndItemGeoLayer`, `ItemInHandGeoLayer` | B25 |
| Messages from the server | `network`, `SyncedSingletonAnimatableCache` | B28 |
| Numbers of items | `AnimatableIdCache`, `mixin/common` | B27, B29, B34, B35 |
| Vanilla armour on bones, dyed parts, events | `ItemArmorGeoLayer`, `DyeableGeoArmorRenderer`, `event`, `GeckoLibEvents` | B36 |
| Loader start-up and tools for programmers | `platform`, `service`, `package-info`, `DeferredCache`, `CompoundException`, `MiscUtil`, `ClientUtil` | not needed: Horizon's own calls do this |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`. "Both windows" means: the real Java game and Horizon's, next
to each other with the same try mod, pictures compared dot by dot. What that didn't cover is in `MOD.md`, "Checks".

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | A `.geo.json` becomes bones, cubes and corners in the same places, with both ways of writing pictures, mirrored and inflated cubes, and the same refusals and warnings | observed: original source and its answers | `model_file.rs`, `model.rs`, `json.rs` | rule:like_java played:0.1 both windows, 24 models of other mods | done |
| B2 | A `.animation.json`: keyframes in every way of writing, sounds, particles, instructions, locators, and the same refusals. A movement with a mistake is left out, the rest stays | observed: original source and its answers | `animation_file.rs` | rule:like_java played:0.1 both windows | done |
| B3 | Files are found by the mod's folders, checked, and read again at F3+T. A missing one is said once and drawn as purple and black | observed: original source | `resources.rs`, `reload.rs`, `geo_model.rs` | played:0.1 both windows | done |
| B4 | Formulas: every operator, function and way of writing, `variable`, `temp`, `return`, `?:`, `??`, with Java's exact rounding | observed: original source and its answers | `math`, `java.rs` | rule:like_java | coded |
| B5 | All questions a formula can ask (`query....`), about the thing, the player and the world. In Java a mob answers those about itself; here the mod that has the mob answers them in `Subject::query`, and what it doesn't answer is 0 | observed: original source and its answers | `queries.rs`, `game/faces.rs` | rule:like_java played:0.1 both windows, only those the 24 models use | done |
| B6 | Every kind of easing, with its argument, own ones too | observed: original source and its answers | `easing.rs` | rule:like_java | coded |
| B7 | Animations in a row, repeated, held, with waits, and own ways to end | observed: original source and its answers | `raw_animation.rs`, `timeline.rs`, `default_animations.rs` | rule:like_java | coded |
| B8 | Controllers: states, transitions, speed, additive ones, triggered ones, and one that takes over from another | observed: original source and its answers | `controller.rs`, `point.rs`, `manager.rs` | rule:like_java played:0.1 both windows | done |
| B9 | Mistakes of 5.5.3 that change a movement are the same here. `MOD.md` lists them | observed: original source and its answers | `controller.rs`, `easing.rs`, `math` | rule:like_java | coded |
| B10 | Sounds, particles and instructions in an animation are told to the mod at the same moment, once | observed: original source and its answers | `controller.rs` | rule:like_java | coded |
| B11 | Every block, mob and item with a number moves by itself. What's gone is forgotten | observed: original source | `instances.rs` | played:0.1 both windows | done |
| B12 | A movement can be played without a controller, and stopped | observed: original source | `manager.rs`, `network.rs` | rule:a_row_of_animations_travels played:0.1 both windows, only a mob | done |
| B13 | Mods keep and read what they want between looking at a thing and drawing it | observed: original source | `render_state.rs` | played:0.1 both windows | done |
| B14 | A model is drawn at the same place, size, turn, colour, light and red as in Java, with bones moved, hidden or drawn apart | observed: original source and its answers | `render.rs`, `pose.rs`, `faces.rs`, mixin `faces` | rule:like_java played:0.1 both windows | done |
| B15 | Ways of drawing: solid, half transparent, shining, energy swirl, outline | observed: original source | `render_type.rs`, `game/faces.rs` | played:0.1 both windows | done |
| B16 | Pictures from any folder of the mod; half transparent dots are solid where Java draws them solid | observed: original source | `game/pictures.rs`, mixin `pictures` | played:0.1 both windows | done |
| B17 | Blocks: turned by their direction, moving by themselves | observed: original source | `block.rs` | played:0.1 both windows, 22 of 24 the same, B32 is about the others | done |
| B18 | Mobs: body and head turned, dying, shaking, upside down, invisible, riding, hurt | observed: original source | `entity.rs`, `game/faces.rs` | played:0.1 both windows; a bigger and a sleeping mob can't be compared, see API gaps | done |
| B19 | An invisible one with the Glowing effect gets a white line | observed: original source, seen in the real game | `entity.rs` | played:0.1 both windows | done |
| B20 | Thrown things, and those that fly with their point ahead | observed: original source | `entity.rs` | played:0.1 both windows | done |
| B21 | A mob of the game with another look, and that look's shadow | observed: original source | `entity.rs`, `shadow.rs`, mixin `shadows` | rule:a_shadow_belongs_to_the_look_of_its_own_mob played:0.1 both windows, a cow, also a baby, a big and an invisible one | done |
| B22 | Items: in the world, in both hands, in windows and in the bar, each place with its own movement when the mod wants | observed: original source | `item.rs`, `game/items.rs`, mixins `items`, `lit_items` | played:0.1 both windows | done |
| B23 | Armour follows the wearer's body: players, mobs, babies, armour stands, the little player in the inventory. The game's own armour isn't drawn under it | observed: original source | `armor.rs`, `game/armor.rs` and its mixins | played:0.1 both windows | done |
| B24 | Shining parts of armour can be seen, as on Windows. On Linux the original hides them behind the armour | observed: original source, Linux seen in the real game | `layers.rs` | played:0.1 on Linux only | done |
| B25 | Layers: another picture over the model, shining parts, one bone with its own picture, items and blocks on bones, items in the hands of a mob | observed: original source | `layers.rs` | played:0.1 both windows | done |
| B26 | Anything a mod wants, drawn wherever it wants | observed: original source | `object.rs` | | coded |
| B27 | The hand doesn't move when only an item's number changes | observed: original source | `lib.rs` `should_cause_reequip_animation_in_slot` | | coded |
| B28 | A server starts or stops a movement of a block, mob or item, for everybody who sees it | observed: original source | `network.rs` | rule:a_message_looks_as_in_java rule:places_go_there_and_back played:0.1 both windows, one player | done |
| B29 | A server gives an item a number of its own, each only once in a world, also after a restart | observed: original source | `stack_ids.rs`, `item.rs` | played:0.1 the number went on after a restart | done |
| B30 | What stops the original's game doesn't stop ours: a transition to an animation that isn't there, a stepped easing with less than 2 steps, an animation set to a time before its start, `query.health` of a block, `math.random_integer` without room. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source and its answers | `controller.rs`, `easing.rs`, `queries.rs`, `math` | rule:like_java | adapted |
| B31 | `query.actor_count`: a few kinds of things have their own rule for when they're in view, and ours doesn't have all of those: a guardian's beam, a shulker that jumps, a falling block, a block in a minecart, a rocket on a player, an End crystal's beam, a mob on a lead, a dragon head that is worn. An item that the player holds in the picture in the inventory gets the player's number. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source, the game's own code | `in_view.rs`, `game/faces.rs` | rule:everything_has_its_own_distance played:0.1 beside Java, everything but these | adapted |
| B32 | A whole model drawn as a glowing layer. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source, seen in the real game | `game/faces.rs` | played:0.1 both windows, 2 blocks | adapted |
| B33 | Light on see-through and stretched items, flicker on flat parts. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: seen in the real game | `game/faces.rs`, `item.rs` | played:0.1 both windows | adapted |
| B34 | Items without a number go by what they are. In Java by their place in the memory. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source | `item.rs` `id_of` | | adapted |
| B35 | Items with different numbers don't stack, and a split stack keeps its number. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source | `item.rs` | | adapted |
| B36 | `ItemArmorGeoLayer`, `DyeableGeoArmorRenderer`, blocks on the bones of an item, GeckoLib's own events. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source | | | dropped |
| B37 | The Glowing effect draws a line around visible mobs and armour, as around every other mob. The original draws none, by mistake. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source, seen in the real game | `entity.rs` | played:0.1 mobs, held things, armour, a red team, behind a wall, armour stands | adapted |
| B38 | `query.actor_count`: how many things are in view. A mob gets how many came before it, blocks get all, the player's own hands get 0. Only counted when a formula asks | observed: original source, the game's own code | `in_view.rs`, `game/faces.rs` | rule:things_keep_the_order_in_which_they_came played:0.1 the same numbers as Java for blocks, mobs, and items held, worn and on the ground | done |
| B39 | `query.has_cape`: also when the cape is switched off | observed: original source | `game/remote.rs` | | coded |
| B40 | A server that plays a movement which does at the end what its own file says (`thenPlay`, `thenPlayXTimes`) sends nothing, and the log says why. The original can't put that in a message and throws out everybody who sees the thing, also a player alone. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source, seen in the real game and on a real server | `network.rs` `pack` | rule:a_row_of_animations_travels | adapted |
| B41 | The ready-made sound player: `sound`, `sound\|volume` or `sound\|volume\|pitch` in an animation file is played where the thing is, under "Friendly Creatures" as in the original. A sound that can't be read isn't played and the log says so; the original stops the game. Allowed by the pack owner on December 29, 2026 (map, D106) | observed: original source | `sounds.rs` | rule:a_sound_is_read_as_in_java played:0.2.2 both windows: Java showed the subtitles, ours handed the same two sounds to the game at 0.5 and 1.5 seconds. Our test game has no sound, so nobody heard it | adapted |
| B42 | What a mob holds knows who holds it: a drawn bow, a compass, a clock, a loaded crossbow, a shield, also another mod's | observed: original source | `faces.rs`, `layers.rs`, `game/held.rs` | played:0.2.2 both windows, but for another mod's shield, a raised shield and a trident being aimed | done |
| B43 | Something that spins with Riptide lies flat and turns | observed: original source | `entity.rs`, `game/faces.rs` | | coded |
| B44 | The name of a GeckoLib mob is seen from 256 blocks, not 64 | observed: original source | mixin `names` | played:0.2.2 both windows, 55, 75 and 95 blocks | done |
| B45 | An item that can't break: `query.remaining_durability` is 1. A controller that was removed by name is made again when its movement is played | observed: original source | `item.rs`, `manager.rs` | | coded |

## Libraries

| Library | What the original uses it for | Decision and reason |
|---|---|---|
| Gson, JOML | Reading files, 3D arithmetic | Own code with the same answers: `json.rs`, `pose.rs` |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B14, B15 | Drawing faces with their own light direction, solid or not, among the game's own | `SubmitNodeCollector.submitCustomGeometry` | not asked |
| B16 | Pictures from other folders than the game's | `TextureManager` | not asked |
| B18 | What a client knows of another mob: how fast it walks, that it swings, shakes or sprints, what it holds. A mob made by a mod doesn't get bigger from `minecraft:scale` and doesn't lie down in a bed | `Entity`, `LivingEntity` | not asked |
| B18 | Whether something that isn't alive swims, glides or sits: its pose is always standing here | `Entity.getPose` | not asked |
| B21 | The shadow of a mob with another look | `EntityRenderer.shadowRadius` | not asked |
| B23 | Leaving out the game's armour for one item, on a mob and on an armour stand | `HumanoidArmorLayer` | not asked |
| B35 | What counts when two items are compared for stacking | `ItemStack.isSameItemSameComponents` | not asked |

## Speed and threads

Nothing was measured yet. On a server it only works when a mod starts a movement, and writes one number to the world after a tick in
which an item got one. Drawing happens on the game's own drawing thread. Files are read once and shared. Movements of what's gone are
forgotten every 10 seconds. The last number is shared by all regions, and counted without a lock.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| The mixins and modules fit one Horizon build only | The build must be kept, or they are checked again on the next one |
| B36 | A mod that needs one of these can't be finished |
| B40 | A mod that starts such a movement from the server stands still. In Java it would throw its players out |
| GeckoLib 5.6 changed names and mended mistakes | A mod made for 5.6 may move differently here |
