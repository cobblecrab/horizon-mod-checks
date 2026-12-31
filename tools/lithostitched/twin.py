#!/usr/bin/env python3
"""Writes the twin run's script for Lithostitched: twin.py > tools/twin/scripts/lithostitched/twin.toml

The mod has no blocks or items. All it does is in the land, so a world has a data pack that uses it, written by packs.py in the words of both
Minecraft versions. The ground is flat there: two Minecraft versions make hills a little differently, but not flat ground. Then the blocks
of each kind are counted in small boxes. land.py plays the same packs on real land, and compares every block.
"""
import copy
import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from twin_cases import Script, at, shows  # noqa: E402

L = "lithostitched:"
GAMES = {"java": 101, "ours": 129}
FILLED = ["Successfully filled", "No blocks were filled"]
EITHER = ["Test passed", "Test failed"]
# The ground's top is where the twin run stands, then a cave of 35 high, a roof of stone and grass
LAYERS = [("bedrock", 1), ("deepslate", 2), ("stone", 1), ("air", 35), ("stone", 20), ("dirt", 3), ("grass_block", 1)]
# The same with a low gap in the roof: a dungeon wants a floor, a ceiling above its fourth block, and a way in
GAP = [*LAYERS[:4], ("stone", 2), ("air", 4), ("stone", 14), *LAYERS[5:]]
CAVE, ROOF, OUTSIDE = (-4, 34), (35, 58), (59, 90)


def flat(biome, layers=LAYERS, features=True, structures=()):
    return {"type": "minecraft:overworld", "generator": {"type": "minecraft:flat", "settings": {
        "biome": biome, "features": features, "lakes": False, "structure_overrides": list(structures),
        "layers": [{"block": f"minecraft:{block}", "height": height} for block, height in layers]}}}


def pack(groups, change=None):
    """What packs.py writes for these groups, on flat ground: {game: {path: JSON}}"""
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([sys.executable, str(HERE / "packs.py"), groups, folder], check=True)
        out = {game: {str(p.relative_to(Path(folder) / game)): json.loads(p.read_text()) for p in sorted((Path(folder) / game).rglob("*.json"))}
               for game in GAMES}
    for files in out.values():
        for path in [p for p in files if "/lithostitched/region/" in p or "/biome_injector/" in p]:
            del files[path]  # they ask for land with several biomes
        if change:
            change(files)
    return out


def own(files):
    """A pack that says the same in both games."""
    return {game: copy.deepcopy(files) for game in GAMES}


def world(packs, more=""):
    """A world's settings: its data pack for both games."""
    # Horizon keeps its own flat ground, also with a pack that says something else, unless the server asks for normal ground
    lines = ['properties = { level-type = "minecraft:normal" }', *([more] if more else [])]
    lines.append("[world.files]")
    for game, name in (("java", "java"), ("ours", "horizon")):
        files = {f"world/datapacks/try/{path}": json.dumps(value, separators=(",", ":")) for path, value in sorted(packs[game].items())}
        files["world/datapacks/try/pack.mcmeta"] = json.dumps({"pack": {"description": "try", "min_format": GAMES[game], "max_format": GAMES[game]}})
        lines.append(f"{name} = {{ " + ", ".join(f"{json.dumps(path)} = {text(value)}" for path, value in files.items()) + " }")
    return "\n".join(lines)


def text(value):
    return f"'{value}'" if "'" not in value else json.dumps(value)


def on_flat(biome="try:mild", layers=LAYERS):
    """Flat ground leaves out what a biome does in the two steps for structures, so those go in other steps here."""
    def change(files):
        for path, value in files.items():
            if "/worldgen_modifier/" in path and value.get("step") in ("underground_structures", "surface_structures"):
                value["step"] = {"underground_structures": "local_modifications", "surface_structures": "vegetal_decoration"}[value["step"]]
        files["data/minecraft/dimension/overworld.json"] = flat(biome, layers)
    return change


def count(kinds, *levels):
    """How many blocks of each kind there are in the chunk around the middle and the one beside it, in boxes of 8 by 16. Counting takes them away."""
    return [f"command fill {at(x, low, -8)} {at(x + 7, high, 7)} minecraft:air replace minecraft:{kind}"
            for kind in kinds for low, high in levels for x in (-8, 0, 8)]


