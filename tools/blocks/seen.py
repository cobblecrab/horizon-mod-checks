#!/usr/bin/env python3
"""What a block does in the running game, for the facts that a mod's code gives and no list shows: its color on a map, and how high
somebody jumps from it.

    seen.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER
            [--map 'mymod:{oak,birch}_log[axis={x,y,z}]']... [--jump 'mymod:honey_{1..9}x']... [--threads regions]

Plays both games and ends with 0 when every block does the same. Braces work as in a shell, {1..9} too.
The map: a player opens one above a field of the blocks, 4 by 4 of each, and the colors are read from the saved map. 1024 blocks fit.
The jump: a slime stands on each block. The game goes tick by tick until every slime has jumped, and its speed upwards right then says
how high. When it jumps is chance, how fast is not. Of a block of stone it always says 0.42.
To use it for a mod: a [[test]] in tools/twin/scripts/MOD/own.toml. A row in facts.toml may then name that test in `shown_by`.
"""
import argparse
import gzip
import re
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/twin"))
import players  # noqa: E402
import servers  # noqa: E402

WIDTH = 32  # blocks of the list beside each other on a map, 4 dots each
JUMPS = 90  # ticks. A slime waits 10 to 30 between two jumps


def spread(word):
    """'a{b,c}' -> ['ab', 'ac'], and '{1..3}' -> 1, 2, 3."""
    found = re.search(r"\{([^{}]*)\}", word)
    if not found:
        return [word]
    ends = re.fullmatch(r"(\d+)\.\.(\d+)", found[1])
    choices = map(str, range(int(ends[1]), int(ends[2]) + 1)) if ends else found[1].split(",")
    return [one for choice in choices for one in spread(word[:found.start()] + choice + word[found.end():])]


def put(server, x, y, z, wide, block):
    said = server.run(f"fill {x} {y} {z} {x + wide - 1} {y} {z + wide - 1} {block}")
    if "filled" not in said.lower():
        raise servers.ServerError(f"{block} could not be put down: {said}")


def colors(saved):
    """The 128 x 128 colors in a saved map."""
    raw = gzip.decompress(saved.read_bytes())
    start = raw.index(b"\x07\x00\x06colors") + 9
    return raw[start + 4:start + 4 + int.from_bytes(raw[start:start + 4], "big")]


def on_map(server, blocks):
    """{block: its color on a map}, the brightness left out because it says how steep the ground is."""
    if len(blocks) > WIDTH * WIDTH:
        raise SystemExit(f"{len(blocks)} blocks don't fit on one map")
    people = players.Players(server)
    people.join(0, "Mapper", (0.5, -50, 0.5), "spectator")
    time.sleep(3)
    for number, block in enumerate(blocks):
        put(server, number % WIDTH * 4 - 64, -61, number // WIDTH * 4 - 64, 4, block)
    name = people.name(0, "Mapper")
    server.run(f"gamemode survival {name}")  # in creative the new map goes in another slot, and only a held one is drawn
    server.run(f"tp {name} 0.5 -60 0.5")
    server.run(f"item replace entity {name} weapon.mainhand with minecraft:map")
    time.sleep(1)
    people.bots[0, "Mapper"].use()
    time.sleep(12)
    server.run("save-all flush")
    time.sleep(3)
    saved = [f for f in server.folder.rglob("*.dat") if re.fullmatch(r"(map_)?\d+\.dat", f.name) and "map" in str(f.relative_to(server.folder))]
    if len(saved) != 1:
        raise servers.ServerError(f"{len(saved)} saved maps: {saved}")
    dots = colors(saved[0])
    return {block: dots[(number // WIDTH * 4 + 2) * 128 + number % WIDTH * 4 + 1] // 4 for number, block in enumerate(blocks)}


def of_jumps(server, blocks):
    """{block: a slime's speed upwards when it jumps off it}."""
    server.run("tick freeze")
    for number, block in enumerate(blocks):
        x, z = number % 8 * 8 - 32, number // 8 * 8 + 80
        server.run(f"fill {x} -61 {z} {x + 6} -58 {z + 6} minecraft:glass hollow")
        put(server, x, -61, z, 7, block)
        server.run(f"summon slime {x + 3.5} -60 {z + 3.5} {{Size:0,Silent:1b,Tags:[\"on{number}\"]}}")
    found = {}
    for _ in range(JUMPS):
        server.run("tick step 1")
        time.sleep(0.08)
        left = [number for number in range(len(blocks)) if number not in found]
        for number, said in zip(left, [server.run(f"data get entity @e[tag=on{number},limit=1] Motion[1] 10000") for number in left]):
            if (speed := re.search(r"(-?\d+)\s*$", said)) and int(speed[1]) > 100:
                found[number] = int(speed[1])
        if len(found) == len(blocks):
            break
    server.run("tick unfreeze")
    return {block: found.get(number, "never jumped") for number, block in enumerate(blocks)}


def play(server, shown, jumped):
    with server as server:
        for _ in range(60):
            if "Unknown" not in server.run("list"):
                break
            time.sleep(1)
        for rule in ("spawn_mobs false", "random_tick_speed 0", "advance_time false"):
            server.run(f"gamerule {rule}")
        server.run("time set noon")
        for x in (-64, 0):
            server.run(f"forceload add {x} -64 {x + 63} 160")
        time.sleep(2)
        return (on_map(server, shown) if shown else {}), (of_jumps(server, jumped) if jumped else {})


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--setup", required=True, type=Path)
    ask.add_argument("--engine", type=Path, help="without it only the original in Java is played")
    ask.add_argument("--out", required=True, type=Path)
    ask.add_argument("--threads", default="off")
    ask.add_argument("--map", action="append", default=[])
    ask.add_argument("--jump", action="append", default=[])
    args = ask.parse_args()
    # Plain blocks come along, so that a game that says the same of everything is noticed
    shown = [b for word in [*args.map, "minecraft:stone", "minecraft:oak_log[axis={x,y}]"] for b in spread(word)] if args.map else []
    jumped = [b for word in [*args.jump, "minecraft:stone", "minecraft:honey_block"] for b in spread(word)] if args.jump else []
    setup, out = tomllib.loads(args.setup.read_text()), args.out.resolve()
    flat = {"properties": {"level-type": "minecraft:flat", "level-seed": "1", "generate-structures": "false"}, "files": {}}
    both = {"Java": servers.JavaServer(out / "java", setup["java"] | flat)}
    if args.engine:
        both["here"] = servers.HorizonServer(out / "horizon", setup["horizon"] | flat | {"mods": [], "threads": args.threads, "engine_path": str(args.engine.resolve())})
    with ThreadPoolExecutor(2) as pool:
        said = dict(zip(both, pool.map(lambda server: play(server, shown, jumped), both.values())))
    if len({*said["Java"][0].values()}) == 1 or len({*said["Java"][1].values()}) == 1 or "never jumped" in said["Java"][1].values():
        print("NOT TESTED: Java said the same of every block, so nothing was measured:", said["Java"])
        return 2
    if not args.engine:
        print(said)
        return 0
    wrong = 0
    for what, java, here in (("color on a map", said["Java"][0], said["here"][0]), ("speed of a jump", said["Java"][1], said["here"][1])):
        for block in java:
            if java[block] != here[block]:
                wrong += 1
                print(f"DIFFERENT  {what} of {block}: Java {java[block]}, here {here[block]}")
        print(f"{what}: {len(java)} blocks compared")
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
