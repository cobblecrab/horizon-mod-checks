#!/usr/bin/env python3
"""Does /witsop still know how high a new village reaches when somebody is teleported there right after the question?

    coming.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--threads regions]

In Java a teleported player is there in the same tick, so the village the question made stays as it was made: a spot high
above the houses still counts. Except where somebody was close by before: that village was saved then, and the question
already read it back, without the extra height. The last two villages lie side by side for that.
The answers under JAVA were played with the original on Minecraft 26.1.2, seed 424242. SETUP.toml is the twin run's.
About a minute.
"""
import argparse
import re
import sys
import time
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/twin"))
import players  # noqa: E402
import servers  # noqa: E402

SEED = "424242"
# Where the village starts and a height above its houses: does Java name it at once, and again 5 seconds after the teleport?
JAVA = {
    (-5672, 96, -6792): (True, True),
    (-7304, 104, -7048): (True, True),
    (-6328, 96, -3576): (True, True),
    (-6728, 124, -2024): (True, True),
    (-6120, 107, -1272): (True, True),
    (-6840, 96, -952): (True, True),
    (-6504, 98, -488): (True, True),
    (-5832, 113, 4920): (True, True),
    (-5736, 96, 4712): (False, False),
}


def play(server):
    out = {}
    with server as server:
        for _ in range(60):
            if "Unknown" not in server.run("list"):
                break
            time.sleep(1)
        people = players.Players(server)
        people.join(0, "Watcher", (30000.5, 150, 30000.5), "spectator")
        people.join(0, "Rover", (-30000.5, 150, 30000.5), "spectator")
        time.sleep(4)
        rover = people.name(0, "Rover")
        for x, y, z in JAVA:
            def named():
                return "village" in server.run(f"witsop minecraft:overworld {x} {y} {z}")
            before = named()
            server.run(f"tp {rover} {x}.5 {y + 20} {z}.5")
            time.sleep(5)
            out[x, y, z] = before, named()
            server.run(f"tp {rover} -30000.5 150 30000.5")
            time.sleep(1.5)
    return out


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--setup", required=True, type=Path)
    ask.add_argument("--engine", type=Path, help="without it the original in Java is played")
    ask.add_argument("--out", required=True, type=Path)
    ask.add_argument("--threads", default="off")
    args = ask.parse_args()
    setup = tomllib.loads(args.setup.read_text())
    world = {"properties": {"level-type": "minecraft:normal", "level-seed": SEED, "generate-structures": "true"}, "files": {}}
    out = args.out.resolve()
    if args.engine:
        server = servers.HorizonServer(out, setup["horizon"] | world | {
            "mods": [], "threads": args.threads, "engine_path": str(args.engine.resolve())})
    else:
        server = servers.JavaServer(out, setup["java"] | world)
    found = play(server)
    for place, java in JAVA.items():
        print(f"{'same' if found[place] == java else 'DIFFERENT'}  {place}  Java {java}, here {found[place]}")
    same = sum(found[place] == java for place, java in JAVA.items())
    print(f"{same} of {len(JAVA)} the same as in Java")
    return same != len(JAVA)


if __name__ == "__main__":
    sys.exit(main())
