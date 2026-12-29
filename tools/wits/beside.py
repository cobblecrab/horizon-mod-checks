#!/usr/bin/env python3
"""Does /witsop know which new villages Java read back, because somebody was close by before?

    beside.py --setup SETUP.toml --out FOLDER [--engine HORIZON_ENGINE_WITH_THE_MOD] [--threads regions]

Java makes a village's start with the ground up to 11 chunks around it, and saves it when everybody has left. Whoever comes
to the village itself later finds it without the height kept free above it, though its ground is new. Here a player goes to a
spot some chunks east of a village nobody has asked about, then far away or straight on to the village.
At 18 chunks away, one more than Java's ground reaches, chance decides in Java too, so that isn't in the list.
The answers under JAVA were played with the original on Minecraft 26.1.2, seed 424242. Without --engine Java is played.
SETUP.toml is the twin run's. About two minutes, Java about eight.
"""
import argparse
import sys
import time
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/twin"))
import players  # noqa: E402
import servers  # noqa: E402

SEED = "424242"
# Where the village starts and a height above its houses, how many chunks away the player was before, and whether they left
# in between: does Java name it once they are there? None is chance: the same try went both ways. Ours always names it.
JAVA = {
    (-5672, 96, -6792, 10, True): False,
    (-7304, 104, -7048, 15, True): False,
    (-6328, 96, -3576, 16, True): False,
    (-6728, 124, -2024, 17, True): False,
    (-6840, 96, -952, 19, True): True,
    (-6504, 98, -488, 22, True): True,
    (-7432, 99, 344, 10, False): None,
    (-6744, 124, 1848, 17, False): None,
}


def play(server):
    out = {}
    with server as server:
        for _ in range(60):
            if "Unknown" not in server.run("list"):
                break
            time.sleep(1)
        people = players.Players(server)
        people.join(0, "Rover", (-30000.5, 150, 30000.5), "spectator")
        time.sleep(4)
        rover = people.name(0, "Rover")

        def go(x, z):
            server.run(f"tp {rover} {x}.5 150 {z}.5")
            edges = [(x + dx, z + dz) for dx in (-64, 64) for dz in (-64, 64)]
            until = time.time() + 60
            while time.time() < until and not all(
                    "passed" in server.run(f"execute if loaded {a} 0 {b}") for a, b in edges):
                time.sleep(0.2)
            time.sleep(1.5)

        for x, y, z, away, left in JAVA:
            go(x + 16 * away, z)
            if left:
                server.run(f"tp {rover} -30000.5 150 30000.5")
                time.sleep(4)
            go(x, z)
            found = "village" in server.run(f"witsop minecraft:overworld {x} {y} {z}")
            out[x, y, z, away, left] = found
            java, way = JAVA[x, y, z, away, left], "left in between" if left else "went straight on"
            print(f"{'same' if found == java or java is None else 'DIFFERENT'}  {x} {y} {z}, first {away} chunks away, {way}: "
                  f"Java {'either' if java is None else java}, here {found}", flush=True)
            server.run(f"tp {rover} -30000.5 150 30000.5")
            time.sleep(2)
    return out


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--setup", required=True, type=Path)
    ask.add_argument("--engine", type=Path)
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
    same = sum(java in (None, found[case]) for case, java in JAVA.items())
    print(f"{same} of {len(JAVA)} the same as in Java")
    return same != len(JAVA)


if __name__ == "__main__":
    sys.exit(main())
