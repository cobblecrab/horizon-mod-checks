#!/usr/bin/env python3
"""Does a stack ever get a number that another one has already? Two players far apart, each on land with a thread of its own, get numbers for
their stacks at the same time. Then the server stops and starts again, and they get more. In both games every number has to be there once, and
the first one after the start is the next.

    numbers.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD [--out FOLDER]

SETUP.toml is the twin run's. The twin run can't say this: it stops its servers only with everything on one thread. With several, each region
has a copy of what the overworld keeps, and the game throws that copy away.
"""
import argparse
import re
import sys
import tempfile
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/twin"))
import players  # noqa: E402
import servers  # noqa: E402

WHO, EACH = ["Anna", "Bert"], 9  # stacks for each, in the hotbar

args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
args.add_argument("--setup", type=Path, required=True)
args.add_argument("--engine", required=True)
args.add_argument("--out", type=Path, help="where the servers go, or a folder that nobody asked for")
args = args.parse_args()
setup = tomllib.loads(args.setup.read_text())
channels = tomllib.loads((REPO / "tools/twin/scripts/geckolib/twin.toml").read_text())["channels"]


def numbers(server, there):
    """The numbers that new stacks of both players get, all asked for at once."""
    for who in WHO:
        for slot in range(EACH):
            server.run(f"item replace entity {there.name(0, who)} hotbar.{slot} with testmodels:wand")

    def ask(who):
        bot = there.bots[0, who]
        for slot in range(EACH):
            bot.hold(slot)
            time.sleep(.15)
            # The command comes from the player, so it runs on the thread of their land
            bot.command("testmodels item number")
            time.sleep(.15)

    with ThreadPoolExecutor(2) as pool:
        list(pool.map(ask, WHO))
    time.sleep(1)
    said = [server.run(f"data get entity {there.name(0, who)} Inventory") for who in WHO]
    return [[int(n) for n in re.findall(r'"geckolib:stack_animatable_id": (\d+)L', one)] for one in said]


def play(make):
    with make() as server:
        out = []
        for start in range(3):
            if start:
                server.stop()
                server.launch()
            there = players.Players(server, channels)
            for n, who in enumerate(WHO):
                there.join(0, who, (8.5 + 4096 * n, -60.0, 8.5), "creative")
                server.run(f"op {there.name(0, who)}")
            out.append(numbers(server, there))
            there.leave({0})
        return out


home = args.out or Path(tempfile.mkdtemp(prefix="numbers-"))
home.mkdir(parents=True, exist_ok=True)
try:
    with ThreadPoolExecutor(2) as pool:
        java = pool.submit(play, lambda: servers.JavaServer(home / "java", setup["java"]))
        ours = pool.submit(play, lambda: servers.HorizonServer(home / "horizon", setup["horizon"] | {"engine_path": args.engine, "threads": "regions"}))
        java, ours = java.result(), ours.result()
finally:
    servers.kill_all()
wrong = False
for game, starts in (("Java", java), ("here", ours)):
    last = 0
    for n, both in enumerate(starts, 1):
        right = sorted(x for one in both for x in one) == list(range(last + 1, last + 1 + len(WHO) * EACH))
        wrong |= not right
        last += len(WHO) * EACH
        print(f"{game}, start {n}: {both}", "" if right else f"WRONG, not {last - len(WHO) * EACH + 1} to {last}, each once")
sys.exit(wrong)