script = Script({"mixes": 1, "ores": 1, "marks": 1, "rooms": 1, "low": 1, "houses": 1, "hours": 1, "growing": 1, "mended": 1, "placed": 1, "wrong": 1, "same": 1, "twice": 1})
settings = {}
COUNTED = "The run asks more than once there until all is at rest, and counting takes the blocks away. land.py makes the same land with threads, see own.toml"
NOBODY = "with regions on Horizon's console finds no player, with or without a mod"
ASLEEP = "Who left while asleep still sleeps when they come back to Horizon. In Java they got up. A bed at night does the same without the mod"
SPOTS = 4  # each has other chunks, and so other chances


def land(kind, name, kinds, *levels, spots=SPOTS, by_chance={}, **more):
    """`by_chance`: what Java itself makes differently from one start to the next at these places."""
    for n in range(1, spots + 1):
        script.case(f"{name}, place {n}", [], count([one for one in kinds if n not in by_chance.get(one, ())], *levels), FILLED, kind=kind, alone=False, plain=False,
                    nothing_left="counting takes the blocks away", not_with=dict.fromkeys(("parallel", "regions", "reopen"), COUNTED), **more)


wool = [f"{color}_wool" for color in ("red", "yellow", "green", "orange", "purple", "pink", "black", "white", "gray", "cyan", "brown", "lime", "magenta")]
settings["mixes"] = world(pack("lists", on_flat()))
land("mixes", "features that choose", wool, CAVE, ROOF)

settings["ores"] = world(pack("ore,w1,ch", on_flat()))
land("ores", "ores", ["iron_block", "gold_block", "lapis_block", "glass"], CAVE, ROOF)

concrete = [f"{color}_concrete" for color in ("red", "orange", "yellow", "lime", "green", "cyan", "blue", "purple", "magenta", "black", "white")]
settings["marks"] = world(pack("conditions", on_flat("try:cold")))
land("marks", "conditions for where something stands", concrete, CAVE, ROOF, OUTSIDE)

settings["rooms"] = world(pack("dripstone,vines,well", on_flat()))
land("rooms", "dripstone, vines and wells", ["vine", "quartz_block", "sandstone_slab", "suspicious_sand", "sandstone", "water"], CAVE, ROOF, OUTSIDE, by_chance={"quartz_block": [1], "vine": [1, 2]})


def low(files):
    """One dungeon in the corner of every chunk, on the gap's floor, so that no two are in each other's way."""
    on_flat(layers=GAP)(files)
    files["data/try/worldgen/placed_feature/dungeon2.json"]["placement"] = [
        {"type": "minecraft:height_range", "height": {"type": "minecraft:uniform", "min_inclusive": {"absolute": -23}, "max_inclusive": {"absolute": -23}}}]


settings["low"] = world(pack("dungeon", low))
land("low", "dungeons", ["spawner", "chest", "red_wool", "blue_wool", "mossy_cobblestone", "cobblestone"], ROOF)

settings["houses"] = world(pack("b_house,b_rot", on_flat()))
land("houses", "buildings that a feature puts down", ["oak_stairs", "oak_planks", "oak_log", "oak_fence", "cobblestone", "mossy_cobblestone", "cobblestone_stairs", "bookshelf",
     "blackstone", "polished_blackstone_bricks", "cracked_polished_blackstone_bricks", "stone_bricks", "mossy_stone_bricks", "netherrack", "lava", "dirt_path"], ROOF, OUTSIDE)

# ---- a biome with a time of day of its own: the savanna turns every rule around, beside a desert that keeps them
G = "minecraft:gameplay/"


def always(value):
    return {"keyframes": [{"ticks": 0, "value": value}]}


def hours(tracks):
    return own({
        "data/try/lithostitched/worldgen_modifier/hours.json": {"type": L + "set_biome_timeline", "biomes": "minecraft:savanna", "timeline": "try:hours"},
        "data/try/timeline/hours.json": {"clock": "minecraft:overworld", "period_ticks": 24000, "tracks": tracks},
        "data/minecraft/dimension/overworld.json": flat("minecraft:desert", [("bedrock", 1), ("sandstone", 3)], False)})


settings["hours"] = world(hours({
    G + "monsters_burn": always(False), G + "snow_golem_melts": always(False), G + "water_evaporates": always(True), G + "fast_lava": always(True),
    G + "piglins_zombify": always(False), G + "creaking_active": always(True), G + "bees_stay_in_hive": always(True), G + "respawn_anchor_works": always(True),
    G + "bed_rule": always({"can_sleep": "always", "can_set_spawn": "never"}),
    G + "sky_light_level": {"modifier": "multiply", "keyframes": [{"ticks": 1000, "value": 1.0}, {"ticks": 7000, "value": 0.1}, {"ticks": 13000, "value": 1.0},
                                                                  {"ticks": 20000, "value": 3.0}]}}))
