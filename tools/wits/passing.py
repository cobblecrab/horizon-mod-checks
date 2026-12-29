#!/usr/bin/env python3
"""Does /witsop still know how high a new village reaches when its ground passes from one region to another?

    passing.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--threads regions]

A village loses the height kept free above it once its ground was saved and read back. In Java that takes nobody being near.
With regions on Horizon also writes ground down when it goes from the server to a region, or back. Here ground is kept in
memory by /forceload while a player comes, walks about and leaves, and a second time by players only. About a minute.
SETUP.toml is the twin run's.
"""
import argparse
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

FROM = [(6000, -6000), (-6000, 6000)]


def play(server):
    """The heights the village is found at, at every moment."""
    out = {}
    with server as server:
        for _ in range(60):
            if "Unknown" not in server.run("list"):
                break
            time.sleep(1)
        people = players.Players(server)
        people.join(0, "Watcher", (8.5, 150, 8.5), "spectator")

        def village(n):
            x, z = FROM[n]
            said = server.run(f"execute positioned {x} 64 {z} run locate structure minecraft:village_plains")
            return tuple(int(at) for at in re.search(r"\[(-?\d+), ~, (-?\d+)\]", said).groups())

        def look(moment, place):
            x, z = place
            found = [y for y in range(40, 180, 2)
                     if "village" in server.run(f"witsop minecraft:overworld {x + 2} {y} {z + 2}")]
            out[moment] = f"y {found[0]} to {found[-1]}" if found else "not found"

        def wait(place):
            while "passed" not in server.run(f"execute if loaded {place[0]} 0 {place[1]}"):
                time.sleep(0.5)

        near = village(0)
        server.run(f"forceload add {near[0]} {near[1]}")
        wait(near)
        time.sleep(1)
        look("kept in memory, nobody there", near)
        people.join(1, "Rover", (near[0] + 0.5, 150, near[1] + 0.5), "spectator")
        time.sleep(5)
        look("a player came", near)
        rover = people.name(1, "Rover")
        server.run(f"tp {rover} {near[0] + 120} 150 {near[1]}")
        time.sleep(5)
        look("they walked off a little", near)
        server.run(f"tp {rover} -9000 150 -9000")
        time.sleep(12)
        look("they left", near)

        far = village(1)
        server.run(f"tp {rover} {far[0]} 150 {far[1]}")
        time.sleep(6)
        look("new ground with a player on it", far)
        server.run(f"tp {people.name(0, 'Watcher')} {far[0] + 60} 150 {far[1]}")
        time.sleep(5)
        look("a second player came", far)
        server.run(f"tp {rover} 0 150 0")
        time.sleep(5)
        look("the first player left", far)
    return out


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--setup", type=Path, required=True)
    args.add_argument("--engine", required=True)
    args.add_argument("--threads", default="regions")
    args.add_argument("--out", type=Path, required=True)
    args = args.parse_args()
    setup = tomllib.loads(args.setup.read_text())
    world = {"properties": {"level-type": "minecraft:normal", "level-seed": "424242", "generate-structures": "true"}, "files": {}}
    java = setup["java"] | world
    horizon = setup["horizon"] | world | {"mods": [], "threads": args.threads, "engine_path": args.engine}
    with ThreadPoolExecutor() as pool:
        ours = pool.submit(play, servers.HorizonServer(args.out / "horizon", horizon))
        theirs = play(servers.JavaServer(args.out / "java", java))
        ours = ours.result()
    for moment, there in theirs.items():
        print(f"{'same     ' if there == ours[moment] else 'DIFFERENT'} {moment:32} Java {there:18} here {ours[moment]}")
    return theirs != ours


if __name__ == "__main__":
    sys.exit(main())
