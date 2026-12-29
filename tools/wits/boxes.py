#!/usr/bin/env python3
"""How high and low does /witsop find a structure, in Java and in ours, while its ground is new and after it was read back?

    boxes.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--structure NAME ...]

A structure's box can change when its chunk is saved and loaded again: a village loses the height kept free above its houses,
and a shipwreck only then moves from y 90 to where it lies. The clock has to run for that. SETUP.toml is the twin run's.
"""
import argparse
import itertools
import re
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "tools/twin"), str(REPO / "tools/geore")]
import geodes  # noqa: E402
import servers  # noqa: E402

STRUCTURES = ["village_plains", "village_desert", "pillager_outpost", "shipwreck", "ocean_ruin_cold", "buried_treasure",
              "desert_pyramid", "jungle_pyramid", "swamp_hut", "igloo", "trail_ruins", "ruined_portal", "mineshaft",
              "trial_chambers", "monument", "nether_fossil", "fortress", "bastion_remnant", "end_city"]
FROM = [(0, 0), (6000, -6000)]
STEP = 3
# Minecraft 26.4.1 itself puts these two elsewhere with this seed: (Java, here). Anything else there is ours.
MOVED = {**{("desert_pyramid", moment): ("y 65 to 77", "y 62 to 74") for moment in ("left alone", "loaded again")},
         **{("ruined_portal", moment): ("not found", "y 71 to 77") for moment in ("new and loaded", "left alone", "loaded again")}}


def home(name):
    return {"nether_fossil": "the_nether", "fortress": "the_nether", "bastion_remnant": "the_nether",
            "end_city": "the_end"}.get(name, "overworld")


def ready(server):
    for _ in range(60):
        if "Unknown" not in server.run("list"):
            return
        time.sleep(1)


def find(horizon, names):
    """The nearest two of each structure and a place over the middle of its first piece: {(name, n): (x, z)}."""
    corners = {}
    with horizon as server:
        ready(server)
        for name, (n, (x, z)) in itertools.product(names, enumerate(FROM)):
            said = server.run(f"execute in minecraft:{home(name)} positioned {x} 64 {z} run locate structure minecraft:{name}")
            if at := re.search(r"\[(-?\d+), ~, (-?\d+)\]", said):
                corners[name, n] = int(at[1]) >> 4, int(at[2]) >> 4
            else:
                print(f"  no {name} near {x} {z}: {said}")
        for (name, _), (cx, cz) in corners.items():
            server.run(f"execute in minecraft:{home(name)} run forceload add {cx * 16} {cz * 16}")
        for (name, _), (cx, cz) in corners.items():
            for _ in range(240):
                if "passed" in server.run(f"execute in minecraft:{home(name)} if loaded {cx * 16} 0 {cz * 16}"):
                    break
                time.sleep(0.5)
        server.run("save-all flush")
        time.sleep(3)
    places = {}
    for (name, n), (cx, cz) in corners.items():
        files = [f for f in horizon.folder.glob(f"world/**/region/r.{cx >> 5}.{cz >> 5}.mca")
                 if home(name) in str(f) or home(name) == "overworld" and "the_" not in str(f)]
        for data in itertools.chain.from_iterable(map(geodes.chunks, files)):
            if f"minecraft:{name}".encode() not in data:
                continue
            chunk = geodes.nbt(data)
            start = chunk.get("structures", {}).get("starts", {}).get(f"minecraft:{name}")
            if (chunk["xPos"], chunk["zPos"]) == (cx, cz) and start and start.get("Children"):
                x0, _, z0, x1, _, z1 = start["Children"][0]["BB"]
                places[name, n] = (x0 + x1) // 2, (z0 + z1) // 2
    return places


def play(server, places):
    """Where each structure is found, at every moment: {(name, moment): [heights]}."""
    out = {}

    def look(moment, which):
        asked = {(name, y): f"witsop minecraft:{home(name)} {x} {y} {z}" for (name, n), (x, z) in places.items() if n in which for y in range(-64, 260, STEP)}
        answers = server.ask(asked.values())  # hundreds at once: Horizon's console alone answers one a tick
        for (name, y), command in asked.items():
            said, found = answers[command], out.setdefault((name, moment), [])
            if f"minecraft:{name}" in said:
                found.append(y)
            elif "structures at" not in said and "Structure(s) at" not in said:
                found.append(said)

    def load(which, how):
        for (name, n), (x, z) in places.items():
            if n in which:
                server.run(f"execute in minecraft:{home(name)} run forceload {how} {x - 16} {z - 16} {x + 16} {z + 16}")
                while how == "add" and not all("passed" in server.run(
                        f"execute in minecraft:{home(name)} if loaded {x + dx} 0 {z + dz}") for dx in (-16, 16) for dz in (-16, 16)):
                    time.sleep(0.5)

    with server:
        ready(server)
        for (name, n), (x, z) in places.items():
            if n == 0:
                server.run(f"execute in minecraft:{home(name)} positioned {x} 64 {z} run locate structure minecraft:{name}")
        time.sleep(3)
        look("located, nobody there yet", {0})
        server.stop()
        server.launch()
        ready(server)
        look("located, after a restart", {0})
        load({0, 1}, "add")
        look("located, then loaded", {0})
        look("new and loaded", {1})
        load({0, 1}, "remove")
        time.sleep(40)
        look("left alone (located before)", {0})
        look("left alone", {1})
        load({1}, "add")
        look("loaded again", {1})
    return out


def shown(heights):
    odd = [h for h in heights if isinstance(h, str)]
    return odd[0] if odd else f"y {heights[0]} to {heights[-1]}" if heights else "not found"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--setup", type=Path, required=True)
    parser.add_argument("--engine", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--seed", default="424242")
    parser.add_argument("--structure", action="append")
    args = parser.parse_args()
    setup = tomllib.loads(args.setup.read_text())
    same = {"properties": {"level-type": "minecraft:normal", "level-seed": args.seed, "generate-structures": "true"}, "files": {}}
    java, horizon = {**setup["java"], **same}, {**setup["horizon"], **same, "engine_path": args.engine, "mods": []}
    args.out.mkdir(parents=True)
    places = find(servers.HorizonServer(args.out / "find", horizon), args.structure or STRUCTURES)
    with ThreadPoolExecutor(2) as pool:
        ours = pool.submit(play, servers.HorizonServer(args.out / "horizon", horizon), places)
        theirs = play(servers.JavaServer(args.out / "java", java), places)
        ours = ours.result()
    wrong = 0
    for (name, moment), there in sorted(theirs.items()):
        here = ours[name, moment]
        moved = args.seed == "424242" and MOVED.get((name, moment)) == (shown(there), shown(here))
        wrong += there != here and not moved
        print(f"{'same     ' if there == here else 'moved    ' if moved else 'DIFFERENT'} {name:18} {moment:28} Java {shown(there):16} here {shown(here)}")
    print(f"{wrong} of {len(theirs)} differ, besides what the newer Minecraft itself moved")
    return wrong > 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    finally:
        servers.kill_all()