NOON = "time set 6000"
BIOMES = {"desert": [], "savanna": ["fillbiome ~-8 ~-4 ~-8 ~23 ~15 ~23 minecraft:savanna"]}


def cage(x, z, high=3):
    return [f"fill {at(x - 1, 0, z - 1)} {at(x + 1, high - 1, z + 1)} minecraft:glass", f"fill {at(x, 0, z)} {at(x, high - 1, z)} minecraft:air"]


def hour(name, do, watch, answers, never=None, empty=None, left_out=None, **more):
    """The same in both biomes. `answers`: what Java has to answer in each. `never`: which questions get a no there from start to end."""
    for biome, first in BIOMES.items():
        extra = {"kind": "hours", "plain": False, "alone": False} | copy.deepcopy(more)
        if says := (never or {}).get(biome):
            extra["never"] = dict.fromkeys(says, f"in the {biome} the rule says so")
        if left := (empty or {}).get(biome):
            extra["nothing_left"] = left
        if why := (left_out or {}).get(biome):
            extra["not_with"] = extra.get("not_with", {}) | why
        # Minecraft 26.4.1 says no to a time that it already is, so those that share a server set it before they start
        if extra["alone"]:
            first = ["time set 5000", NOON, *first]
        else:
            extra["before"] = [NOON]
        script.case(f"{name}, in the {biome}", first + do, watch, answers[biome] if isinstance(answers, dict) else answers, **extra)


YES, NO = "Test passed", "Test failed"
hour("a snow golem in the sun", cage(0, 0) + ['summon minecraft:snow_golem ~ ~ ~ {Tags:["golem"]}'],
     ["command execute if entity @e[tag=golem,distance=..3]"], {"desert": [NO], "savanna": [YES]}, ticks=120, read=[5, 120], empty={"desert": "it melts"})
hour("a zombie in the sun", cage(0, 0) + ['summon minecraft:zombie ~ ~ ~ {Tags:["sun"],PersistenceRequired:1b,Silent:1b,Health:1f}'],
     ["command execute if entity @e[tag=sun,distance=..3]"], {"desert": [NO], "savanna": [YES]}, ticks=400, read=[1, 400], empty={"desert": "it burns"})
hour("water from a dispenser", ['setblock ~ ~ ~ minecraft:dispenser[facing=up]{Items:[{Slot:0b,id:"minecraft:water_bucket",count:1}]}',
     "setblock ~1 ~ ~ minecraft:redstone_block"], [shows(0, 1, 0, "minecraft:water"), "command data get block ~ ~ ~ Items[0].id"],
     {"desert": [YES, "minecraft:bucket"], "savanna": [NO, "minecraft:bucket"]}, never={"savanna": ["minecraft:water"]}, ticks=12, read=[12])
hour("a wet sponge", ["setblock ~ ~ ~ minecraft:wet_sponge"], [shows(0, 0, 0, "minecraft:wet_sponge"), shows(0, 0, 0, "minecraft:sponge")], EITHER,
     never={"desert": ["minecraft:sponge"], "savanna": ["minecraft:wet_sponge"]}, ticks=3, read=[3])
hour("lava that runs", ["fill ~-7 ~ ~-1 ~7 ~ ~1 minecraft:glass", "fill ~-6 ~ ~ ~6 ~ ~ minecraft:air", "setblock ~ ~ ~ minecraft:lava"],
     [shows(x, 0, 0, "minecraft:lava") for x in range(-6, 7)], EITHER, ticks=95, read=[5, 15, 25, 35, 45, 65, 95])
hour("a creaking heart", ["setblock ~ ~ ~ minecraft:pale_oak_log", "setblock ~ ~2 ~ minecraft:pale_oak_log", "setblock ~ ~1 ~ minecraft:creaking_heart[natural=true]"],
     [shows(0, 1, 0, f"minecraft:creaking_heart[creaking_heart_state={state}]") for state in ("awake", "dormant")], EITHER,
     never={"desert": ["creaking_heart_state=awake"], "savanna": ["creaking_heart_state=dormant"]}, ticks=40, read=[40])
