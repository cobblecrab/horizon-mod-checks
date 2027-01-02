#!/usr/bin/env python3
"""A server starts a movement that does at its end what its file says (B40). In Java that throws out everybody who sees the block. In ours
nothing happens: the player stays, hears nothing, and the log says why. The pack owner chose that (map, D106).

    thrown_out.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD [--out FOLDER]

SETUP.toml is the twin run's. The twin run can't play it: a player who is thrown out ends the whole run.
"""
import argparse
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

SAID = "LoopType has not been registered before being used!"

args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
args.add_argument("--setup", type=Path, required=True)
args.add_argument("--engine", required=True)
args.add_argument("--out", type=Path, help="where the servers go, or a folder that nobody asked for")
args = args.parse_args()
setup = tomllib.loads(args.setup.read_text())
script = tomllib.loads((REPO / "tools/twin/scripts/geckolib/twin.toml").read_text())


def play(make):
    """(still there, names of the messages heard, the log says it) after an ordinary order and after this one."""
    with make() as server:
        there = players.Players(server, script["channels"], messages=script["messages"])
        there.join(0, "Anna", (8.5, -60.0, 8.5), "creative")
        bot = there.bots[0, "Anna"]
        server.run("setblock 10 -60 8 testmodels:model")
        out = []
        for how in ("once", "play"):
            bot.heard.clear()
            server.run(f"execute positioned 10 -60 8 run testmodels block {how}")
            time.sleep(2)
            out.append((not bot.error, [one[1] for one in bot.heard if one[0] == "message"], SAID in server.log_text()))
        return out


home = args.out or Path(tempfile.mkdtemp(prefix="thrown-out-"))
home.mkdir(parents=True, exist_ok=True)
try:
    with ThreadPoolExecutor(2) as pool:
        java = pool.submit(play, lambda: servers.JavaServer(home / "java", setup["java"]))
        ours = pool.submit(play, lambda: servers.HorizonServer(home / "horizon", setup["horizon"] | {"engine_path": args.engine}))
        java, ours = java.result(), ours.result()
finally:
    servers.kill_all()
ordinary = (True, ["geckolib:stateless_block_entity_play_anim"], False)
wrong = java != [ordinary, (False, [], True)] or ours != [ordinary, (True, [], True)]
print(f"Java: {java}\nhere: {ours}", "WRONG" if wrong else "as it should be", sep="\n")
sys.exit(wrong)
