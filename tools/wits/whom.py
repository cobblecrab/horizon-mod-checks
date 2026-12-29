#!/usr/bin/env python3
"""Does /wits find the player it is asked about, when that player is far away in a region of their own?

    whom.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER

One player stands at the start of the world and one in a mineshaft far away. The console asks about the
one, the other and both, and stores what comes back. Java is asked the same, then Horizon with regions on. About a minute.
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

FAR = (6000, 6000)
QUESTIONS = [
    "execute as {near} run wits",
    "execute as {far} run wits",
    "execute as @a run wits",
    "execute as {far} at @s run wits",
    "execute at {far} run witsop minecraft:overworld ~ ~ ~",
    "execute at {far} as {near} run witsop minecraft:overworld ~ ~ ~",
    "execute store result score near asked as {near} run wits",
    "execute store result score far asked as {far} run wits",
    "execute store result score place asked at {far} run witsop minecraft:overworld ~ ~ ~",
    "execute as {far} if entity @s run wits",
    "execute if entity {far} as {far} run wits",
    "execute as Nobody run wits",
    # The game's own commands with the same words, to see whose limit it is.
    "execute at {far} as {near} run effect give @s minecraft:speed 1",
    "execute if entity {far} as {far} run effect give @s minecraft:speed 1",
]
# With regions on, Horizon itself finds nobody when a command names players of two regions, and that may differ (B14 of PORT.md).
# So these count as the same for as long as the game's own command with the same words fails there too.
OWN = "effect give @s minecraft:speed 1"
HORIZONS = {
    "execute at {far} as {near} run witsop minecraft:overworld ~ ~ ~": f"execute at {{far}} as {{near}} run {OWN}",
    "execute if entity {far} as {far} run wits": f"execute if entity {{far}} as {{far}} run {OWN}",
}


def play(server):
    """What each question gave, in the words of this game."""
    said = []
    with server as server:
        people = players.Players(server)
        for _ in range(60):
            if "Unknown" not in server.run("list"):
                break
            time.sleep(1)
        server.run("scoreboard objectives add asked dummy")
        found = server.run(f"execute positioned {FAR[0]} 64 {FAR[1]} run locate structure minecraft:mineshaft")
        x, z = (int(n) for n in re.search(r"\[(-?\d+), ~, (-?\d+)\]", found).groups())
        people.join(0, "Watcher", (8.5, 102, 8.5), "spectator")
        people.join(1, "Rover", (x + 0.5, 0, z + 0.5), "spectator")
        time.sleep(3)
        for y in range(40, -40, -4):
            if "no structures" not in server.run(f"witsop minecraft:overworld {x} {y} {z}"):
                break
        near, far = people.name(0, "Watcher"), people.name(1, "Rover")
        server.run(f"tp {far} {x + 0.5} {y} {z + 0.5}")
        time.sleep(3)
        said.append(("where", f"{x} {y} {z}"))
        for question in QUESTIONS:
            said.append((question, server.run(question.format(near=near, far=far)).strip()))
        for name in "near", "far", "place":
            said.append((f"stored for {name}", server.run(f"scoreboard players get {name} asked").strip()))
    return said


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
    # Two regions answer in either order, so only the letters count
    wrong = 0
    differ = {question for (question, java_said), (_, our_said) in zip(theirs, ours)
              if sorted("".join(java_said.split())) != sorted("".join(our_said.split()))}
    for (question, java_said), (_, our_said) in zip(theirs, ours):
        horizons = question in HORIZONS.values() or HORIZONS.get(question) in differ
        wrong += question in differ and not horizons
        print(f"{'same     ' if question not in differ else 'HORIZON  ' if horizons else 'DIFFERENT'} {question}\n    Java    {java_said}"
              + (f"\n    Horizon {our_said}" if question in differ else ""))
    print(f"{len(theirs) - wrong} of {len(theirs)} the same, or different in Horizon's own command too")
    return bool(wrong)


if __name__ == "__main__":
    sys.exit(main())