bee = '{entity_data:{id:"minecraft:bee"},min_ticks_in_hive:20,ticks_in_hive:0}'
hour("bees in their hive", [f"setblock ~ ~ ~ minecraft:beehive[facing=south]{{bees:[{bee},{bee}]}}"],
     ["command execute if data block ~ ~ ~ bees[0]", "command execute if data block ~ ~ ~ bees[1]"], {"desert": [NO], "savanna": [YES]},
     ticks=60, read=[5, 60], empty={"desert": "they fly out"}, alone=True)
hour("a daylight sensor", ["setblock ~ ~ ~ minecraft:daylight_detector", "setblock ~1 ~ ~ minecraft:comparator[facing=west]"], ["command data get block ~1 ~ ~ OutputSignal"],
     ["has the following block data"], ticks=185, read=[25, 65, 105, 145, 185],
     step=[{"at": t, "do": [f"time set {hour}"]} for t, hour in ((1, 1000), (41, 6000), (81, 10000), (121, 13500), (161, 19000))], alone=True)
# Bert stays awake, else the night is skipped
hour("a bed at noon", ["setblock ~ ~ ~ minecraft:red_bed[facing=north,part=head]", "setblock ~ ~ ~1 minecraft:red_bed[facing=north,part=foot]"],
     ["heard Anna", "above Anna", "command execute if data entity @@Anna@@ sleeping_pos", "command execute if data entity @@Anna@@ respawn"],
     {"desert": [YES, "no_sleep"], "savanna": [YES, NO, "players_sleeping"]}, never={"desert": ["sleeping_pos"], "savanna": ["respawn"]}, not_with={"regions": NOBODY}, left_out={"savanna": {"reopen": ASLEEP}}, ticks=12, read=[12],
     players=["Anna", "Bert"], where={"Anna": ["~", "~", "~2"], "Bert": ["~", "~", "~6"]}, step=[{"at": 3, "do": ["!Anna use_on 0 0 1 1"]}], mode="survival")
# Obsidian under Anna: over the hole of the burst a robot player would hang in the air, and Horizon throws one out for that
hour("an anchor for the Nether", ["fill ~-1 ~-1 ~1 ~1 ~-1 ~3 minecraft:obsidian", "setblock ~ ~ ~ minecraft:respawn_anchor[charges=2]", "effect give @a[distance=..9] minecraft:resistance 60 9 true"],
     [shows(0, 0, 0, "minecraft:respawn_anchor"), "command execute if data entity @@Anna@@ respawn"], {"desert": [NO], "savanna": [YES]}, not_with={"regions": NOBODY}, ticks=12, read=[12],
     players=["Anna"], where={"Anna": ["~", "~", "~2"]}, step=[{"at": 3, "do": ["!Anna use_on 0 0 0 1"]}], mode="survival", empty={"desert": "it bursts"})
hour("a bucket of water", ["item replace entity @@Anna@@ weapon.mainhand with minecraft:water_bucket"],
     [shows(0, 0, 0, "minecraft:water"), "items all"], {"desert": [YES], "savanna": [NO]}, never={"savanna": ["minecraft:water"]}, ticks=8, read=[8],
     players=["Anna"], where={"Anna": ["~", "~", "~2"]}, step=[{"at": 3, "do": ["!Anna look 180 45"]}, {"at": 4, "do": ["!Anna use"]}], mode="survival")

settings["growing"] = world(hours({G + "eyeblossom_open": always(True), G + "turtle_egg_hatch_chance": always(1.0)}))
FAST = ["gamerule random_tick_speed 3000"]
hour("a flower that opens at night", FAST + ["setblock ~ ~-1 ~ minecraft:grass_block", "setblock ~ ~ ~ minecraft:closed_eyeblossom"],
     [shows(0, 0, 0, "minecraft:open_eyeblossom"), shows(0, 0, 0, "minecraft:closed_eyeblossom")], EITHER,
     never={"desert": ["open_eyeblossom"], "savanna": ["closed_eyeblossom"]}, ticks=20, read=[20], kind="growing", alone=True)
hour("turtle eggs by day", FAST + ["setblock ~ ~-1 ~ minecraft:sand", "setblock ~ ~ ~ minecraft:turtle_egg"],
     [shows(0, 0, 0, "minecraft:turtle_egg"), shows(0, 0, 0, "minecraft:air")], EITHER, never={"desert": ["minecraft:air"], "savanna": ["minecraft:turtle_egg"]},
     ticks=20, read=[20], kind="growing", alone=True)

# ---- what was wrong in 0.1
settings["mended"] = world(pack("mended", on_flat()))
land("mended", "this mod's questions in the game's own features", ["black_wool", "white_wool", "lime_wool", "pink_wool", "gray_wool", "brown_concrete"], ROOF, OUTSIDE)

