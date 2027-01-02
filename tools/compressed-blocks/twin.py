#!/usr/bin/env python3
"""Writes the twin run's script for AllTheCompressed: twin.py > tools/twin/scripts/allthecompressed/twin.toml

A script and not a hand-written file, because every situation is played with every block.
Compressed obsidian isn't pushed here: Minecraft 26.4.1 itself made obsidian stay put, see PORT.md.
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from twin_cases import digging, placing, turning  # noqa: E402

MOD = Path(__file__).resolve().parents[2] / "mods/allthecompressed"
ID = "allthecompressed"
def listed(what):
    text = re.search(what + r": &\[&str\] = &\[\n(.*?)\];", (MOD / "src/names.rs").read_text(), re.S)[1]
    return re.findall(r'"(\w+)"', text)


NAMES = listed("COMPRESSED")
# The blocks of mods that aren't there. The original makes them all the same.
WAITING = listed("WAITING")
OWN = ["flint_block", "blaze_rod_block", "antimatter_block"]
ONCE = [f"{n}_1x" for n in NAMES] + OWN
EVERY = [f"{n}_{t}x" for n in NAMES for t in range(1, 10)] + OWN
OTHERS = [f"{n}_1x" for n in WAITING]
EVERY_OTHER = [f"{n}_{t}x" for n in WAITING for t in range(1, 10)]
FUELS = [f"{n}_{t}x" for n in ["coal_block", "blaze_rod_block"] for t in range(1, 10)] + ["blaze_rod_block"]
cases = []
WORLDS = {f"flat_{n}": 0 for n in range(1, 7)}


def spots(things, step, low=-20, high=22):
    """A place for each thing, `step` apart, on ground where things move: further out they stand still."""
    row = range(low, high + 1, step)
    places = [(x, z) for z in row for x in row]
    assert len(places) >= len(things), (len(places), len(things))
    return list(zip(things, places))


def at(x, y, z):
    return " ".join("~" + (str(v) if v else "") for v in (x, y, z))


def case(name, do, watch, text, ticks=1, read=None, **more):
    # Each command waits for a tick, so the situations are shared out over servers that run side by side.
    world = more.get("world") or min(WORLDS, key=WORLDS.get)
    WORLDS[world] = WORLDS.get(world, 0) + len(do) + sum(len(s["do"]) for s in more.get("step", [])) + len(watch) * (1 + len(read or range(ticks)))
    lines = ["[[case]]", f'world = "{world}"', f"name = {json.dumps(name)}", f"ticks = {ticks}", "alone = true"]
    if read:
        lines.append(f"read = {read}")
    for key, values in [("do", do), ("watch", watch), ("expect_text", text)]:
        lines += [f"{key} = [", *(f"  {json.dumps(v)}," for v in values), "]"]
    if "not_with" in more:
        lines.append("not_with = { " + ", ".join(f"{how} = {json.dumps(why)}" for how, why in more["not_with"].items()) + " }")
    if more.get("never"):
        lines += ["never = [", *(f"  {{ says = {json.dumps(what)}, why = {json.dumps(why)} }}," for what, why in more["never"].items()), "]"]
    if "before" in more:
        lines.append(f"before = {json.dumps(more['before'])}")
    lines += [f"{key} = {json.dumps(more[key])}" for key in ("players", "mode", "plain", "saves_late") if key in more]
    if "where" in more:
        lines.append("where = { " + ", ".join(f"{who} = {json.dumps(place)}" for who, place in more["where"].items()) + " }")
    for step in more.get("step", []):
        lines += ["[[case.step]]", f"at = {step['at']}", f"do = {json.dumps(step['do'])}"]
    cases.append("\n".join(lines))


def shows(x, y, z, block):
    return f"command execute if block {at(x, y, z)} {block}"


# Every block exists, stays where it is put, and drops itself.
parts = [(f"part {n // 220 + 1}", EVERY[n:n + 220]) for n in range(0, len(EVERY), 220)]
parts += [(f"other mods' part {n // 220 + 1}", EVERY_OTHER[n:n + 220]) for n in range(0, len(EVERY_OTHER), 220)]
for part, blocks in parts:
    things = spots(blocks, 3)
    case(f"every block, {part}",
         [f"setblock {at(x, 5, z)} {ID}:{b}" for b, (x, z) in things],
         [shows(x, 5, z, f"{ID}:{b}") for b, (x, z) in things]
         + [f"command loot replace block {at(0, 0, 0)} container.0 mine {at(x, 5, z)} minecraft:stick" for _, (x, z) in things],
         ["Test passed"], before=["setblock ~ ~ ~ minecraft:barrel"])

# What the game's own tags say about each block, for tags both versions have.
tags = sorted(p.relative_to(MOD / "data/minecraft/tags/block").with_suffix("").as_posix()
              for p in (MOD / "data/minecraft/tags/block").rglob("*.json"))
new = {"blocks_dolphin_jump", "blocks_fluid_flow", "blocks_lava_fire_spread", "blocks_motion",
       "blocks_motion_in_heightmap", "blocks_motion_in_heightmap_no_leaves", "blocks_motion_no_leaves",
       "causes_suffocation", "entities_can_teleport_to", "ice_melts_when_destroyed_above"}
def alone(things, of):
    place = [f"setblock {at(x, 0, z)} {ID}:{b}" for b, (x, z) in things]
    case(f"what each block counts as{of}", place,
         [shows(x, 0, z, f"#minecraft:{t}") for t in tags if t not in new for _, (x, z) in things],
         ["Test passed", "Test failed"],
         never={f"#minecraft:{t}": "none of the other mods' blocks counts as this" for t in ("mineable/hoe", "mineable/shovel", "soul_speed_blocks", "sword_efficient")} if of else {})

    # Redstone goes through a conductor: a torch below, a lamp on top. The torch comes last, because nothing tells a lamp that
    # is put down later to look. "Test passed" can only come from a lamp that is lit, and "Test failed" from one that isn't.
    case(f"redstone goes through{of}", [c for b, (x, z) in things for c in (
             f"setblock {at(x, 1, z)} {ID}:{b}",
             f"setblock {at(x, 2, z)} minecraft:redstone_lamp",
             f"setblock {at(x, 0, z)} minecraft:redstone_torch")],
         [shows(x, 2, z, "minecraft:redstone_lamp[lit=true]") for _, (x, z) in things],
         ["Test passed", "Test failed"] if not of else ["Test passed"], ticks=6, read=[6])

    # A note block's instrument is the block's below it.
    instruments = ["harp", "basedrum", "snare", "hat", "bass", "flute", "bell", "guitar", "chime", "xylophone",
                   "iron_xylophone", "cow_bell", "didgeridoo", "bit", "banjo", "pling"]
    case(f"the note each block plays{of}", place + [f"setblock {at(x, 1, z)} minecraft:note_block" for _, (x, z) in things],
         [shows(x, 1, z, f"minecraft:note_block[instrument={i}]") for i in instruments for _, (x, z) in things],
         ["Test passed", "Test failed"], ticks=2, read=[2],
         never={f"minecraft:note_block[instrument={i}]": f"none of {'the other mods' if of else 'these'} blocks sounds like that" for i in (instruments[1:] if of else ["guitar", "chime"])})

    # Something stuck in a block loses health and dies, except in glass. All that will die is dead long before the end, so a
    # running clock changes nothing.
    case(f"stuck inside{of}", [c for b, (x, z) in things for c in (
             f"setblock {at(x, 0, z)} {ID}:{b}",
             f"summon pig {at(x, 0, z)} {{NoAI:1b,NoGravity:1b,Silent:1b,Tags:[\"p{x + 50}_{z + 50}\"]}}")],
         [w for _, (x, z) in things for w in (f"command execute as @e[tag=p{x + 50}_{z + 50}] run data get entity @s Health",
                                              f"command execute if entity @e[tag=p{x + 50}_{z + 50}]")],
         ["Test failed"] if of else ["entity data: 10.0f", "Test passed", "Test failed"], ticks=140, read=[60, 140])

    # Water on top stays on top, and runs down beside it. At the end it has run everywhere.
    case(f"water runs around{of}", place + [f"setblock {at(x, 1, z)} minecraft:water" for _, (x, z) in things],
         [shows(x + a, y, z, b) for _, (x, z) in things for a, y, b in
          [(0, 1, "minecraft:water[level=0]"), (1, 1, "minecraft:water"), (1, 0, "minecraft:water"), (2, 0, "minecraft:water")]]
         + [shows(x, 0, z, f"{ID}:{b}") for b, (x, z) in things],
         ["Test passed"], ticks=120, read=[10, 20, 40, 120])
    case(f"water does not run in{of}", [c for b, (x, z) in things for c in (
             f"fill {at(x - 1, 0, z - 1)} {at(x + 3, 1, z + 1)} minecraft:barrier",  # closed, so water can't go round it
             f"setblock {at(x + 1, 0, z)} {ID}:{b}", f"setblock {at(x + 2, 0, z)} minecraft:air",
             f"setblock {at(x, 0, z)} minecraft:water")],
         [shows(x + 1, 0, z, f"{ID}:{b}") for b, (x, z) in things] + [shows(x + 2, 0, z, "minecraft:water") for _, (x, z) in things],
         ["Test passed", "Test failed"], ticks=40, read=[40], never={"minecraft:water": "water never gets past a full block"})

    # A piston pushes it, and pulls it back.
    pushed = [t for t in things if t[0] != "obsidian_1x"]
    case(f"pushed by a piston{of}", [c for b, (x, z) in pushed for c in (
             f"setblock {at(x, 0, z)} minecraft:sticky_piston[facing=east]",
             f"setblock {at(x + 1, 0, z)} {ID}:{b}", f"setblock {at(x, 1, z)} minecraft:redstone_block")],
         [shows(x + a, 0, z, f"{ID}:{b}") for b, (x, z) in pushed for a in (1, 2)],
         ["Test passed", "Test failed"], ticks=20, read=[8, 20],
         step=[{"at": 9, "do": [f"setblock {at(x, 1, z)} minecraft:air" for _, (x, z) in pushed]}])


alone(spots(ONCE, 4), "")
alone(spots(OTHERS, 4), ", other mods' blocks")

LATE = "a furnace that cooks is no change for the game, so both forget what it cooked since the land was last saved"
# In a furnace: how long each burns, and that everything else doesn't. A fire is read at another moment in each game when the
# clock runs, so there only what stays is asked: how long it burns, and what it made.
for oven in ["furnace", "blast_furnace", "smoker"]:
    meat = "minecraft:raw_iron" if oven == "blast_furnace" else "minecraft:beef"
    fuel = spots([f for f in ONCE if f not in FUELS] + FUELS + OTHERS[:1] if oven == "furnace" else FUELS, 4)
    case(f"burned in a {oven}", [c for f, (x, z) in fuel for c in (
             f"setblock {at(x, 0, z)} minecraft:{oven}",
             f"item replace block {at(x, 0, z)} container.0 with {meat} 2",
             f"item replace block {at(x, 0, z)} container.1 with {ID}:{f}")],
         [shows(x, 0, z, f"minecraft:{oven}[lit=true]") for _, (x, z) in fuel]
         + [f"command data get block {at(x, 0, z)} {what}" for _, (x, z) in fuel
            for what in ("lit_time_remaining", "lit_total_time", "cooking_time_spent", "Items")],
         ["Test passed", "Test failed"], ticks=215, read=[2, 50, 101, 150, 201, 215],
         not_with={how: "'how long each burns' asks it there: a fire is read at another moment in each game" for how in ("parallel", "regions")}, saves_late=LATE)
    case(f"how long each burns in a {oven.replace('_', ' ')}", [c for f, (x, z) in fuel for c in (
             f"setblock {at(x, 0, z)} minecraft:{oven}", f"item replace block {at(x, 0, z)} container.0 with {meat}",
             f"item replace block {at(x, 0, z)} container.1 with {ID}:{f}")],
         [f"command data get block {at(x, 0, z)} {what}" for _, (x, z) in fuel for what in ("lit_total_time", "Items")],
         ["minecraft:iron_ingot" if oven == "blast_furnace" else "minecraft:cooked_beef"], ticks=230, read=[3, 230], saves_late=LATE)

# Nine become one, and one becomes nine, in a crafter.
for tier in (1, 2, 9):
    def packed(name, t):
        return f"{ID}:{name}_{t}x"
    for way in ("compress", "decompress"):
        crafts = spots(NAMES, 4)
        do = []
        for name, (x, z) in crafts:
            recipe = json.loads((MOD / f"data/{ID}/recipe/{way}/{name}_{tier}x.json").read_text())
            if way == "decompress":
                give, slots = packed(name, tier), 1
            elif tier > 1:
                give, slots = packed(name, tier - 1), 9
            else:
                give, slots = [v for v in recipe["key"].values()][0], 9
            do.append(f"setblock {at(x, 0, z)} minecraft:crafter[orientation=up_north]")
            do.append(f"setblock {at(x, 1, z)} minecraft:barrel")  # catches what is made, which would fly anywhere
            do += [f"item replace block {at(x, 0, z)} container.{i} with {give}" for i in range(slots)]
        case(f"{way} to {tier}" if way == "compress" else f"{way} from {tier}", do,
             [f"block {at(x, 1, z)}" for _, (x, z) in crafts] + [f"block {at(x, 0, z)}" for _, (x, z) in crafts],
             ["minecraft:" if way == "decompress" and tier == 1 else f"{ID}:"], ticks=12, read=[12],
             step=[{"at": 2, "do": [f"setblock {at(x + 1, 0, z)} minecraft:redstone_block" for _, (x, z) in crafts]}])

# Slow and plain ground, by how far a push carries things over it. The game's own blocks are beside them: where the two
# games differ on those too, it isn't the mod. Armour stands are left out for that: Horizon's own soul sand and honey
# don't slow them, and Java's do.
ground = [f"{ID}:{b}" for b in ["soul_sand_1x", "soul_sand_9x", "honey_block_1x", "honey_block_9x", "stone_1x",
                                "magma_block_1x", "glass_1x"]] + ["minecraft:soul_sand", "minecraft:stone"]
slides = [(b, 4 * i - 16) for i, b in enumerate(ground)]
for thing, more in [("pig", 'Silent:1b,attributes:[{id:"minecraft:movement_speed",base:0.0d}],'), ("oak_boat", "")]:
    case(f"{thing.replace('_', ' ')} sliding over it", [c for b, z in slides for c in (
             f"fill {at(-10, 0, z)} {at(10, 0, z)} {b}",
             f"summon {thing} {at(-9, 1, z)} {{{more}Tags:[\"s{z + 50}\"],Motion:[1.5d,0.0d,0.0d]}}")],
         [f"command execute as @e[tag=s{z + 50}] run data get entity @s {what}" for _, z in slides for what in
          ("Pos", *(f"Motion[{way}] 10000" for way in range(3)))],  # Java's boat keeps a speed of 1e-207, which is standing still
         ["entity data"], ticks=30)

def beside(things, of):
    place = [f"setblock {at(x, 0, z)} {ID}:{b}" for b, (x, z) in things]
    # A beacon counts them, fire on them burns blue, and they hang in the air.
    case(f"under a beacon{of}", [c for b, (x, z) in things for c in (
             f"fill {at(x - 1, 0, z - 1)} {at(x + 1, 0, z + 1)} {ID}:{b}", f"setblock {at(x, 1, z)} minecraft:beacon")],
         [f"command data get block {at(x, 1, z)} Levels" for _, (x, z) in things], ["block data: 1", "block data: 0"],
         ticks=100, read=[100])
    case(f"fire on top{of}", place + [f"setblock {at(x, 1, z)} minecraft:soul_fire" for _, (x, z) in things],
         [shows(x, 1, z, "minecraft:soul_fire") for _, (x, z) in things], ["Test passed", "Test failed"], ticks=3, read=[3])
    case(f"hanging in the air{of}", [f"setblock {at(x, 8, z)} {ID}:{b}" for b, (x, z) in things],
         [shows(x, 8, z, f"{ID}:{b}") for b, (x, z) in things], ["Test passed"], ticks=20, read=[20])

    # A dispenser drops it: it charges no respawn anchor, and a hopper finds nothing to compost.
    case(f"out of a dispenser{of}", [c for b, (x, z) in things for c in (
             f"setblock {at(x, 0, z)} minecraft:dispenser[facing=up]", f"setblock {at(x, 1, z)} minecraft:respawn_anchor",
             f"item replace block {at(x, 0, z)} container.0 with {ID}:{b}")],
         [shows(x, 1, z, "minecraft:respawn_anchor[charges=0]") for _, (x, z) in things] + [f"block {at(x, 0, z)}" for _, (x, z) in things],
         ["Test passed"], ticks=12, read=[12],
         step=[{"at": 2, "do": [f"setblock {at(x + 1, 0, z)} minecraft:redstone_block" for _, (x, z) in things]}])
    case(f"into a composter{of}", [c for b, (x, z) in things for c in (
             f"setblock {at(x, 0, z)} minecraft:composter", f"setblock {at(x, 1, z)} minecraft:hopper",
             f"item replace block {at(x, 1, z)} container.0 with {ID}:{b} 8")],
         [shows(x, 0, z, "minecraft:composter[level=0]") for _, (x, z) in things] + [f"block {at(x, 1, z)}" for _, (x, z) in things],
         ["Test passed"], ticks=30, read=[30])


beside(spots(ONCE, 4), "")
beside(spots(OTHERS, 4), ", other mods' blocks")

# In survival, one block after another: how fast it goes, what drops and what it does to the tool.
for how, tool, dug in [
        ("with a wooden pickaxe", "minecraft:wooden_pickaxe", {"cobblestone_1x": 30, "cobblestone_9x": 30, "stone_1x": 23, "netherrack_1x": 6, "oak_log_1x": 60}),
        ("with a wooden axe", "minecraft:wooden_axe", {"oak_log_1x": 30, "cobblestone_1x": 200}),
        ("with an empty hand", "", {"cobblestone_1x": 200, "oak_log_1x": 60, "sand_1x": 15, "soul_sand_1x": 15, "glass_1x": 9, "antimatter_block": 0})]:
    case(f"a player digs {how}", text=["the cracks take about"], **digging(tool, [(f"{ID}:{b}", ticks) for b, ticks in dug.items()]))

# Logs and other blocks that lie on their side: put down by hand, and turned with a structure.
KINDS = MOD / "data/allthecompressed/horizon/block"
LYING = [name for name in ONCE if json.loads((KINDS / f"{name}.json").read_text()).get("template") == "minecraft:basalt"]
assert len(LYING) == 13, LYING
SIDE = {"up": "y", "down": "y", "north": "z", "south": "z", "west": "x", "east": "x"}
for part in range(0, len(LYING), 8):
    case(f"put down by a player on three sides, part {part // 8 + 1}", text=["Test passed"],
         **placing([f"{ID}:{name}" for name in LYING[part:part + 8]], lambda block, side: f"{block}[axis={SIDE[side]}]"))
case("turned and mirrored with a structure", text=["Test passed"],
     **turning(ID, [(f"{ID}:{name}", axis) for name in LYING for axis in "xyz"], lambda block, axis: f"{block}[axis={axis}]"))

# How brightly each shines, in a dark box. No command says it, so command blocks ask a small data pack, over the box.
LEVELS = 0, 2, 13, 14
glowing = spots([f"{n}_{t}x" for n in ("glowstone", "magma_block") for t in range(1, 10)] + ["stone_1x", "glass_1x", "soul_sand_1x", *OWN], 6)
case("how brightly each shines", [c for b, (x, z) in glowing for c in (
         f"fill {at(x - 1, 0, z - 1)} {at(x + 1, 3, z + 1)} minecraft:stone", f"setblock {at(x, 2, z)} minecraft:air", f"setblock {at(x, 1, z)} {ID}:{b}")]
     + [f"setblock {at(x + dx, 5, z)} minecraft:repeating_command_block{{auto:1b,Command:\"execute positioned {at(-dx, -3, 0)} if predicate twin:light_{level}\"}}"
        for _, (x, z) in glowing for dx, level in zip((-1, 0, 1, 2), LEVELS)],
     [f"command data get block {at(x + dx, 5, z)} SuccessCount" for _, (x, z) in glowing for dx in (-1, 0, 1, 2)],
     ['block data: 1"', 'block data: 0"'], ticks=20, read=[20], world="lights")


def asking(game):
    """The data pack's files. Minecraft 26.4 calls the kind of a condition its type."""
    asks = {f"data/twin/predicate/light_{n}.json": json.dumps(
        {"condition" if game == "java" else "type": "minecraft:location_check", "predicate": {"light": {"light": n}}}) for n in LEVELS}
    return {"pack.mcmeta": '{"pack":{"description":"twin","min_format":1,"max_format":9999}}', **asks}


print(f'''# Written by tools/compressed-blocks/twin.py. Don't edit.
mod = "{ID}"
# Without the mod its blocks can't be placed at all.
plain = false
tolerance = 0.00001
''')
print("\n\n".join(f'[[world]]\nname = "{world}"' for world in WORLDS))
for game in ("java", "horizon"):
    print(f"[world.files.{game}]")
    print("\n".join(f"{json.dumps('world/datapacks/asks/' + name)} = {json.dumps(text)}" for name, text in asking(game).items()))
print()
print("\n\n".join(cases))
