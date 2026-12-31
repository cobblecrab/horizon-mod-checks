#!/usr/bin/env python3
"""Writes the twin run's scripts for FramedBlocks: twin.py > twin.toml, which the checks do themselves

    twin.py --clicks   the script of clicks.py: clicks on a chosen spot of a side, and the messages of the original's windows
    twin.py --learn    the same with questions that only the original with our helper mod answers, see learn.py

A program and not a hand-written file, because most situations are played with each of the 253 blocks. What a block looks like
afterwards is asked in one question that names its whole state. Those states are the original's own: learn.py lets it play once and
writes them down in states-java.json. A situation that isn't in there yet can't be written, so nobody can guess one.
"""
import json
import random
import re
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from twin_cases import FACES, SIDES, TURNS, Script, at  # noqa: E402

LEARN, CLICKS = "--learn" in sys.argv, "--clicks" in sys.argv
KNOWN = HERE / "states-java.json"
STATES = {} if LEARN or not KNOWN.exists() else json.loads(KNOWN.read_text())
BLOCKS = json.loads((HERE / "blocks-java.json").read_text())
FB = "framedblocks:"
F = FB + "framed_"
AIR = "minecraft:air"
SPOT = (0, 0, 2)
DOWN, UP, NORTH, SOUTH, WEST, EAST = range(6)
FRAMES = [name for name in BLOCKS if name.startswith("framed_")]
missing = []


class Stays(Script):
    """A situation stays in the world it had in the script as it is now. Else a new one moves half of the others, and a test of only what
    changed plays them all again. So write to another file first, and then put it in its place."""
    def __init__(self, worlds):
        super().__init__(worlds)
        there = HERE.parents[1] / "tools/twin/scripts/framedblocks/twin.toml"
        self.had = {} if CLICKS or not there.is_file() else {case["name"]: case["world"] for case in tomllib.loads(there.read_text()).get("case", [])}

    def case(self, name, *args, kind="flat", **more):
        every, had = self.load[kind], self.had.get(name)
        self.load[kind] = {had: every[had]} if had in every else every
        super().case(name, *args, kind=kind, **more)
        self.load[kind] = every | self.load[kind]


script = Stays({"flat": 6, "few": 1, "changed": 1, "light": 1} if not CLICKS else {"flat": 4})


# -- what is put down

def state(block, **values):
    """A camo's block, written for both games: 26.4 has other names for the same two things."""
    more = "{" + ",".join(f'{key}:"{value}"' for key, value in values.items()) + "}"
    name = f'"minecraft:{block}"'
    return f"{{Name:{name},id:{name}" + (f",Properties:{more},properties:{more}}}" if values else "}")


def camo(block, **values):
    return f'{{type:"framedblocks:block",state:{state(block, **values)}}}'


def fluid(kind, way="up"):
    return f'{{type:"framedblocks:fluid",fluid:"minecraft:{kind}",flow_dir:"{way}"}}'


def frame(name, values="", first=None, second=None, **more):
    """What `setblock` puts down: a framed block with camos, and more data."""
    data = [*([f"camo:{camo(first) if '{' not in first else first}"] if first else []),
            *([f"camo_two:{camo(second) if '{' not in second else second}"] if second else []), *(f"{key}:{value}" for key, value in more.items())]
    return f"{FB}{name}[{values}]" + ("{" + ",".join(data) + "}" if data else "")


def item(name, *camos, **parts):
    parts = {**({"framedblocks:camo_list": "[" + ",".join(camo(one) if "{" not in one else one for one in camos) + "]"} if camos else {}),
             **{key if ":" in key else FB + key: value for key, value in parts.items()}}
    return f"{FB}{name}" + ("[" + ",".join(f"{key}={value}" for key, value in parts.items()) + "]" if parts else "")


def put(place, what):
    return f"setblock {at(*place)} {what}"


def some(dice, name, **fixed):
    """One of a block's states, by chance, but dry."""
    values = {key: dice.choice(all_) for key, all_ in BLOCKS[name]["states"].items()} | {"waterlogged": "false"} | fixed
    # What no block would be by itself: books that aren't there, a rail or target that is hit by nothing, sides that aren't where they are
    values |= {key: "false" for key in values if key.endswith("_occupied") or key == "powered" and "detector" in name}
    # A rail that goes up without anything to lean on falls off at once
    if values.get("shape", "").startswith("ascending") and not name.endswith("rail_slope"):
        values["shape"] = "north_south" if values["shape"].endswith("h") else "east_west"
    values |= {key: value for key, value in (("solid_faces", "63"), ("power", "0")) if key in values and (key != "power" or "target" in name)}
    return ",".join(f"{key}={value}" for key, value in values.items() if key in BLOCKS[name]["states"])


# -- what is asked

# The questions about what lies there with a block in it, whose name each game saves another way: {name: the data, per game}
ASKS = {}


def without(half, name, values):
    """The question whether a block has NOT got that in it, so the answer no is the good one. Each game saves the name another way, and this
    asks for both. With regions on nobody hears what a function answers, and a predicate knows nothing about a block far away."""
    return (f"unless data block ~ ~ ~ {{{half}:{{state:{{Name:'{name}',Properties:{{{values}}}}}}}}} "
            f"unless data block ~ ~ ~ {{{half}:{{state:{{id:'{name}',properties:{{{values}}}}}}}}}")


def drops(name):
    """The question whether something lies there that keeps this block in it."""
    which = "twin:" + re.sub(r"[^a-z0-9]+", "_", f"keeps {name}")
    ASKS[which] = {game: f'{{Item:{{components:{{"framedblocks:camo_list":[{{state:{{{key}:"{name}"}}}}]}}}}}}' for game, key in (("java", "Name"), ("horizon", "id"))}
    return f"command execute if entity @e[type=item,distance=..8,predicate={which}]"


def asks(game):
    """The files with those questions."""
    def said(nbt):
        return {"condition": "minecraft:entity_properties", "type": "minecraft:entity_properties", "entity": "this", "predicate": {"nbt": nbt}}
    return {f"world/datapacks/asks/data/twin/predicate/{which[5:]}.json": json.dumps(said(ways[game])) for which, ways in ASKS.items()}


def looks(case, places, reads, data=()):
    """For each place, its whole state as the original had it at each of the readings, and what the block at a place of `data` keeps."""
    out, asked = [], []
    for place in places:
        if LEARN:
            x, y, z = (f"@@{axis}{number:+}@@" for axis, number in zip("xyz", place))
            out.append(f"command /fbsnap {x} {y} {z} {x} {y} {z}")
            continue
        known = STATES.get(case, {}).get(" ".join(map(str, place)))
        if not known or len(known) != len(reads) + 1:  # it is also read before the first tick
            missing.append(f"{case}: {place}")
            continue
        out += [f"command execute if block {at(*place)} {one}" for one in dict.fromkeys(known)]
    # What a block keeps is compared but for the block in it, whose name is saved another way in each game. So that is a question of its own
    for place in data:
        out.append(f"block {at(*place)}")
        for half, name, values in STATES.get(case, {}).get("camos " + " ".join(map(str, place)), ()):
            asked.append(without(half, name, values))
            out.append(f"command execute positioned {at(*place)} {asked[-1]}")
    # What the question looks like where no frame is: else nobody would know that it can be answered with yes
    return out + [f"command execute positioned ~ ~40 ~ {one}" for one in dict.fromkeys(asked)]


def dropped(what, more=""):
    """Whether that lies on the ground there."""
    return f'command execute if entity @e[type=item,distance=..8,nbt={{Item:{{id:"{what}"{more}}}}}]'


# Where ours differs with the pack owner's yes: {situation: [row of PORT.md, why, [[question, what ours answers], ...],
# [question that the original therefore never answers with yes, ...]]}
WANTED = json.loads((HERE / "wanted-java.json").read_text())


# The mistakes that are made on purpose are looked for in these (breaks.py). They share one small world, so that each mistake only takes that long
FEW = ["two double slabs with camos put down in the same tick", "the tools on every block, part 1", "a tank put down with its fluid", "a tank broken by a command keeps its fluid", "a comparator behind a tank with 15999",
       "an applicator that also gives glowstone", "a paint roller filled in the hand's own menu and used", "the powered saw with a lot to do", "hoppers fill and empty the powered saw", "a blueprint without the things it needs",
       "what presses a obsidian pressure plate", "a flower pot in use", "a chest opened, used and broken", "a slab on another one, top=false", "fire around a cube with white wool and obsidian"]


# What fell out differs on purpose, and would lie around in the next situation. The stone is there so that there is always something to take
CLEAR, LIES = "/kill @e[type=item,distance=..12]", 'summon item ~0.5 ~ ~5.5 {Item:{id:"minecraft:stone"}}'


OPENS = 38


def play(name, acts, do=(), places=(SPOT,), data=None, watch=(), every=True, kind="flat", gap=2, expect=("Test passed",), who=("Anna",), count=True, **more):
    """A situation of one player after another. Each of `acts` gets a tick of its own, `gap` apart, and by default all is read after each:

        hold ITEM, off ITEM      what is in a hand from then on, together with what comes next
        turn YAW PITCH           where the player looks, together with what comes next
        /COMMAND                 together with what comes next
        wait TICKS, read
        use [X Y Z [SIDE [HAND [ACROSS UP ALONG]]]]    a click on a block: the one two in front, on the side to the player
        anything else            what bot players can do: click 3 0 shift

    A word with a capital first, such as `Bert: use`, says that another player does it."""
    # What there is at first comes with the first tick. Before that the clock stands still, and Horizon only tells a mod of a block that
    # was just loaded once it runs
    steps, waiting, tick, reads = [{"at": 1, "do": list(do)}] if do else [], [], 1 if do else 0, []
    opened = False
    for act in acts:
        doer = who[0] if who else None
        if found := re.match(r"([A-Z][a-z]+): (.*)", act):
            doer, act = found.groups()
        word, _, rest = act.partition(" ")
        if word in ("hold", "off"):
            waiting.append(f"item replace entity @@{doer}@@ weapon.{'mainhand' if word == 'hold' else 'offhand'} with {rest}")
            continue
        if word == "turn":
            waiting.append(f"rotate @@{doer}@@ {rest}")
            continue
        if act.startswith("/"):
            waiting.append(act[1:])
            continue
        # A robot player doesn't wait for a window. In the regions game with pauses it opens late, and what is clicked before that is lost
        tick += gap + (OPENS if opened and word in ("button", "click", "close") else 0)
        opened = word == "use"
        if word == "wait":
            if waiting:
                steps.append({"at": tick, "do": waiting})
            tick, waiting = tick + int(rest), []
        elif word != "read":
            if word == "use" and rest not in ("air", "offhand"):
                parts = rest.split()
                x, y, z = parts[:3] or SPOT
                side = parts[3] if len(parts) > 3 else NORTH
                hand = parts[4] if len(parts) > 4 else 0
                act = " ".join(map(str, ("use_on", x, y, z, side, hand, *parts[5:])))
            did = [*waiting, "!" + doer + " " + ("use" if act == "use air" else act)]
            if steps and steps[-1]["at"] == tick:
                steps[-1]["do"] += did
            else:
                steps.append({"at": tick, "do": did})
            waiting = []
        if every or word == "read":
            reads.append(tick + 1)
    if waiting:
        tick += gap
        steps.append({"at": tick, "do": waiting})
    end = tick + 2
    reads = [*(one for one in reads if one < end), end]
    asked = looks(name, places, reads, places if data is None else data)
    plain = {"players": list(who), "mode": "survival"} if who else {}
    seen = [f"{what} {one}" for one in who for what in ("above", "heard")] + (["items all"] if who and count else [])
    more = {**plain, "plain": False, "alone": False, **more}
    if re.search("framed_chest|framed_secret_storage|powered_framing_saw", " ".join([*do, *acts])):
        more["ignore"] = [*more.get("ignore", ()), *({"path": f"block *.{key}*", "why": "NeoForge keeps a list of its own of what is in there, Horizon the game's. What is in it is asked by a menu, by a comparator or by what falls out"} for key in ("inventory", "Items"))]
    if "items all" in seen and "redstone" not in " ".join([name, *do, *acts]):
        more["ignore"] = [*more.get("ignore", ()), {"path": "items all.minecraft:redstone", "why": "Dust that falls off the ground of another situation, which had just ended, goes to the nearest one that asks for items. There is none in this one"}]
    if "menu Anna" in watch and re.search("framed_chest|framed_secret_storage", " ".join([*do, *acts])):
        more["ignore"] = [*more.get("ignore", ()), *({"path": f"menu *.{key}", "why": why} for key, why in (("kind", "the original has a window of its own for its chests, ours the game's own window of the same size. Which places there are, what is in them and what the window says is compared"),
                                                                                                         ("title", "The original's window has words of its own, ours the block's. Both say the same in every language the mod has")))]
    if re.search("powered_framing_saw", " ".join([*do, *acts])):
        more["ignore"] = [*more.get("ignore", ()), {"path": "menu *.title", "why": "Horizon opens the window of a block with places under the block's own name. Both names say the same in every language the mod has, and the window writes its own line"}]
    if name in WANTED and not LEARN:
        more["on_purpose"] = [{"row": row, "why": why, "watch": watch, "port": port} for row, why, answers, _ in (WANTED[name],) for watch, port in answers]
        more["never"] = more.get("never", {}) | {says: f"{WANTED[name][1]}. Only ours does, {WANTED[name][0]} of PORT.md" for says in WANTED[name][3]}
    if name in FEW and not CLICKS:
        kind = "few"
    script.case(name, [], [*asked, *watch, *seen], list(expect), end, reads, kind=kind, step=steps, **more)