settings["placed"] = world(own({
    "data/minecraft/dimension/overworld.json": flat("minecraft:plains", [("bedrock", 1), ("stone", 3)], False),
    "data/lithostitched/tags/worldgen/biome/has_villager_type/desert.json": {"values": ["minecraft:plains"]},
    "data/try/worldgen/template_pool/house.json": {"fallback": "minecraft:empty", "elements": [{"weight": 1, "element": {
        "element_type": "minecraft:single_pool_element", "location": "minecraft:village/plains/houses/plains_small_house_1", "projection": "rigid",
        "processors": {"processors": [{"processor_type": L + "block_swap", "blocks": {"minecraft:oak_planks": "minecraft:gold_block"}}]}}}]},
    "data/try/worldgen/structure/house.json": {"type": "minecraft:jigsaw", "biomes": "minecraft:plains", "step": "surface_structures", "spawn_overrides": {},
        "start_pool": "try:house", "size": 0, "start_height": {"absolute": 0}, "project_start_to_heightmap": "WORLD_SURFACE_WG",
        "max_distance_from_center": 80, "use_expansion_hack": False}}))
script.case("a new villager wears what the tag says", cage(0, 0) + ["summon minecraft:villager ~ ~ ~"],
            [f'command execute if entity @e[type=minecraft:villager,distance=..3,nbt={{VillagerData:{{type:"minecraft:{kind}"}}}}]' for kind in ("desert", "plains")],
            [YES, NO], kind="placed", plain=False, ticks=40, read=[20, 40], never={"minecraft:plains": "the tag names the desert's clothes for the plains"})
script.case("the place command keeps this mod's processors", ["place structure try:house ~ ~ ~"], count(["gold_block", "oak_planks", "cobblestone", "oak_stairs"], (-4, 12)),
            ["Successfully filled"], kind="placed", plain=False, nothing_left="counting takes the blocks away",
            not_with=dict.fromkeys(("parallel", "regions", "reopen"), COUNTED))

# ---- where the original stops while it starts, and ours goes on
ONE = {"type": L + "add_features", "biomes": "#minecraft:is_overworld", "features": ["minecraft:ore_dirt"], "step": "no_such_step"}
settings["wrong"] = world(own({"data/try/lithostitched/worldgen_modifier/a.json": ONE}),
    'stops_because = { java = "no_such_step", row = "B4", why = "A wrong word in a data file stops Java. Ours leaves only that file out" }')
settings["same"] = world(own({
    "data/try/lithostitched/worldgen_modifier/a.json": {"type": L + "set_biome_timeline", "biomes": "minecraft:savanna", "timeline": "try:a"},
    "data/try/lithostitched/worldgen_modifier/b.json": {"type": L + "set_biome_timeline", "biomes": "minecraft:badlands", "timeline": "try:b"},
    "data/try/timeline/a.json": {"clock": "minecraft:overworld", "period_ticks": 24000, "tracks": {G + "snow_golem_melts": always(False)}},
    "data/try/timeline/b.json": {"clock": "minecraft:overworld", "period_ticks": 24000, "tracks": {G + "monsters_burn": always(False)}}}),
    'stops_because = { java = "Timeline has no track for", row = "B48", why = "Two biomes with other rules in their own time of day stop Java" }')
land = {"type": "minecraft:overworld", "generator": {"type": "minecraft:noise", "settings": "minecraft:overworld",
        "biome_source": {"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}}}
settings["twice"] = world(own({"data/minecraft/dimension/overworld.json": land,
                               "data/try/lithostitched/worldgen_modifier/a.json": ONE | {"biomes": "minecraft:plains", "step": "underground_ores"}}),
    'stops_because = { java = "Feature order cycle found", row = "B46", why = "A feature added to a biome that has it already stops Java as soon as land is made" }')
for kind, name in (("wrong", "a data file with a wrong word"), ("same", "two biomes with other rules by the hour"), ("twice", "a feature that the biome has already")):
    script.case(name, ["setblock ~ ~ ~ minecraft:stone"], [shows(0, 0, 0, "minecraft:stone")], EITHER, kind=kind, plain=False,
                not_with=dict.fromkeys(("parallel", "regions", "reopen"), "Whether a server starts is asked once, and Java takes five minutes to give up"))

script.write("tools/lithostitched/twin.py", '''mod = "lithostitched"
# Its data packs can\'t be read without it
plain = false
''', settings)