def grid(things, size):
    """`things` in groups of `size`, each numbered."""
    return [(n // size + 1, things[n:n + size]) for n in range(0, len(things), size)]


NEAR = [(x, z) for z in (3, 1, -1, -3) for x in (-3, -1, 1, 3)]
STONE = [put((x, 0, 3), "stone") for x in (-2, 0, 2)]
CREATIVE = {"mode": "creative", "not_survival": "Only in creative does the middle mouse button give the block"}
POWER = "setblock ~{} ~{} ~{} minecraft:redstone_block"

# What no `block_entity_data` says the same way in both games, so each has its own function for it. Horizon keeps what is in a block
# with places for items as Minecraft does, NeoForge in a list of its own
PACK = '{"pack":{"description":"twin","min_format":1,"max_format":9999}}'
FUNCTIONS = {
    "java": {"has": '$return run execute if data block ~ ~ ~ {$(half):{state:{Name:"$(name)",Properties:{$(values)}}}}', "items": "$return run data merge block ~ ~ ~ {inventory:{stacks:$(java)}}", "energy": "$return run data merge block ~ ~ ~ {energy:{energy:$(n)}}", "lies": '$return run execute if entity @e[type=item,distance=..8,nbt={Item:{components:{"framedblocks:camo_list":[{state:{Name:"$(name)"}}]}}}]'},
    "horizon": {"has": '$return run execute if data block ~ ~ ~ {$(half):{state:{id:"$(name)",properties:{$(values)}}}}', "items": "$return run data merge block ~ ~ ~ {Items:$(ours)}", "energy": "$return run data merge block ~ ~ ~ {energy:$(n)}", "lies": '$return run execute if entity @e[type=item,distance=..8,nbt={Item:{components:{"framedblocks:camo_list":[{state:{id:"$(name)"}}]}}}]'}}
LIGHTS = {f"world/datapacks/asks/data/twin/predicate/light_{n}.json": json.dumps({"condition": "minecraft:location_check", "type": "minecraft:location_check", "predicate": {"light": {"light": n}}}) for n in range(16)}
CHANGED = """[general]
allowBlockEntities = true
enableIntangibleFeature = true
oneWayWindowOwnable = false
consumeCamoItem = false
glowstoneLightLevel = 7
fireproofBlocks = true

[powered_framing_saw]
energyCapacity = 1200
maxReceive = 40
consumption = 30
craftingDuration = 12
"""


def filled(place, things, slots=27):
    """Items in a chest, a secret storage or the powered saw: {place in it: (item, how many)}."""
    java = "[" + ",".join(f'{{id:"{things[n][0]}",count:{things[n][1]}}}' if n in things else "{}" for n in range(slots)) + "]"
    ours = "[" + ",".join(f'{{Slot:{n}b,id:"{what}",count:{count}}}' for n, (what, count) in things.items()) + "]"
    return f"execute positioned {at(*place)} run function fb:items {{java:'{java}',ours:'{ours}'}}"


def powered(place, n):
    return f"execute positioned {at(*place)} run function fb:energy {{n:{n}}}"


def in_hand(what, hand="mainhand"):
    return f"command execute if items entity @@Anna@@ weapon.{hand} {what}"


def light(place):
    return [f"command execute positioned {at(*place)} if predicate twin:light_{n}" for n in range(16)]


DARK = {"never": {f"twin:light_{n}": "asked to know which of the sixteen it is" for n in range(16)},
        "not_with": {"regions": "with regions on Horizon itself says 15 for every place far from the world's start, also in a box of plain stone without a mod"}}

# ---------------------------------------------------------------- every block

if not CLICKS:
    dice = random.Random(17)

    # Both halves of a double frame are heard. A server plays all sounds of a tick at its end, so two at once may not mix them up
    play("two double slabs with camos put down in the same tick", ["wait 2", f"hold {item('framed_double_slab', 'oak_planks', 'white_wool')}", f"Bert: hold {item('framed_double_slab', 'sand', 'honey_block')}",
         "use 0 -1 2 1", "Bert: use 3 -1 2 1", "wait 4"], [], ((0, 0, 2), (3, 0, 2)), who=("Anna", "Bert"), where={"Bert": ["~3", "~", "~"]}, gap=0, every=False)
    # The same with one of them alone, and with halves that sound the same
    play("a double slab with camos put down", [f"hold {item('framed_double_slab', 'oak_planks', 'white_wool')}", "use 0 -1 2 1", "wait 4"])
    play("a double slab with stone and glass put down", [f"hold {item('framed_double_slab', 'stone', 'glass')}", "use 0 -1 2 1", "wait 4"])

    play("a double slab with sand and honey put down", [f"hold {item('framed_double_slab', 'sand', 'honey_block')}", "use 0 -1 2 1", "wait 4"])
    # Both halves of a door take what is in the other hand, and are as the item says
    for door in ("door", "iron_door"):
        for left in ("oak_log 3", "oak_log", "glowstone_dust 3", FB + "framed_reinforcement 3"):
            play(f"a framed {door.replace('_', ' ')} put down with {left.partition(':')[2] or left} in the other hand", [f"off {left}", f"hold {F}{door} 2", "use 0 -1 2 1", "wait 2"], [], [SPOT, (0, 1, 2)], watch=["player Anna"])
        play(f"a framed {door.replace('_', ' ')} with a camo put down", [f"off stone 3", f"hold {item('framed_' + door, 'oak_planks')}", "use 0 -1 2 1", "wait 2"], [], [SPOT, (0, 1, 2)], watch=["player Anna"])

    # The item of a door keeps the camos of both halves, whichever of them is asked
    TWO = [put(SPOT, frame("framed_door", "facing=south,half=lower", "oak_log")), put((0, 1, 2), frame("framed_door", "facing=south,half=upper", "white_wool"))]
    play("a framed door with two camos put down", [f"hold {item('framed_door', 'oak_planks', 'white_wool')}", "use 0 -1 2 1", "wait 2"], [], [SPOT, (0, 1, 2)], watch=["player Anna"])
    for y, half in ((0, "lower"), (1, "upper")):
        play(f"the {half} half of a door broken by a framed axe", [f"hold {F}axe", f"dig 0 {y} 2 2 25", "wait 4", CLEAR], [*TWO, LIES], [SPOT, (0, 1, 2)], count=False,
             watch=[dropped("minecraft:white_wool"), dropped("minecraft:oak_log"), dropped(F + "door")])
        play(f"the {half} half of a door picked with what is in it", ["hold air", f"pick 0 {y} 2 whole", "wait 2"], TWO, [SPOT, (0, 1, 2)], watch=["player Anna"], **CREATIVE)

    # What the player's statistics count. Only while a scoreboard asks for it does a command tell
    COUNTS = {"fb_chest": "custom:minecraft.open_chest", "fb_hopper": "custom:minecraft.inspect_hopper", "fb_blueprint": "used:framedblocks.framed_blueprint", "fb_dye": "used:minecraft.red_dye", "fb_book": "used:minecraft.book",
              "fb_pot": "custom:minecraft.pot_flower", "fb_cube": "used:framedblocks.framed_cube", "fb_wrench": "used:framedblocks.framed_wrench", "fb_wool": "used:minecraft.white_wool", "fb_dust": "used:minecraft.glowstone_dust"}
    play("what is counted in the statistics", ["hold air", "use", "close", "wait 3", "use", "close", "use 2 0 2", "close", f"hold {F}blueprint", f"/item replace entity @@Anna@@ inventory.5 with {F}cube 2", "sneak on", "use 0 0 -2 3", "sneak off", "wait 2", "sneak on", "use 0 0 -2 3", "sneak off", "use 2 -1 -2 1", f"hold {F}cube 3", "use -2 -1 2 1",
         "hold white_wool 2", "use 0 0 -2 3", "hold glowstone_dust 2", "use 0 0 -2 3", f"hold {F}wrench", "use -3 0 -2 3", "wait 2"],
         [*(f"scoreboard objectives add {name} minecraft.{what}" for name, what in COUNTS.items()), *(f"scoreboard players set @a {name} 0" for name in COUNTS), put(SPOT, F + "chest[facing=north]"), put((2, 0, 2), F + "hopper"), put((0, 0, -2), F + "cube"), put((-3, 0, -2), F + "slope[facing=north]")],
         [(0, 0, -2), (-2, 0, 2), (2, 0, -2)], watch=[f"command scoreboard players get @@Anna@@ {name}" for name in COUNTS], expect=("has 1",),
         not_with=dict.fromkeys(("parallel", "regions"), "Java itself counts a blueprint once and not the next time while the clock runs"))

    # A spectator only sees into what has a menu of its own
    LOOK = ["chest[facing=north]", "secret_storage", "hopper", "powered_framing_saw", "framing_saw", "shelf", "chiseled_bookshelf"]
    play("what opens for a spectator", ["wait 2", *(act for n in range(len(LOOK)) for act in (f"use {n % 4 - 2} 0 {2 if n < 4 else -2} {2 if n < 4 else 3}", "read", "close"))],
         [put((n % 4 - 2, 0, 2 if n < 4 else -2), ("" if name.startswith("powered") or name == "framing_saw" else "") + (FB + name if name.endswith("framing_saw") else F + name)) for n, name in enumerate(LOOK)], [], watch=["menu Anna"], mode="spectator", every=False,
         expect=("framed_hopper",), not_survival="Only a spectator looks into things without touching them", nothing_left="the last thing that is looked at is shut again, and a spectator holds nothing. Each window is read while it is open")

    # B1, B4: every item, put down on a stone and on its sides, looking another way each time
    ITEMS = [name for name in FRAMES if "item" in BLOCKS[name]]
    CORNERS = [(x, z) for x in (-3, 0, 3) for z in (-3, 0, 3) if x or z]
    for part, names in grid(ITEMS, 8):
        acts, there = [], []
        for name, (x, z) in zip(names, CORNERS):
            for side in ("up", "west" if x < 0 else "east", "north" if z < 0 else "south"):
                there.append(tuple(a + b for a, b in zip((x, 0, z), FACES[side])))
                acts += [f"hold {FB}{name} 2", f"turn {dice.randrange(-180, 180)} {dice.randrange(-80, 80)}", f"use {x} 0 {z} {SIDES.index(side)}"]
        play(f"every block put down, part {part}", acts, [put((x, 0, z), "stone") for x, z in CORNERS[:len(names)]], there, every=False)

    # B6, B7, B14, B15: a camo in, another one on the other side, a modifier, and all of it out again
    CAMOS = ["oak_log", "stone", "glass", "blue_wool", "oak_leaves", "diamond_block", "sand", "glowstone", "slime_block", "torch", "chest", "oak_slab"]
    MORE = ["glowstone_dust 2", FB + "framed_reinforcement 2", FB + "glow_paste 2", FB + "phantom_paste 2"]
    AWAY = {"glowstone_dust 2": "brush", FB + "framed_reinforcement 2": "diamond_pickaxe", FB + "glow_paste 2": "wet_sponge", FB + "phantom_paste 2": "brush"}
    for part, names in grid(FRAMES, 16):
        acts, spots = [], [(x, 0, z) for x, z in NEAR[:len(names)]]
        do = [put(place, frame(name, some(dice, name))) for name, place in zip(names, spots)]
        for n, place in enumerate(spots):
            first, second = dice.sample(CAMOS, 2)
            where = "use " + " ".join(map(str, place))
            acts += [f"hold {first} 3", f"{where} 1", f"hold {second} 3", f"{where} {dice.choice([DOWN, NORTH, SOUTH, WEST, EAST])}",
                     f"hold {MORE[(n + part) % 4]}", f"{where} 2"]
        acts.append("read")
        for n, place in enumerate(spots):
            where = "use " + " ".join(map(str, place))
            acts += [f"hold {AWAY[MORE[(n + part) % 4]]}", f"{where} 2", f"hold {F}hammer", f"{where} 1"]
        play(f"a camo in every block and out again, part {part}", acts, do, spots, every=False)

    # B19, B20, B21: the tools that change a block's state, on blocks in states of their own
    TOOLS = [F + "wrench", F + 'wrench[framedblocks:wrench_mode="secondary"]', F + "key", F + "wrench", F + "screwdriver"]
    for part, names in grid(FRAMES, 16):
        acts, spots = [], [(x, 0, z) for x, z in NEAR[:len(names)]]
        do = [put(place, frame(name, some(dice, name), camo("oak_log", axis="x"), camo("oak_stairs") if "two" in BLOCKS[name] else None)) for name, place in zip(names, spots)]
        for tool in dice.sample(TOOLS, 2) + [F + "wrench"]:
            acts.append("hold " + tool)
            for place in spots:
                acts.append("use " + " ".join(map(str, place)) + f" {dice.randrange(6)}")
            acts.append("read")
        play(f"the tools on every block, part {part}", acts, do, spots, every=False)

    # B38, B39: what each block leaves behind when a command breaks it
    for part, names in grid(FRAMES, 25):
        do = []
        for name, (x, z) in zip(names, [(x, z) for x in range(-8, 9, 4) for z in range(-8, 9, 4)]):
            more = {key: "1b" for key in ("glowing", "reinforced", "emissive") if dice.random() < .3}
            if dice.random() < .3:
                more["overlay"] = '"framedblocks:moss"'
            do.append(put((x, 0, z), frame(name, some(dice, name), "oak_log", "stone" if "two" in BLOCKS[name] else None, **more)))
        do += [command.split(" framedblocks:")[0] + " air destroy" for command in do]
        play(f"every block broken by a command, part {part}", ["wait 3"], do, (), who=(), expect=("oak_log",), watch=["items all"], every=False)

    # B2: how high somebody stands on each block, and how far a thing falls through it
    for part, names in grid(FRAMES, 36):
        spots = [(x, 0, z) for x in range(-10, 11, 4) for z in range(-10, 11, 4)]
        do = [put(place, frame(name, some(dice, name), "stone")) for name, place in zip(names, spots)]
        do += [f"summon armor_stand {at(x, 2, z)} {{UUID:@@{name[7:].replace('_', ' ')}@@,Small:1b,Silent:1b}}" for name, (x, _, z) in zip(names, spots) if name != "framed_bouncy_cube"]  # that one is tried by itself
        play(f"standing on every block, part {part}", ["wait 40"], do, (), who=(), expect=("armor_stand",), watch=["entities armor_stand"], every=False)

    # B5: every block notices what is put beside it
    BESIDE = ["stone", "glass_pane", "oak_fence", "cobblestone_wall", "redstone_wire", "oak_stairs[facing=east]", "redstone_block", "oak_fence_gate", "iron_bars",
              "framedblocks:framed_fence", "framedblocks:framed_wall", "framedblocks:framed_pane", "framedblocks:framed_stairs[facing=south]", "framedblocks:framed_slope[facing=west]",
              "framedblocks:framed_cube", "framedblocks:framed_slab", "water", "torch"]
    FLOWS = dict.fromkeys(("parallel", "regions"), "water flows on while the clock runs, and washes away what the next command puts down")
    for part, names in grid(FRAMES, 16):
        spots = [(x, 0, z) for x in range(-6, 7, 4) for z in range(-6, 7, 4)][:len(names)]
        acts, there, last, flows = [], [], {}, False
        do = [put(place, frame(name, some(dice, name), dice.choice(["stone", "glass", None]))) for name, place in zip(names, spots)]
        for turn in range(3):
            for x, y, z in spots:
                side = dice.choice([(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)])
                place = (x + side[0], y + side[1], z + side[2])
                there.append(place)
                what = dice.choice(BESIDE)
                if last.get(place) == what:  # the same once more would do nothing
                    what = BESIDE[(BESIDE.index(what) + 1) % len(BESIDE)]
                last[place] = what
                flows |= what == "water" and turn < 2
                acts.append("/" + put(place, what))
            acts.append("read" if turn == 1 else "wait 2")
        # Water flows for 40 ticks, and much slower in the regions game with pauses. What it washes away would else turn up in another situation
        acts += ["read", *(["wait 400", "read"] if any("water" in act for act in acts) else []), "/" + LIES, CLEAR.replace("12", "40"), "wait 1"]
        play(f"every block with something beside it, part {part}", acts, do, [*spots, *dict.fromkeys(there)], who=(), every=False, data=(), watch=["items all"], **({"not_with": FLOWS} if flows else {}))

    # B51: what burns in a furnace
    for part, names in grid(ITEMS, 60):
        spots = [(x, 0, z) for x in range(-8, 8, 2) for z in range(-8, 8, 2)][:len(names)]
        play(f"framed items as fuel, part {part}", ["wait 3"], [put(place, f'furnace{{Items:[{{Slot:0b,id:"minecraft:sand",count:64}},{{Slot:1b,id:"{FB}{name}",count:16}}]}}')
             for name, place in zip(names, spots)], spots, who=(), every=False, data=(), saves_late="a furnace that burns doesn't count as a change for either game, so both forget by chance how far it was when the world was closed")

    # B53, B88: a structure of frames, put down in every turn and mirror
    LIKE = [("oak_log", {"axis": "xyz"}), ("loom", {"facing": ["north", "east", "south", "west"]}), ("observer", {"facing": [*FACES]})]
    TURNED = [name for name in FRAMES if not re.search("door|gate|sign|banner|frame$|torch|lever|button|rail|ladder|plate|lantern|chest", name[7:])]
    for part, names in grid(TURNED, 20):
        spots = [(x, 0, z) for x in range(1, 11, 2) for z in range(1, 9, 2)][:len(names)]
        do = []
        for name, place in zip(names, spots):
            def one():
                kind, values = dice.choice(LIKE)
                return fluid(dice.choice(["water", "lava"]), dice.choice([*FACES][1:])) if dice.random() < .25 else camo(kind, **{key: dice.choice(all_) for key, all_ in values.items()})
            more = {}
            if "collapsible" in name:
                more["offsets"] = sum(dice.randint(0, 7) << 4 * i for i in range(6)) if "copycat" in name else sum(dice.randint(0, 15) << 5 * i for i in range(4))
            do.append(put(place, frame(name, some(dice, name), one(), one() if "two" in BLOCKS[name] else None, **more)))
        do += [f'setblock ~-1 ~3 ~-1 structure_block[mode=save]{{mode:"SAVE",name:"twin:frames_{part}",posX:1,posY:-3,posZ:1,sizeX:12,sizeY:1,sizeZ:10}}', "setblock ~-1 ~4 ~-1 redstone_block"]
        acts, there = ["wait 1"], []
        for n, (turn, moved) in enumerate(TURNS.items(), 1):
            acts += [f"/place template twin:frames_{part} ~ ~{4 * n} ~ {turn}", "wait 1"]
            there += [(moved(x, z)[0], 4 * n, moved(x, z)[1]) for x, _, z in spots]
        play(f"frames in a structure, part {part}", acts, do, there, who=(), every=False,
             not_with={"regions": "with regions on Horizon itself puts no structure down far from the world's start, also without a mod"})

# ---------------------------------------------------------------- one thing at a time

C = "camo_applicator"
CHEST, STORE = F + "chest", F + "secret_storage"


def signal(place):
    """What the comparator there gives, by the wire behind it."""
    return f"command data get block {at(*place)} OutputSignal"


def beside(place=SPOT):
    """A comparator behind a block."""
    x, y, z = place
    return [put((x, y, z + 1), "comparator[facing=north]"), put((x - 1, y, z + 1), "stone")]  # it only looks when something beside it changes


if not CLICKS:
    # B30: chests and secret storages
    SOME = {0: ("minecraft:stick", 3), 5: ("minecraft:dirt", 2), 26: ("minecraft:diamond", 4)}
    for what, block in (("chest", CHEST + "[facing=north]"), ("secret storage", STORE)):
        play(f"a {what} opened, used and broken", ["hold air", "use", "click 0 0 shift", "click 5 0 click", "click 30 0 click", "close", "wait 12", "use", "close",
             "/" + put(SPOT, "air destroy"), "wait 3"], [put(SPOT, block), filled(SPOT, SOME)], data=(), watch=["menu Anna"])
        play(f"a {what} with a stone above it", ["hold air", "use", "close", "wait 12"], [put(SPOT, block), put((0, 1, 2), "stone"), filled(SPOT, SOME)], data=(), watch=["menu Anna"])
        play(f"a {what} between hoppers, with a comparator", ["wait 1", "wait 7", "wait 8", "wait 40", "wait 90", "wait 150"],
             [put(SPOT, block), *beside(), filled(SPOT, SOME), put((0, 1, 2), 'hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:iron_ingot",count:20}]}'), put((0, -1, 2), "hopper[facing=west]")],
             data=[(0, 1, 2), (0, -1, 2)], watch=[signal((0, 0, 3))], who=(), expect=("iron_ingot",))
    DOUBLE = [put((0, 0, 2), CHEST + "[facing=north,type=left]"), put((1, 0, 2), CHEST + "[facing=north,type=right]")]
    BOTH = [(0, 0, 2), (1, 0, 2)]
    # By chance what falls out flies to her, in both games
    play("two chests are one", ["hold air", "use", "close", "wait 12", "use 1 0 2", "click 0 0 shift", "click 53 0 shift", "close", "wait 12", "/" + put((1, 0, 2), "air destroy"), CLEAR, "wait 3", "use", "close", "wait 12"],
         [*DOUBLE, filled((0, 0, 2), SOME), filled((1, 0, 2), {3: ("minecraft:gold_ingot", 9)})], BOTH, data=(), watch=["menu Anna"])
    play("one of two chests breaks while it is open", ["hold air", "use", "/" + put((0, 0, 2), "air destroy"), "wait 4"], [*DOUBLE, filled((0, 0, 2), SOME)], BOTH, data=(), watch=["menu Anna"])
    # Horizon keeps no list of places for a half that nothing was put in yet
    play("two chests that nothing was ever in", ["hold dirt 5", "use", "click 40 0 click", "click 0 0 click", "close", "wait 12", "use 1 0 2", "click 81 0 shift", "close"], DOUBLE, BOTH, data=(), watch=["menu Anna", "player Anna"])
    play("chests put down beside each other", [f"hold {CHEST} 8", "use 0 -1 2 1", "use 1 -1 2 1", "sneak on", "use 3 -1 2 1", "sneak off", "use 2 0 2 4", "turn 90 0", "use -2 -1 2 1", "use -2 -1 3 1", f"hold {F}wrench", "use 0 0 2", "use -2 0 2 5"],
         [], [(0, 0, 2), (1, 0, 2), (3, 0, 2), (2, 0, 2), (-2, 0, 2), (-2, 0, 3)], data=())
    play("two chests with a comparator behind one half", ["wait 4", "/" + filled((1, 0, 2), {n: ("minecraft:dirt", 64) for n in range(11)}), "wait 4", "/" + put((1, 1, 2), 'hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:dirt",count:64}]}'), "wait 600",
         "/" + put((1, 1, 2), "stone"), "wait 4"], [*DOUBLE, *beside()], BOTH, data=(), watch=[f"command execute if data block {at(0, 0, 3)} {{OutputSignal:{n}}}" for n in (0, 6, 14)], who=())
    play("a chest's lock is a hammer", [f"hold {F}hammer", "dig 0 0 2 2 0", "dig 0 0 2 2 0", "dig 0 0 2 2 0"], [put(SPOT, CHEST + "[facing=north]")], data=())

    # B31, B86: the tank and buckets
    TANK = F + "tank"
    CAMOED = f'{TANK}{{camo:{camo("stone")}}}'

    def tank(kind, amount):
        return f'data merge block {at(*SPOT)} {{fluid:{{id:"minecraft:{kind}",amount:{amount}}}}}'
    play("a tank filled and emptied", ["hold water_bucket", "use", "use", "hold lava_bucket", "use", "hold bucket 3", "use", "use", "use", "/" + tank("water", 15500), "hold water_bucket", "use", "/" + tank("water", 15000), "use", "use", "read"], [put(SPOT, CAMOED)])
    play("a tank and what is no bucket of water", ["hold milk_bucket", "use", "hold powder_snow_bucket", "use", 'hold potion[potion_contents={potion:"minecraft:water"}]', "use", "hold glass_bottle", "use", "/" + tank("lava", 999), "hold bucket", "use",
         "/" + tank("lava", 1000), "use", "hold cod_bucket", "use"], [put(SPOT, CAMOED)], ignore=[{"path": "items all.minecraft:cod*", "why": "whether the fish is dead yet is chance"}])
    play("a tank without a camo", ["hold water_bucket", "use", "hold glass", "use", "hold bucket", "use", f"hold {F}hammer", "use"], [put(SPOT, TANK)])
    for n in (1, 999, 1143, 8000, 15999, 16000):
        play(f"a comparator behind a tank with {n}", ["wait 3"], [put(SPOT, TANK), tank("water", n), *beside()], watch=[signal((0, 0, 3))], who=())
    play("a tank broken by a command keeps its fluid", ["/" + put(SPOT, "air destroy"), "wait 2", CLEAR, "/" + put(SPOT, TANK), "/" + tank("lava", 16000), "/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, TANK), tank("water", 3000)], who=(), watch=["entities item"], expect=("tank_contents",),
         ignore=[{"path": f"item.*.{what}*", "why": "a dropped item flies off by chance, in Java too"} for what in ("Pos", "Motion", "OnGround", "fall_distance", "FallDistance", "Rotation")]
         + [{"path": f"item.*.{what}*", "why": "how long it lies there, and nothing of this mod changes that"} for what in ("Age", "Lifespan")])
    # What other mods' machines see and do from each side: those of tools/test-machines
    EVERY_TICK = dict.fromkeys(("parallel", "regions"), "it moves something every tick, and the clock runs there. The same until the end is a situation of its own")
    EACH = {"on it": (0, 1, 2), "beneath": (0, -1, 2), "beside": (1, 0, 2)}
    for what, block, inside, tester in (("a tank with water", TANK, tank("water", 3000), "liquid"), ("a tank with lava", TANK, tank("lava", 15900), "liquid"), ("an empty tank", TANK, None, "liquid"),
                                        ("the powered saw", FB + "powered_framing_saw[facing=north]", powered(SPOT, 3000), "power")):
        for where, place in EACH.items():
            play(f"another mod's {tester} {where}: {what}", [f"/data merge block {at(*place)} {{push:700}}", "wait 1", "wait 8", f"/data merge block {at(*place)} {{push:0,pull:300}}", "wait 1", "wait 8", f"/data merge block {at(*place)} {{pull:0}}", "wait 2"],
                 [put(SPOT, block), *([inside] if inside else []), put(place, f"testmachines:{tester}_tester")], who=(), data=[place], expect=("pushed",), not_with=EVERY_TICK)
            # The same until there is no room or nothing left: one thing each, as a slow computer gives two commands right after each other
            for way, does in (("in", "push:700"), ("out", "pull:700")) if tester == "liquid" else (("in and out", "push:700,pull:300"),):
                play(f"another mod's {tester} {where}, {way} until the end: {what}", [f"/data merge block {at(*place)} {{{does}}}", "wait 60"],
                     [put(SPOT, block), *([inside] if inside else []), put(place, f"testmachines:{tester}_tester")], who=(), data=(), watch=[f"block {at(*(SPOT if tester == 'liquid' else place))}"], count=False)
    play("a second camo that a command gives a block with one half", ["wait 3"], [put(SPOT, F + 'slope{camo_two:{type:"framedblocks:block",state:{id:"minecraft:glowstone",Name:"minecraft:glowstone"}}}')], who=(), expect=("camo",))
    play("a tank put down with its fluid", [f'hold {item("framed_tank", tank_contents='{id:"minecraft:water",amount:2500}')}', "use 0 -1 2 1"], [])

    # B40, B86: a fluid as a camo
    NOBODY = "with regions on Horizon itself finds no player far from the world's start when a command asks what somebody has, also without a mod"
    play("a fluid as a camo, in and out by bucket", ["hold water_bucket", "use", "hold bucket 3", "use", "use", "hold lava_bucket", "use", f"hold {F}hammer", "use", "hold bucket", "use"], [put(SPOT, F + "slope[facing=north]")], data=(), count=False, not_with={"regions": NOBODY},
         watch=[f"command execute if items entity @@Anna@@ container.* {what}bucket" for what in ("", "water_", "lava_")])
    for name in ("cube", "slab", "double_slope", "stairs", "pane"):
        play(f"water and lava on every side of a {name.replace('_', ' ')}", [part for side in range(6) for part in ("hold water_bucket", f"use 0 0 2 {side}", "hold bucket", f"use 0 0 2 {side}", "hold lava_bucket", f"use 0 0 2 {side}", "hold bucket", f"use 0 0 2 {side}")], [put(SPOT, F + name)])

    # B32: what keeps things
    SHELF, BOOKS, HOPPER = F + "shelf[facing=north]", F + "chiseled_bookshelf[facing=north]", F + "hopper"
    play("a bookshelf between hoppers, with a comparator", ["wait 9", "wait 9", "wait 9", "wait 30", "/" + put((0, 1, 2), "air"), "/" + put((0, -1, 2), "hopper[facing=west]"), "wait 20", "wait 30", "wait 400"],
         [put(SPOT, BOOKS), put((0, 1, 2), 'hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:book",count:3},{Slot:1b,id:"minecraft:stick",count:1}]}'), *beside()], data=[(0, 1, 2), SPOT], watch=[signal((0, 0, 3))], who=())
    play("a bookshelf by hand", ["hold book 5", "use", "use", "hold enchanted_book", "use", "hold air", "use", "hold stick", "use", "hold stone 2", "use", "/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, BOOKS)])
    play("a shelf between hoppers, with a comparator", ["wait 9", "wait 9", "wait 20", "/" + put((0, 1, 2), "air"), "/" + put((0, -1, 2), "hopper[facing=west]"), "wait 20", "wait 30", "wait 400"],
         [put(SPOT, SHELF), put((0, 1, 2), 'hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:diamond",count:5}]}'), *beside()], data=[(0, 1, 2), SPOT], watch=[signal((0, 0, 3))], who=())
    play("a shelf by hand", ["hold diamond 5", "use", "hold stick 3", "use", "hold air", "use", "hold stone 2", "use", f"hold {F}hammer", "use", "/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, SHELF)])
    ROW = [(-1, 0, 2), (0, 0, 2), (1, 0, 2)]
    play("shelves in a row with power take a whole hotbar", [*(f"/item replace entity @@Anna@@ hotbar.{n} with {what}" for n, what in enumerate(["stone 3", "dirt 4", "torch 5", "stick 6", "book 7"])), "use", "use", "use -1 0 2",
         "/" + put((1, 0, 3), "air"), "use"], [put((-1, 0, 2), "oak_shelf[facing=north]"), put((0, 0, 2), SHELF), put((1, 0, 2), SHELF), *(put((x, 0, 3), "redstone_block") for x in (-1, 0, 1))], ROW)
    FULL = '{Items:[{Slot:0b,id:"minecraft:diamond",count:20},{Slot:3b,id:"minecraft:stick",count:2}]}'
    HOPS = {"into a chest": [put(SPOT, HOPPER + "[facing=down]" + FULL), put((0, -1, 2), "chest")], "from the game's own": [put(SPOT, HOPPER + "[facing=down]"), put((0, 1, 2), "hopper[facing=down]" + FULL), put((0, -1, 2), "chest")],
            "into the game's own": [put(SPOT, "hopper[facing=down]"), put((0, 1, 2), HOPPER + "[facing=down]" + FULL), put((0, -1, 2), "chest")], "from each other": [put(SPOT, HOPPER + "[facing=down]"), put((0, 1, 2), HOPPER + "[facing=down]" + FULL), put((0, -1, 2), "chest")],
            "stopped by power": [put(SPOT, HOPPER + "[facing=down]" + FULL), put((0, -1, 2), "chest"), put((1, 0, 2), "redstone_block")], "into a furnace": [put(SPOT, HOPPER + "[facing=south]" + FULL), put((0, 0, 3), "furnace")]}
    for how, do in HOPS.items():
        play(f"framed hoppers, {how}", [*(["wait 0"] * 6), "wait 6", "wait 15", "wait 40", "wait 100", "wait 400"], do, data=[(0, 1, 2), SPOT, (0, -1, 2), (0, 0, 3)], who=(), gap=1, expect=("diamond",))
    play("a framed hopper picks up what falls in", ["wait 2", "wait 8", "wait 8", "wait 20"], [put(SPOT, HOPPER + "[facing=down]"), 'summon item ~0.5 ~1.6 ~2.5 {Item:{id:"minecraft:diamond",count:3}}'], who=())
    play("a framed hopper's window", ["hold air", "use", "click 0 0 shift", "click 5 0 click", "click 1 0 click", "close", "hold stone 2", "use", "/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, HOPPER + '[facing=down]{Items:[{Slot:0b,id:"minecraft:diamond",count:9}],CustomName:"Bob"}')], watch=["menu Anna"])

    # B33: item frames
    for name in ("item_frame", "glowing_item_frame"):
        WALL = [put((0, 0, 3), "stone"), put(SPOT, F + name + "[facing=north]"), *beside((0, 0, 3))]
        play(f"a {name.replace('_', ' ')} in use", ["hold diamond_sword 1", "use", "use", "use", "hold air", "use", "wait 2", "hold oak_log 2", "use", f"hold {F}hammer", "dig 0 0 2 2 0", "use", "hold air", "dig 0 0 2 2 0", "hold clock", "use",
             "/" + put((0, 0, 3), "air"), "wait 3"], WALL, watch=[signal((0, 0, 4))], every=True)

    # B34: signs
    TEXT = 'front_text:{messages:["Hello",{text:"click",click_event:{action:"run_command",command:"say hi"}},"",""],color:"black",has_glowing_text:0b},is_waxed:0b,allow_op_features:1b'
    for name, more in (("sign", "rotation=8"), ("wall_sign", "facing=north"), ("hanging_sign", "rotation=8"), ("wall_hanging_sign", "facing=north")):
        play(f"a {name.replace('_', ' ')} dyed, waxed and clicked", ["hold red_dye 2", "use", "use", "hold glow_ink_sac 2", "use", "use", "hold ink_sac 2", "use", "use 0 0 2 3", "hold oak_planks 2", "use", "hold air", "use", "hold honeycomb 2", "use", "use", "hold blue_dye", "use", "hold air", "use",
             f"hold {F}hammer", "use"], [put((0, 0, 3), "stone"), put((0, 1, 2), "stone"), put(SPOT, F + f"{name}[{more}]{{{TEXT}}}")])

    # B35: flower pot, target
    play("a flower pot in use", ["hold poppy 3", "use", "use", "hold stone 2", "use", "hold air", "use", "use", "hold cactus", "use", "hold stick", "use", "hold bamboo", "use", f"hold {F}hammer", "use", "/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, F + "flower_pot")])
    play("a flower pot broken with a plant and a camo", ["/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, frame("framed_flower_pot", "", "stone", flower='"minecraft:azalea"'))])
    play("a target dyed", ["hold blue_dye 2", "use", "use", "hold stone 2", "use", "hold red_dye 2", "use", "hold bone_meal", "use", "hold ink_sac", "use", f"hold {F}hammer", "use"], [put(SPOT, F + "target")])
    play("a target shot at", ["wait 2", "wait 4", "wait 10", "wait 20"], [put(SPOT, F + "target"), *beside(), put((1, 0, 2), "redstone_wire"), "summon arrow ~0.5 ~0.5 ~1.2 {Motion:[0.0,0.0,1.0]}"], [SPOT, (1, 0, 2)], who=())

    # B28: doors and what redstone does, by hand, by power and by what stands on them
    HAND = ["door[facing=south,half=lower]", "iron_door[facing=south,half=lower]", "trapdoor[facing=south]", "iron_trapdoor[facing=south]", "fence_gate[facing=south]", "gate[facing=south]", "iron_gate[facing=south]", "lever[face=floor]",
            "button[face=floor]", "stone_button[face=floor]", "large_button[face=floor]", "large_stone_button[face=floor]"]
    for block in HAND:
        name = block.partition("[")[0]
        tall = [put((0, 1, 2), F + block.replace("lower", "upper"))] if "lower" in block else []
        play(f"a {name.replace('_', ' ')} by hand and by power", ["hold air", "use", "read", "wait 1", "wait 18", "wait 12", "use", "/" + put((1, 0, 2), "redstone_block"), "wait 2", "/" + put((1, 0, 2), "redstone_lamp"), "wait 6", "hold oak_log 2", "use", "use", *(["wait 800"] if "button" in name else [])],
             [put(SPOT, F + block), *tall], [SPOT, (0, 1, 2), (1, 0, 2)], [SPOT], expect=("Test passed",))
    for name in ("pressure_plate", "stone_pressure_plate", "obsidian_pressure_plate", "gold_pressure_plate", "iron_pressure_plate"):
        play(f"what presses a {name.replace('_', ' ')}", ["wait 2", "/summon item ~0.5 ~0.2 ~2.5 {Item:{id:\"minecraft:stone\",count:20}}", "wait 5", "/kill @e[type=item,distance=..6]", "wait 25", "/summon armor_stand ~0.5 ~0.2 ~2.5", "wait 5",
             "/kill @e[type=armor_stand,distance=..6]", "wait 25", "/summon pig ~0.5 ~0.2 ~2.5 {NoAI:1b,Silent:1b}", "wait 5"], [put(SPOT, F + name), put((1, 0, 2), "redstone_wire")], [SPOT, (1, 0, 2)], who=())
        play(f"a {name.replace('_', ' ')} turned by the hammer", [f"hold {F}hammer", "use", "dig 0 0 2 1 0", "use", "dig 0 0 2 1 0"], [put(SPOT, F + name)])

    # B29, B84: rails and carts
    def track(kind, on):
        slope = F + (kind if kind.startswith("fancy") else kind) + "_slope"
        middle = F + kind if kind.startswith("fancy") else "minecraft:" + kind
        do = [f"fill {at(-6, -1, 2)} {at(9, -1, 2)} stone", f"fill {at(-2, 0, 2)} {at(1, 0, 2)} stone"]
        do += [put((x, 0, 2), "rail[shape=east_west]") for x in (-6, -5, -4, 3, 4, 5, 6, 7, 8)] + [put((x, 1, 2), middle + "[shape=east_west]") for x in (-2, -1, 0, 1)]
        do += [put((-3, 0, 2), slope + "[shape=ascending_east]"), put((2, 0, 2), slope + "[shape=ascending_west]"), put((9, 0, 2), "stone")]
        if on:
            do += [put((-3, -1, 2), "redstone_block"), put((-1, 0, 2), "redstone_block"), put((2, -1, 2), "redstone_block")]
        return do + ["summon minecart ~-5.5 ~0.1 ~2.5 {UUID:@@cart@@,Motion:[0.4d,0.0d,0.0d]}"], [(-3, 0, 2), *((x, 1, 2) for x in (-2, -1, 0, 1)), (2, 0, 2)]
    for kind in ("rail", "powered_rail", "detector_rail", "activator_rail", "fancy_rail", "fancy_powered_rail", "fancy_detector_rail", "fancy_activator_rail"):
        for on in ((False, True) if "powered" in kind or "activator" in kind else (False,)):
            do, there = track(kind, on)
            play(f"a cart over {kind.replace('_', ' ')}s{' with power' if on else ''}", ["wait 4"] * 14, do, there, data=(), gap=1, who=(), watch=["entities minecart"])
    for name in ("fancy_activator_rail[shape=north_south]", "activator_rail_slope[shape=ascending_east]", "fancy_activator_rail_slope[shape=ascending_east]"):
        for on in (False, True):
            play(f"what a {name.partition('[')[0].replace('_', ' ')} {'with' if on else 'without'} power does to carts", ["wait 8"],
                 [put((1, 0, 2), "stone"), *([put((0, -1, 2), "redstone_block")] if on else []), put(SPOT, F + name), "summon tnt_minecart ~0.5 ~0.6 ~2.5 {UUID:@@tnt@@}", "summon hopper_minecart ~0.5 ~0.6 ~2.5 {UUID:@@hopper@@}"], data=(), who=(),
                 watch=["command data get entity @e[type=tnt_minecart,distance=..8,limit=1] fuse", "command data get entity @e[type=hopper_minecart,distance=..8,limit=1] Enabled"])
    for name in ("rail", "powered_rail", "detector_rail", "activator_rail"):
        for slope in ("facing=south,type=bottom", "facing=west,type=bottom", "facing=south,type=top", "facing=south,type=bottom,waterlogged=true"):
            play(f"a {name.replace('_', ' ')} laid on a slope that is {slope.replace('=', ' ').replace(',', ', ')}", [f"hold {name} 3", "use", f"hold {F}fancy_{name} 3", "use 2 0 2 1", "use"],
                 [put(SPOT, frame("framed_slope", slope, "oak_log", glowing="1b")), put((2, 0, 2), frame("framed_slope", slope, "oak_log"))], [SPOT, (2, 0, 2)])
    play("a fancy rail that loses its ground", ["/" + put((0, -1, 2), "air"), "wait 3", CLEAR], [put(SPOT, frame("framed_fancy_rail", "", "oak_log")), LIES], count=False, watch=[dropped("minecraft:oak_log"), dropped(F + "fancy_rail")])

    MOVES = dict.fromkeys(("parallel", "regions"), "something moves in it, and while the clock runs nobody can ask both games at the same tick")
    # B36: lightning, climbing, a dragon
    play("lightning on a framed rod", ["wait 1", "wait 3", "wait 12"], [put(SPOT, frame("framed_lightning_rod", "facing=up", "stone")), put((1, 0, 2), "redstone_lamp"), "summon lightning_bolt ~0.5 ~1 ~2.5"], [SPOT, (1, 0, 2)], who=())
    CLIMB = {"nothing": AIR, "a framed ladder": F + "ladder[facing=south]", "a standing tube": F + "tube[axis=y]", "a lying tube": F + "tube[axis=x]", "a lattice": F + "lattice_block", "a corner tube": F + "corner_tube[orientation=up_north]"}
    do, watch = [], []
    for n, (what, block) in enumerate(CLIMB.items()):
        do += [*([f"fill {at(3 * n - 9, 0, 0)} {at(3 * n - 9, 9, 0)} {block}"] if block != "minecraft:air" else []),
               f'summon husk {at(3 * n - 9 + .5, 8, .5)} {{UUID:@@{what}@@,Silent:1b,PersistenceRequired:1b,attributes:[{{id:"minecraft:scale",base:0.2}},{{id:"minecraft:movement_speed",base:0}}]}}']
    play("sliding down framed ladders and tubes", ["wait 8", "wait 8", "wait 8"], do, (), who=(), not_with=MOVES, expect=("Pos",), watch=["entities husk"],
         ignore=[{"path": "husk.*.fall_distance", "why": "the husk that falls past nothing at all has it too: Horizon rounds the eighth digit in its own way. Where they are is still compared"}, *({"path": f"husk.*.{what}*", "why": "only how high it is counts here"} for what in ("FreezingTime", "FrostbiteConversionTime", "HurtByTimestamp", "attributes", "equipment", "HandItems", "ArmorItems", "CanPickUpLoot", "LeftHanded", "Brain", "Rotation", "Health", "drop_chances", "CanBreakDoors", "IsBaby", "Attributes", "InWaterTime", "Air", "Motion"))])
    HARD = [None, "stone", "obsidian", "end_stone", "iron_bars", "bedrock"]
    spots = [(x, 3, z) for z in (0, 2) for x in range(-5, 7, 2)]
    play("what a dragon leaves of frames", ["wait 20"], ["gamerule mob_griefing true", *(put(place, frame("framed_cube", "", HARD[n % 6], **({"reinforced": "1b"} if n > 5 else {}))) for n, place in enumerate(spots)),
         "summon ender_dragon ~0.5 ~2 ~1 {DragonPhase:10,Silent:1b}"], spots, who=(), alone=True, data=(), not_with={"parallel": "a dragon flies its own way while the clock runs", "regions": "a dragon flies its own way while the clock runs", "reopen": "a dragon flies its own way in the time that the server takes"})

    # B91, B15: what an explosion leaves, and how long digging takes
    BOOM = [("framed_cube", {}), ("framed_hopper", {}), ("framed_shelf", {}), ("framed_lightning_rod", {}), ("framed_cube", {"reinforced": "1b"}), ("framed_double_slope", {}), ("framed_chest", {}), ("framed_door", {"reinforced": "1b"})]
    for name, more in BOOM:
        play(f"an explosion beside a {'strong ' if more else ''}{name[7:].replace('_', ' ')}", ["wait 6"], ["gamerule tnt_explodes true", "gamerule tnt_explosion_drop_decay false", "fill ~-6 ~-1 ~-6 ~6 ~-1 ~6 obsidian",
             *(put(place, frame(name, "", "oak_log", **more)) for place in ((-2, 0, 0), (2, 0, 0), (0, 0, -2), (0, 0, 2))), "summon tnt ~0.5 ~0 ~0.5 {fuse:2}"], [(-2, 0, 0), (2, 0, 0), (0, 0, -2), (0, 0, 2)], data=(), who=(), watch=["items all"],
             players=["Anna"], mode="creative", not_survival="so that the blast doesn't kill whoever counts", where={"Anna": ["~", "~20", "~"]})
    DIG = [("framed_cube", "", "", 60), ("framed_cube", "stone", "", 60), ("framed_slope", "", "wooden_axe", 30), ("framed_fence_gate", "", F + "axe", 10), ("framed_iron_door", "", "iron_pickaxe", 25), ("framed_chest", "", "wooden_axe", 38)]
    for name, first, tool, ticks in DIG:
        play(f"digging a {name[7:].replace('_', ' ')}{' with a camo' if first else ''} with {tool.split(':')[-1].replace('_', ' ') or 'a bare hand'}", [f"hold {tool or 'air'}", f"dig 0 0 2 2 {ticks}", "wait 2"], [put(SPOT, frame(name, "", first or None))], who=("Anna", "Bert"), not_with={"parallel": "how long the cracks take is measured with the computer's own clock, and a busy one is late", "regions": "with regions on Horizon itself often takes a player far from the others for one in the air, who digs five times slower"},
             where={"Bert": ["~", "~", "~5"]}, every=False)
    for name, shape in (("hopper", ""), ("shelf", "facing=north"), ("lightning_rod", "")):
        play(f"one tap on a framed {name.replace('_', ' ')}", ["hold air", "dig 0 0 2 2 0", "wait 2", CLEAR], [put(SPOT, F + f"{name}[{shape}]"), LIES], every=False, data=(), count=False)

    # B26: blocks that join
    JOINS = [("framed_slab", "top=false", 1), ("framed_slab", "top=true", 0), ("framed_panel", "facing=south", 2), ("framed_panel", "facing=north", 3), ("framed_layered_cube", "facing=up,layers=3", 1), ("framed_layered_cube", "facing=up,layers=7", 1),
             ("framed_board", "faces=1", 1), ("framed_board", "faces=2", 2), ("framed_corner_strip", "", 1), ("framed_slab_edge", "", 1), ("framed_pillar_socket", "", 1), ("framed_checkered_cube_segment", "", 1), ("framed_masonry_corner_segment", "", 1), ("framed_half_stairs", "", 1)]
    for name, values, side in JOINS:
        if not all(value.partition("=")[2] in BLOCKS[name]["states"].get(value.partition("=")[0], ()) for value in filter(None, values.split(","))):
            raise SystemExit(f"{name} has no {values}: {BLOCKS[name]['states']}")
        thing = FB + name if "item" in BLOCKS[name] else FB + name.replace("_segment", "")
        play(f"a {name[7:].replace('_', ' ')} on another one, {values or 'as it is'}", [f"hold {thing} 9", f"use 0 0 2 {side}", f"use 0 0 2 {side}", f"use 0 0 2 {(side + 3) % 6}", f"hold {F}hammer", "use", "use", "/" + put(SPOT, "air destroy"), "wait 2"],
             [put(SPOT, frame(name, values, "stone", glowing="1b"))], [SPOT, *(tuple(a + b for a, b in zip(SPOT, way)) for way in list(FACES.values())[1:3])])

    # B22: the blueprint
    COPY = [name for name in FRAMES if "item" in BLOCKS[name]]
    for part, names in grid(dice.sample(COPY, 96), 8):
        acts, spots = [f"hold {F}blueprint"], [(x, 0, z) for x, z in CORNERS[:len(names)]]
        do = [put(place, frame(name, some(dice, name), "oak_log", "stone" if "two" in BLOCKS[name] else None, **dice.choice([{}, {"glowing": "1b"}, {"reinforced": "1b"}, {"emissive": "1b"}]))) for name, place in zip(names, spots)]
        things = [*(f"{FB}{name} 4" for name in names), "oak_log 32", "stone 32", "glowstone_dust 9", F + "reinforcement 9", FB + "glow_paste 9", F + "slab 8", F + "panel 8"]
        acts += [f"/item replace entity @@Anna@@ inventory.{n} with {thing}" for n, thing in enumerate(things)]
        for x, y, z in spots:
            acts += ["sneak on", f"use {x} {y} {z}", "sneak off", f"turn {dice.randrange(-180, 180)} {dice.randrange(-60, 60)}", f"use {x} -1 {z + 1} 1"]
        play(f"blocks copied with a blueprint, part {part}", acts, do, [(x, 0, z + 1) for x, _, z in spots], every=False, watch=["player Anna"])
    play("a blueprint without the things it needs", [f"hold {F}blueprint", "sneak on", "use", "sneak off", "use 1 -1 2 1", "/give @@Anna@@ framedblocks:framed_slope", "use 1 -1 2 1", "/give @@Anna@@ stone", "use 1 -1 2 1"], [put(SPOT, frame("framed_slope", "facing=east", "stone"))], [(1, 0, 2)])
    play("a blueprint of a fluid, a chest and a tank", [f"hold {F}blueprint", *(f"/item replace entity @@Anna@@ inventory.{n} with {what}" for n, what in enumerate([F + "slope 3", CHEST + " 3", F + "tank 3", "water_bucket", "stone 3"])),
         *(part for x in (-2, 0, 2) for part in ("sneak on", f"use {x} 0 2", "sneak off", f"use {x} -1 3 1"))], [put((-2, 0, 2), frame("framed_slope", "", fluid("water"))), put((0, 0, 2), frame("framed_chest", "", "stone")), put((2, 0, 2), frame("framed_tank", "", "stone"))],
         [(-2, 0, 3), (0, 0, 3), (2, 0, 3)], data=[(-2, 0, 3)])

    # B23, B82: the applicator
    def applicator(mode="fixed", slot=0, flags=(), stores=(20, 20, 20, 20), camos=(("minecraft:oak_log", 5), ("minecraft:stone", 1), ("minecraft:glass", 3))):
        kinds = ("glowstone", "phantom_paste", "reinforcement", "glowPaste")
        config = f'{{mode:"{mode}",selected_slot:{slot},' + ",".join(f"apply_{kind}:{str(kind in flags).lower()}" for kind in kinds) + "}"
        inside = "{camo_stacks:[" + ",".join(f'{{index:{n},stack:{{id:"{what}",count:{count}}}}}' for n, (what, count) in enumerate(camos)) + "],modifier_stacks:[" + ",".join(map(str, stores)) + "]}"
        return item(C, applicator_config=config, applicator_content=inside)
    HELD = ["player Anna"]
    ROW = [(x, 0, 2) for x in (-2, -1, 0, 1, 2)]
    for mode in ("fixed", "auto_increment", "cycling", "random"):
        # Where chance picks, there is only one thing to pick
        camos = (("minecraft:oak_log", 5),) if mode == "random" else (("minecraft:oak_log", 2), ("minecraft:stone", 1), ("minecraft:glass", 3))
        play(f"an applicator in mode {mode.replace('_', ' ')}", [f"hold {applicator(mode, camos=camos)}", *(f"use {x} 0 2" for x in (-2, -1, 0, 1, 2)), "use -2 0 2", "use 0 -1 2 1"], [put(place, F + "cube") for place in ROW], ROW, watch=HELD)
        play(f"an applicator in the other hand puts a camo on what is placed, {mode.replace('_', ' ')}", [f"off {applicator(mode, flags=('glowstone', 'reinforcement'), camos=camos)}", f"hold {F}double_slope 5", *(f"use {x} -1 2 1" for x in (-2, 0, 2)), "hold dirt", "use -1 -1 2 1"], [], ROW,
             watch=HELD)
    for flags in (("glowstone",), ("reinforcement", "glowPaste"), ("phantom_paste",)):
        play(f"an applicator that also gives {' and '.join(flags).replace('_', ' ')}", [f"hold {applicator('fixed', flags=flags, stores=(1, 1, 1, 1))}", "use -2 0 2", "use -1 0 2", "use 0 0 2"], [put(place, F + "double_slope") for place in ROW], ROW, watch=HELD)
    play("an applicator's window", [f"hold {applicator()}", *(f"/item replace entity @@Anna@@ inventory.{n} with {what}" for n, what in enumerate(["birch_log 9", "glowstone_dust 30", "stick 2", F + "reinforcement 12", "chest 2", "water_bucket"])),
         "sneak on", "use air", *(f"click {17 + n} 0 shift" for n in range(6)), "wait 9", "click 0 0 click", "click 7 0 click", "click 1 1 click", "click 8 0 click", "click 2 0 throw", "click 2 1 swap", "click 0 0 shift", "wait 6", "close", "sneak off", "use"],
         [put(SPOT, F + "cube")], watch=["menu Anna", *HELD], not_with=dict.fromkeys(("parallel", "regions"), "what the last click takes depends on the tick it comes in, in Java too: two plays of Java differ while the clock runs"),
         ignore=[{"path": f"menu Anna.slots.{n}", "why": "our robot player can't read what comes after the applicator in Java's list. These places are empty, and what the player has is asked too"} for n in range(45, 54)],
         can_not_read="the applicator itself lies in this menu, and what it keeps is asked of the server")
    play("an applicator in the left hand is filled by its window", [f"off {applicator()}", "/item replace entity @@Anna@@ inventory.0 with birch_log 9", "sneak on", "use offhand", "click 17 0 shift", "close", "wait 2"], [], (), count=False, not_with={"regions": NOBODY},
         watch=[*(f'command execute if data entity @@Anna@@ equipment.offhand.components."framedblocks:applicator_content".camo_stacks[{{index:{n}}}]' for n in range(5)), "command execute if items entity @@Anna@@ container.* birch_log"])

    # B24, B52: the paint roller
    ROLLER = FB + "paint_roller"
    # The player's own inventory: 9 to 11 are what lies there, 36 is the roller in the hand. Its own menu only tells how it works
    play("a paint roller filled in the hand's own menu and used", [f"hold {ROLLER}", "/item replace entity @@Anna@@ inventory.0 with moss_carpet 5", "/item replace entity @@Anna@@ inventory.1 with short_grass 4", "/item replace entity @@Anna@@ inventory.2 with stone 3",
         "click 9 0 click", "click 36 0 click", "use", "use", "click 36 1 click", "click 41 0 click", "use", "use", "use air", "close", "click 11 0 click", "click 36 0 click", "click 40 0 click"], [put(SPOT, F + "cube")], watch=HELD)
    COVERS = sorted(p.stem for p in (HERE.parents[1] / "mods/framedblocks/data/framedblocks/framedblocks/block_overlay").glob("*.json"))
    for part, names in grid(COVERS, 8):
        acts = []
        for name, (x, z) in zip(names, CORNERS):
            acts += [f'hold {item("paint_roller", paint_roller_contents=f"{{overlay:{chr(34)}framedblocks:{name}{chr(34)},count:2}}")}', f"use {x} 0 {z} 1", f"use {x} 0 {z} 1", f"use 0 0 {5 if z > 0 else -5} 2"]
        acts += [f"hold {ROLLER}", *(f"use {x} 0 {z} 1" for x, z in CORNERS[:4])]
        play(f"every cover of the paint roller, part {part}", acts, [put((x, 0, z), F + dice.choice(["cube", "slab", "slope", "stairs", "double_slab"])) for x, z in CORNERS], [(x, 0, z) for x, z in CORNERS], every=False, watch=HELD)

    # B25, B83: choosing how a block will stand
    CHOICES = [name for name in FRAMES if "item" in BLOCKS[name]]
    for part, names in grid(dice.sample(CHOICES, 64), 8):
        acts = []
        for name, (x, z) in zip(names, CORNERS):
            forward = dice.randrange(1, 5)
            acts += [f"hold {FB}{name} 2", "message framedblocks:toggle_state_cycle [0]", *(["message framedblocks:toggle_state_cycle [1]"] * forward), *(["message framedblocks:toggle_state_cycle [2]"] * dice.randrange(2)), f"use {x} -1 {z} 1"]
        play(f"blocks put down as they were chosen, part {part}", acts, [], [(x, 0, z) for x, z in CORNERS[:len(names)]], every=False)
    play("a slope put down where somebody stands", [f"hold {F}slope 3", "use 0 -1 0 1", f"hold {F}cube 3", "use 0 -1 0 1", "message framedblocks:toggle_state_cycle [0]", "use 0 -1 0 1"], [], [(0, 0, 0)])
    play("a board that has that side already", [f"hold {F}board 5", "message framedblocks:toggle_state_cycle [0]", "use 0 0 2 1", "use 0 0 2 2"], [put(SPOT, frame("framed_board", "faces=3", "stone"))], [SPOT, (0, 1, 2), (0, 0, 1)])

    # B93: a wall's corner panels
    for name in ("large", "stacked", "ext", "ext_double", "small", "ext_inner"):
        play(f"a {name.replace('_', ' ')} corner slope panel on a wall", [f"hold {F}{name}_corner_slope_panel 9", "turn 0 0", "use 0 1 3 2", "use -2 0 3 2", "use 2 2 3 2"], [f"fill {at(-3, 0, 3)} {at(3, 3, 3)} stone"], [(0, 1, 2), (-2, 0, 2), (2, 2, 2)])

    # B43, B80: crafting
    CRAFT = {"a wrench turns stairs with a camo": [("framed_stairs", ["oak_log"], 1), "framedblocks:framed_wrench"], "a wrench turns a slab edge": [("framed_slope", [], 1), "framedblocks:framed_wrench"],
             "a brush puts a camo in": [("framed_cube", [], 2), "minecraft:brush", None, "minecraft:oak_log"], "a brush puts two in": [("framed_double_slope", [], 1), "minecraft:brush", None, "minecraft:oak_log", "minecraft:stone"],
             "a brush and the second only": [("framed_double_slope", [], 1), "minecraft:brush", None, None, "minecraft:stone"], "a brush and a torch": [("framed_cube", [], 1), "minecraft:brush", None, "minecraft:torch"], "a brush and water": [("framed_cube", [], 1), "minecraft:brush", None, "minecraft:water_bucket"],
             "a brush over an older camo": [("framed_cube", ["oak_log"], 1), "minecraft:brush", None, "minecraft:stone"], "a brush without anything": [("framed_cube", [], 1), "minecraft:brush"], "a frame in a frame": [("framed_cube", [], 1), "minecraft:brush", None, "framedblocks:framed_cube"]}
    STAIRS = F + "vertical_stairs"
    MADE = {"a wrench turns stairs with a camo": [dropped(STAIRS), dropped(STAIRS, ',components:{"framedblocks:camo_list":[{}]}'), dropped(FB + "framed_wrench")]}
    CAMO_OF = {"a brush puts a camo in": ["minecraft:oak_log"], "a brush puts two in": ["minecraft:oak_log", "minecraft:stone"], "a brush and the second only": ["minecraft:stone"], "a brush over an older camo": ["minecraft:stone"]}
    for what, things in CRAFT.items():
        inside = []
        for n, one in enumerate(things):
            if isinstance(one, tuple):
                parts = ',components:{"framedblocks:camo_list":[' + ",".join(map(camo, one[1])) + "]}" if one[1] else ""
                inside.append(f'{{Slot:{n}b,id:"{FB}{one[0]}",count:{one[2]}{parts}}}')
            elif one:
                inside.append(f'{{Slot:{n}b,id:"{one}",count:1}}')
        play(f"crafting: {what}", ["wait 3", "/" + put((0, 0, 3), "redstone_block"), "wait 8", "wait 8"], [put(SPOT, f"crafter[orientation=north_up]{{Items:[{','.join(inside)}]}}")], who=(),
             watch=MADE.get(what, ["items all"]) + [drops(name) for name in CAMO_OF.get(what, ())], nothing_left="where the original makes nothing, nothing lies there")

    # B41: the framing saw's window; B42, B85: the powered saw
    STUFF = [F + "cube 64", F + "slab 10", "redstone 20", "stick 5", F + "stairs 3", "rail 7", item("framed_cube", "stone") + " 5"]
    HAS = [f"item replace entity @@Anna@@ inventory.{n} with {what}" for n, what in enumerate(STUFF)]
    SAWED = ["hold air", "use", "click 5 0 shift", "click 4 0 click", "click 20 0 click", "click 4 1 click", "click 21 0 click", "click 4 1 swap", "click 4 0 shift", "click 0 0 shift", "click 9 0 shift", "click 4 0 shift", "click 7 0 shift", "click 11 0 click", "click 0 0 click", "click 4 0 click", "close", "wait 2"]
    play("the framing saw's window", SAWED, [*HAS[:-1], put(SPOT, FB + "framing_saw")], watch=["menu Anna"])
    play("the framing saw's window, with a cube that has a camo", SAWED, [*HAS, put(SPOT, FB + "framing_saw")])
    SAW = FB + "powered_framing_saw"
    WORK = {0: ("framedblocks:framed_cube", 9)}
    FORGETS = "Java forgets the recipe when the world is opened again and stands still (B85). A situation of its own plays that"
    for recipe in (3, 9, 40, 120, 200):
        play(f"the powered saw makes its recipe {recipe}", ["hold air", "use", f"button {recipe}", "wait 3", "wait 3", "wait 10", "wait 30", "wait 400", "close"], [put(SPOT, SAW + "[facing=north]"), filled(SPOT, WORK, 5), powered(SPOT, 5000), *beside()], data=(),
             watch=["menu Anna", "numbers Anna", signal((0, 0, 3))], not_with={"reopen": FORGETS})
    lies = lambda what: f'command execute if entity @e[type=item,distance=..12,nbt={{Item:{{id:"{FB}{what}"}}}}]'
    play("the powered saw still knows its recipe after the world was opened again", ["hold air", "use", "button 9", "close", "wait 40", "/" + powered(SPOT, 5000), "wait 50", "/" + put(SPOT, "air destroy"), "wait 3", CLEAR, "wait 1"],  # else the saw lies there, and a situation near it that has ended or not counts it
        
         [put(SPOT, SAW + "[facing=north]"), filled(SPOT, {0: ("framedblocks:framed_cube", 1)}, 5)], data=(), watch=[lies("framed_cube"), lies("framed_prism_corner")], count=False,
         never={lies("framed_cube").partition(" ")[2]: "only the original has the cube left, and only once the world was opened again"},
         not_with=dict.fromkeys(("parallel", "regions"), "it is about a restart, and the clock runs there: how far the saw gets is up to the computer"))
    # A saw that stopped rests for 40 ticks first, and the regions game with pauses is 5 times as slow. So all that works by itself, such as saws,
    # hoppers and water, waits until long after it is done: only its end is compared there
    play("the powered saw without power, and then with little", ["hold air", "use", "button 3", "wait 10", "/" + powered(SPOT, 120), "wait 20", "button -1", "/" + powered(SPOT, 900), "wait 400", "button 5", "wait 600", "click 4 0 click", "click 20 0 click", "click 0 1 swap", "wait 20", "close"],
         [put(SPOT, SAW + "[facing=north]"), filled(SPOT, WORK, 5)], data=(), watch=["menu Anna", "numbers Anna"])
    play("hoppers fill and empty the powered saw", ["hold air", "use", "button 3", "close", "wait 100", "wait 120", "wait 600", "/" + put(SPOT, "air destroy"), "wait 3"], [put(SPOT, SAW + "[facing=north]"), powered(SPOT, 5000),
         # A saw without a recipe takes everything, also what then stops it. So the hoppers begin once she chose one, also in a slow game.
         # The saw takes nothing from above, so that hopper keeps its cube
         put((0, 0, 3), 'hopper[facing=north]{TransferCooldown:100,Items:[{Slot:0b,id:"framedblocks:framed_cube",count:5},{Slot:1b,id:"minecraft:stick",count:3},{Slot:2b,id:"framedblocks:framed_stairs",count:4}]}'),
         put((0, 1, 2), 'hopper[facing=down]{TransferCooldown:100,Items:[{Slot:0b,id:"framedblocks:framed_cube",count:1}]}'), put((0, -1, 2), "hopper[facing=west]")], data=[(0, 0, 3), (0, 1, 2), (0, -1, 2)], every=True, not_with={"reopen": FORGETS})

    # B16, B89, B94: what burns. A fire that never goes out on every side, long enough that whatever can burn is gone
    BURN = [("framed_cube", "", "oak_planks", None), ("framed_cube", "", "stone", None), ("framed_cube", "", None, None), ("framed_slope", "waterlogged=true", "oak_planks", None), ("framed_slope", "", "oak_planks", None), ("framed_double_slope", "", "oak_planks", "oak_planks"),
            ("framed_double_slope", "", "oak_planks", None), ("framed_double_slope", "", None, "oak_planks"), ("framed_cube", "", "white_wool", None), ("framed_cube", "reinforced", "white_wool", None)]
    for name, values, first, second in BURN:
        what = f"{name[7:].replace('_', ' ')} with {(first or 'nothing').replace('_', ' ')}{' and ' + (second or 'nothing').replace('_', ' ') if 'two' in BLOCKS[name] else ''}{' in water' if '=' in values else ' and obsidian' if values else ''}"
        # Else a fire only spreads where a player is near
        do = ["gamerule fire_spread_radius_around_player -1", put((0, 3, 2), frame(name, values, first, second) if values != "reinforced" else frame(name, "", first, reinforced="1b"))]
        for x, z in ((1, 2), (-1, 2), (0, 3), (0, 1)):
            do += [put((x, 2, z), "netherrack"), put((x, 3, z), "fire")]
        play(f"fire around a {what}", ["wait 900"], do, [(0, 3, 2)], who=(), data=(), not_with={"parallel": "it takes long, and nothing in it is shared", "regions": "it takes long, and nothing in it is shared", "reopen": "a fire goes out by chance when the world opens again"},
             **({"never": {"minecraft:water[level=0]": "nothing burns in water, so the frame stays and no water is left on its own"}, "cannot_tell": "in the original the frame burns, and by chance it leaves its water or a fire that goes out. Ours stays"} if "=" in values else {}))

    # B16: slipping, bouncing, plants
    play("things that fall on a frame with slime and slide on a slippery one", ["wait 3"] * 12, [put((4, 0, 2), frame("framed_cube", "", "slime_block")), *(put((x, 0, -2), frame("framed_cube", "", "blue_ice" if x < 0 else "stone")) for x in range(-6, 6)),
         *(f"summon pig {at(x + .5, y, z + .5)} {{UUID:@@{name}@@,Silent:1b,attributes:[{{id:\"minecraft:movement_speed\",base:0.0d}}]{more}}}" for name, x, y, z, more in (
             ("on_slime", 4, 3, 2, ""), ("slides", -6, 1, -2, ",Motion:[0.8d,0.0d,0.0d]")))], (), who=(), expect=("Pos",), watch=["entities pig"], not_with=MOVES,
         ignore=[{"path": f"pig.*.{what}*", "why": "only how it falls, bounces and slides counts here, and a pig looks around by chance"} for what in ("HurtByTimestamp", "attributes", "item_based_steering", "Rotation")])
    # The game's own slime block throws a pig higher in Horizon than in Java 26.1, just as high as this one. So only that it's thrown up counts
    play("a pig on a bouncy frame", ["wait 11"], [put(SPOT, F + "bouncy_cube"), "summon pig ~0.5 ~3 ~2.5 {Silent:1b,NoAI:0b}"], (), who=(), data=(), expect=("Test passed",), not_with=MOVES,
         watch=["command execute positioned ~0.5 ~2.5 ~2.5 if entity @e[type=pig,distance=..0.6]"])
    PLANTS = ["poppy", "cactus", "sugar_cane", "wheat", "brown_mushroom", "dead_bush", "oak_sapling", "nether_wart", "bamboo_sapling", "azalea", "crimson_fungus", "sweet_berry_bush", "torch", "wither_rose", "fern", "chorus_plant"]
    GROUND = [None, "grass_block", "dirt", "sand", "farmland", "netherrack", "soul_sand", "crimson_nylium", "end_stone", "stone", "clay", "gravel", "mycelium", "terracotta", "mud", "moss_block"]
    # A quarter of the plants at a time: with the pauses of the regions check, one tick that puts down 512 blocks takes longer than Horizon allows
    for name in ("cube", "slab[top=true]", "double_slab"):
        spots = [(x, z) for x in range(-16, 16, 4) for z in range(-16, 16, 4)]
        for part in range(4):
            pairs = [(plant, ground) for plant in PLANTS[part * 4:part * 4 + 4] for ground in GROUND]
            do = [put((x, 0, z), frame("framed_" + name.partition("[")[0], name.partition("[")[2].rstrip("]"), ground, "stone" if "double" in name else None)) for (_, ground), (x, z) in zip(pairs, spots)]
            # The light first, and the plants once it is there: a mushroom asks for it
            do += [put((x, 2, z), "light") for x, z in spots]
            plants = ["/" + put((x, 1, z), plant) for (plant, _), (x, z) in zip(pairs, spots)]
            play(f"what grows on a framed {name.partition('[')[0].replace('_', ' ')}, part {part + 1}", ["wait 20", *plants, "wait 6"], do, [(x, 1, z) for x, z in spots], who=(), data=(), every=False)

    INSIDE = ["dirt", "moss_block", "mud", "clay", "podzol", "stone"]
    play("big dripleaf and cocoa on what is in a frame", ["hold big_dripleaf 9", *(f"use {x} 0 2 1" for x in range(-3, 3)), "use 3 0 2 1", "hold cocoa_beans 9", *(f"use {x} 0 -2 3" for x in range(-3, 4)), "wait 3"],
         [*(put((x, 0, 2), frame("framed_cube", "", what)) for x, what in zip(range(-3, 3), INSIDE)), put((3, 0, 2), "dirt"),
          *(put((x, 0, -2), frame(*what)) for x, what in zip(range(-3, 3), (("framed_cube", "", "jungle_log"), ("framed_cube", "", "stripped_jungle_wood"), ("framed_cube", "", "oak_log"), ("framed_slope", "facing=south", "jungle_log"), ("framed_slope", "facing=north", "jungle_log"), ("framed_double_slope", "", "jungle_log", "stone")))), put((3, 0, -2), "jungle_log")],
         [*((x, 1, 2) for x in range(-3, 4)), *((x, 0, -1) for x in range(-3, 4))], data=(), every=False)

    # Horizon's stairs all know water. In Java these don't
    play("double stairs hold no water", ["hold water_bucket", "use", "wait 2", "/" + put((3, 0, 2), "water"), f"hold {F}double_stairs 2", "use 3 -1 2 1", "wait 3"],
         [put(SPOT, F + "double_stairs"), put((3, -1, 2), "stone")], [SPOT, (0, 1, 2), (0, 0, 1), (3, 0, 2)])

    # What water washes away. 26.4 asks a tag for it, 26.1 the block
    LOOSE = ["pressure_plate", "stone_pressure_plate", "obsidian_pressure_plate", "gold_pressure_plate", "iron_pressure_plate", "waterloggable_pressure_plate", "button[face=floor]",
             "stone_button[face=floor]", "large_button[face=floor]", "large_stone_button[face=floor]", "lever[face=floor]", "torch", "soul_torch", "copper_torch", "redstone_torch", "wall_torch",
             "soul_wall_torch", "copper_wall_torch", "redstone_wall_torch", "flower_pot", "door", "trapdoor", "sign", "ladder", "banner", "rail_slope", "fancy_rail"]
    spots = [(x, z) for x in range(-12, 13, 4) for z in range(-6, 7, 4)][:len(LOOSE)]
    do = [put((x, 0, z + 1), "stone") for name, (x, z) in zip(LOOSE, spots) if "wall" in name or name == "ladder"] + [put((x, 0, z), F + name) for name, (x, z) in zip(LOOSE, spots)]
    play("what water washes away", ["wait 2", "wait 7"], do + [put((x, 1, z), "water") for x, z in spots], [(x, 0, z) for x, z in spots], who=(), data=(), expect=("water",))

    # B38: picking
    for part, names in grid(FRAMES, 32):
        acts, spots = [], [(x, 0, z) for x, z in NEAR[:16]]
        for n, name in enumerate(names):
            if n % 16 == 0:
                acts += ["/" + put(place, frame(one, some(dice, one), "oak_log", "stone" if "two" in BLOCKS[one] else None)) for one, place in zip(names[n:n + 16], spots)]
            x, y, z = spots[n % 16]
            acts += [f"hold air", f"pick {x} {y} {z}{' whole' if n % 2 else ''}", "read"]
        play(f"the middle mouse button on every block, part {part}", acts, [], (), every=False, watch=HELD, expect=("framed",), **CREATIVE)

    # ------------------------------------------------------------ other settings
    play("a chest as a camo, and none of it is used up", ["hold chest 2", "use", "/" + put((2, 0, 2), F + "cube"), "hold stone 2", "use 2 0 2", f"hold {F}hammer", "use 2 0 2", "use", "hold glowstone_dust 2", "use 2 0 2"], [put(SPOT, F + "cube")], [SPOT, (2, 0, 2)], kind="changed")
    play("phantom paste takes the shape away", ["hold framedblocks:phantom_paste 2", "use", "hold stone 2", "use", "/summon armor_stand ~0.5 ~2 ~2.5 {UUID:@@falls@@}", "/summon armor_stand ~2.5 ~2 ~2.5 {UUID:@@stands@@}", "wait 20", f"hold {F}wrench", "use", "hold brush", "use"],
         [put(SPOT, F + "slab"), put((2, 0, 2), F + "slab")], [SPOT, (2, 0, 2)], watch=["entities armor_stand"], kind="changed")
    play("the powered saw uses up its last cube and gets another", ["hold air", "use", f"wait {2 + OPENS}", "button 3", "wait 3", *["wait 0"] * 20, "wait 20", *["wait 0"] * 24, "wait 400", "close"],
         [put(SPOT, SAW + "[facing=north]"), filled(SPOT, {0: ("framedblocks:framed_cube", 1)}, 5), powered(SPOT, 5000), put((0, 1, 2), 'hopper[facing=down]{TransferCooldown:' + str(16 + OPENS) + ',Items:[{Slot:0b,id:"framedblocks:framed_cube",count:3}]}')], data=(), gap=1, watch=["menu Anna", "numbers Anna"],
         not_with={"reopen": FORGETS})
    for kind in ("flat", "changed"):
        said = "" if kind == "flat" else ", with other settings"
        play(f"a one-way window and whose it is{said}", [f"hold {F}one_way_window 2", "use 0 -1 2 1", f"hold {F}wrench", "use", "use 0 0 2 3", "Bert: hold " + F + "wrench", "Bert: use 0 0 2 1", "Bert: use 0 0 2 2", "Bert: sneak on", "Bert: use 0 0 2 2"], [], who=("Anna", "Bert"), where={"Bert": ["~", "~", "~4"]}, kind=kind)
        play(f"the powered saw with a lot to do{said}", ["hold air", "use", "button 3", "wait 5", "wait 10", "wait 30", "wait 400", "close"], [put(SPOT, SAW + "[facing=north]"), filled(SPOT, WORK, 5), powered(SPOT, 1100)], data=(), watch=["menu Anna", "numbers Anna"], kind=kind, not_with={"reopen": FORGETS})
        # How much power fits in it and goes in each tick, both numbers of the settings
        play(f"another mod fills the powered saw with power{said}", [f"/data merge block {at(1, 0, 2)} {{push:700}}", "wait 1", "wait 4", "wait 40"], [put(SPOT, SAW + "[facing=north]"), put((1, 0, 2), "testmachines:power_tester")],
             places=(), who=(), data=[(1, 0, 2)], expect=("pushed",), kind=kind, not_with=EVERY_TICK)
        play(f"a frame of planks beside a fire{said}", ["wait 900"], [put((0, 3, 2), frame("framed_cube", "", "oak_planks")), *(one for x, z in ((1, 2), (-1, 2), (0, 3), (0, 1)) for one in (put((x, 2, z), "netherrack"), put((x, 3, z), "fire")))], [(0, 3, 2)], who=(), data=(), kind=kind,
             not_with={"parallel": "it takes long, and nothing in it is shared", "regions": "it takes long, and nothing in it is shared", "reopen": "a fire goes out by chance when the world opens again"})
    for kind in ("light", "changed"):
        said = "" if kind == "light" else ", with other settings"
        for what, shape in (("torch", ""), ("redstone_torch", ""), ("soul_lantern", ""), ("copper_wall_torch", "facing=north")):
            play(f"how light a {what.replace('_', ' ')} with glowstone is{said}", ["hold glowstone_dust 5", "use", "wait 3", "hold glowstone 2", "use", "wait 3"], ["fill ~-3 ~-1 ~-1 ~3 ~4 ~5 stone hollow", put((0, 0, 3), "stone"), put(SPOT, F + what + f"[{shape}]")],
                 watch=light((0, 1, 2)), where={"Anna": ["~", "~", "~"]}, kind=kind, data=(), **DARK)
        play(f"how light frames are{said}", ["hold glowstone_dust 5", "use", "wait 3", "use 0 0 2 1", "hold brush", "use", "wait 3", "hold glowstone 2", "use", "wait 3"], ["fill ~-3 ~-1 ~-1 ~3 ~4 ~5 stone hollow", put(SPOT, F + "slab")], watch=light((0, 1, 2)), where={"Anna": ["~", "~", "~"]}, kind=kind,
             **DARK)

    # Ice knows how light it is, also where no question can ask. It stands still for the tick that is read: in it, melting would be chance
    play("ice melts above a frame once something in it gives light", ["wait 40", "/gamerule random_tick_speed 0", "hold glowstone 2", "use", "/gamerule random_tick_speed 400", "wait 80"], ["gamerule random_tick_speed 400", "fill ~-3 ~-1 ~-1 ~3 ~4 ~5 stone hollow", put(SPOT, F + "cube"), put((0, 1, 2), "ice")],
         watch=["command execute if block ~ ~1 ~2 ice", "command execute if block ~ ~1 ~2 water"], where={"Anna": ["~", "~", "~"]}, kind="light", data=())

# ---------------------------------------------------------------- clicks.py: where on a side somebody clicks
else:
    dice = random.Random(29)

    def spot(side, low=.06):
        """Somewhere on a side: across, up and along the block."""
        return tuple(round(float(way > 0) if way else dice.uniform(low, 1 - low), 2) for way in list(FACES.values())[side])

    def click(place, side, where=None, hand=0):
        return "use " + " ".join(map(str, (*place, side, hand, *(where or spot(side)))))
    CORNERS = [(x, z) for x in (-3, 0, 3) for z in (-3, 0, 3) if x or z]

    # B4: where on the side somebody clicks, how they look and whether they sneak decide how a block stands
    ITEMS = [name for name in FRAMES if "item" in BLOCKS[name]]
    for part, names in grid(ITEMS, 8):
        acts, there = [], []
        for name, (x, z) in zip(names, CORNERS):
            for side in (UP, WEST if x < 0 else EAST, NORTH if z < 0 else SOUTH):
                sneaks = dice.random() < .2
                more = [*(["sneak on"] if sneaks else []), f"hold {FB}{name} 2", f"turn {dice.randrange(-180, 180)} {dice.randrange(-80, 80)}", click((x, 0, z), side), *(["sneak off"] if sneaks else [])]
                if name == "framed_ext_corner_slope_panel" and side != UP:
                    continue  # on a wall ours turns it on purpose, B93 of PORT.md: the usual script has that, and can say so
                there.append(tuple(a + b for a, b in zip((x, 0, z), FACES[SIDES[side]])))
                acts += more
        play(f"every block put down with a click somewhere on a side, part {part}", acts, [put((x, 0, z), "stone") for x, z in CORNERS[:len(names)]], there, every=False)

    # B6, B7, B26: a second block, or a camo, on whatever part of a block is clicked
    HALVES = [name for name in FRAMES if "two" in BLOCKS[name]]
    for part, names in grid(HALVES, 16):
        acts, spots = [], [(x, 0, z) for x, z in NEAR[:len(names)]]
        for thing in ("oak_log 9", "stone 9", F + "hammer"):
            acts.append(f"hold {thing}")
            for place in spots:
                side = dice.choice([UP, NORTH, SOUTH, WEST, EAST])
                acts += [f"turn {dice.randrange(-180, 180)} {dice.randrange(-80, 80)}", click(place, side)]
            acts.append("read")
        play(f"camos in the halves that are clicked, part {part}", acts, [put(place, frame(name, some(dice, name))) for name, place in zip(names, spots)], spots, every=False)
    JOIN = ["framed_slab", "framed_panel", "framed_board", "framed_layered_cube", "framed_slope", "framed_half_board", "framed_cube", "framed_corner_strip"]
    for name in JOIN:
        if "item" not in BLOCKS.get(name, ()):
            continue
        for number in (1, 2):
            acts = []
            for n in range(8):
                acts += [f"hold {FB}{name} 5", f"turn {dice.randrange(-180, 180)} {dice.randrange(-80, 80)}", click(SPOT, dice.randrange(6))]
            play(f"clicks with a {name[7:].replace('_', ' ')} on another one, {number}", acts, [put(SPOT, frame(name, some(dice, name), "stone"))], [SPOT, (1, 0, 2), (-1, 0, 2), (0, 1, 2), (0, 0, 1), (0, 0, 3)], data=[SPOT])

    # B19, B22: the wrench and the blueprint look at the spot too
    for part, names in grid(FRAMES, 16):
        acts, spots = [], [(x, 0, z) for x, z in NEAR[:len(names)]]
        for tool in (F + "wrench", F + 'wrench[framedblocks:wrench_mode="secondary"]', F + "wrench"):
            acts.append("hold " + tool)
            acts += [click(place, dice.randrange(6)) for place in spots]
            acts.append("read")
        play(f"the wrench on some spot of every block, part {part}", acts, [put(place, frame(name, some(dice, name), camo("oak_log", axis="x"))) for name, place in zip(names, spots)], spots, every=False)

    # B27: hammering. The left button, so the hammer comes down where the player looks
    for name in ("framed_collapsible_block", "framed_collapsible_copycat_block"):
        for number in range(1, 9):
            acts = [f"hold {F}hammer"]
            for n in range(5):
                x, z = dice.choice([(-1, 0), (0, 0), (1, 0)])
                side = dice.choice([UP, NORTH])
                a, b, c = spot(side)
                acts += [*(["sneak on"] if n == 3 else []), f"aim {SPOT[0] + a} {SPOT[1] + b} {SPOT[2] + c}", f"hit 0 0 2 {side}", *(["sneak off"] if n == 3 else [])]
            play(f"a {name[7:].replace('_', ' ')} hammered, {number}", acts, [put(SPOT, frame(name, "", "oak_log" if number % 2 else None))])

    # B32: which place in a shelf or a bookshelf
    for name in ("shelf", "chiseled_bookshelf"):
        acts = []
        for n in range(10):
            acts += [f"hold {('book 2' if n % 4 else 'enchanted_book') if name[0] == 'c' else dice.choice(['diamond 5', 'stick 3', 'torch 2'])}" if n % 3 else "hold air", click(SPOT, NORTH)]
        play(f"the places of a {name.replace('_', ' ')}", [*acts, "/" + put(SPOT, "air destroy"), "wait 2"], [put(SPOT, F + f"{name}[facing=north]"), *beside()], watch=["command data get block ~ ~ ~3 OutputSignal"])
    play("a sign's side by where somebody stands", ["hold red_dye", "use 0 0 2 2 0 .5 .5 0", "hold blue_dye", "use 0 0 2 3 0 .5 .5 1"], [put(SPOT, F + "sign[rotation=8]")])

    # B41: choosing in the framing saw
    STUFF = [F + "cube 64", "redstone 20", "rail 7", "glass_pane 9", "stick 9", F + "slab 9", "ladder 9", "copper_ingot 9", "iron_nugget 9"]
    HAS = [f"item replace entity @@Anna@@ inventory.{n} with {what}" for n, what in enumerate(STUFF)]
    for number in range(1, 7):
        acts = ["hold air", "use", "click 5 0 shift"]
        for recipe in dice.sample(range(250), 5):
            acts += [f"recipe {recipe}", "click 4 0 click", "click 30 0 click"]
        acts += [f"click {5 + n} 0 shift" for n in (1, 2, 4)] + [f"recipe {dice.randrange(250)}", "click 4 0 shift", "close", "wait 2"]
        play(f"recipes chosen in the framing saw, {number}", acts, [*HAS, put(SPOT, FB + "framing_saw")], watch=["menu Anna"], data=())

    # B23: the applicator's buttons
    play("the applicator's buttons", [f"hold {FB}camo_applicator", "sneak on", "use air", *(f"mode {n}" for n in (1, 2, 3, 0, 7)), *(f"slot {n}" for n in (3, 15, 16, -1)), *(f"apply {kind} {on}" for kind in range(4) for on in (1, 0, 1)), "close"], [], (), watch=["player Anna"],
         expect=("applicator_config",))

HEAD = """# FramedBlocks beside the original: tools/framedblocks/twin.py says how this is made.
plain = false
# Horizon rounds the eighth digit of how fast and where something moves in its own way.
tolerance = 0.00001
channels = [[1, "framedblocks:open_sign_screen", "3", 1], [1, "framedblocks:culling_update", "3", 1], [1, "framedblocks:select_framing_saw_recipe", "3", 0], [1, "framedblocks:encode_saw_pattern", "3", 0],
    [1, "framedblocks:camo_applicator_set_mode", "3", 0], [1, "framedblocks:camo_applicator_set_slot", "3", 0], [1, "framedblocks:camo_applicator_configure_modifier", "3", 0], [1, "framedblocks:toggle_state_cycle", "3", 0]]

[messages]
"framedblocks:toggle_state_cycle" = { java = "number", ours = "int" }

[[ignore]]
path = "*.state.Name"
why = "Minecraft 26.4 calls the name of a saved block `id`. Which block it is, is a question of its own"

[[ignore]]
path = "*.state.id"
why = "The same"

[[ignore]]
path = "*.state.Properties*"
why = "The same for the values of its state"

[[ignore]]
path = "*.state.properties*"
why = "The same"

[[ignore]]
path = "armor_stand.*.HurtByTimestamp"
why = "An armor stand is the game's own, and the mod does nothing with who hit it. How it falls and where it stands is compared"

[[ignore]]
path = "armor_stand.*.attributes*"
why = "An armor stand is the game's own, and the mod does nothing with its attributes. How it falls and where it stands is compared"

[[ignore]]
path = "block *.horizon:shapes*"
why = "Horizon keeps the shape of some blocks beside what is in them. In Java that is worked out from the offsets, and those are compared"

[[ignore]]
path = "player *.minecraft:block_entity_data.inventory*"
why = "What a picked chest keeps has another name in ours, and nothing is in it (B98). What a chest that was put down with it holds is looked at in its window"

[[ignore]]
path = "player *.minecraft:block_entity_data.Items*"
why = "The same"

[[ignore]]
path = "block *.last_interacted_slot"
why = "Java writes down -1 as long as nobody touched it, the game of Horizon leaves that out. A comparator tells which place it was"

[[ignore]]
path = "block *.align_items_to_bottom"
why = "Java writes down that it is off, the game of Horizon leaves that out"

[[ignore]]
path = "block *.fluid"
why = "Java writes down an empty tank, ours leaves that out. A fluid in it has a name and an amount, and those are compared"

[[ignore]]
path = "block *.allow_op_features"
why = "Whether a sign may run commands is new in Minecraft 26.4, so only ours can write it down. What a click on the sign does is compared"

[[ignore]]
path = "block *.speed_multiplier"
why = "New in the furnace of Minecraft 26.4. What it makes of the items is compared"

[[ignore]]
path = "block *.components"
why = "Java writes down that a block keeps nothing from its item, Horizon leaves that out, for the game's own blocks too"

[[mask]]
pattern = '(?s)Running function \\S+?\\n?(?=Function )'
why = "Horizon puts both sentences of an answer on one line, where Java has two"

[[ignore]]
path = "items all.* with *framedblocks:blueprint_data*"
why = "The same for the block in a blueprint. What it puts down is looked at in the world"

[[ignore]]
path = "items all.* with *framedblocks:camo_list*"
why = "The same for the camos in an item. How many there are is counted as well, and a question of its own says which camos"

[[ignore]]
path = "item.all.* with *framedblocks:camo_list*"
why = "The same for the camos in an item on the ground"
"""


def files(kind):
    out = []
    for game, functions in FUNCTIONS.items():
        made = {"world/datapacks/asks/pack.mcmeta": PACK, **asks(game), "world/datapacks/fb/pack.mcmeta": PACK, **{f"world/datapacks/fb/data/fb/function/{name}.mcfunction": text + "\n" for name, text in functions.items()}}
        if kind in ("light", "changed"):
            made |= LIGHTS
        if kind == "changed":
            made["config/framedblocks-server.toml"] = CHANGED
        out.append(f"[world.files.{game}]\n" + "\n".join(f"{json.dumps(name)} = {json.dumps(text)}" for name, text in made.items()))
    return "\n".join(out)


if missing:
    sys.exit(f"{len(missing)} places are not in {KNOWN.name} yet, such as {missing[0]}. Let the original play: tools/framedblocks/learn.py")
script.write("tools/framedblocks/twin.py", HEAD, {kind: files(kind) for kind in ("flat", "few", "changed", "light")})
