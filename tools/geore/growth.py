#!/usr/bin/env python3
"""How fast do buds grow, at different growth rates? Lets 588 budding blocks of each of five ores grow for the same time in
Java and in Horizon, and compares how many steps they made with each other and with the rule (one time in five, times the
rate, on one of six sides).

    growth.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD [--threads regions] [--out FOLDER]

SETUP.toml is the twin run's.
"""
import argparse
import math
import re
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/twin"))
import servers  # noqa: E402

RATES = {"coal": 0.1, "copper": 0.5, "diamond": 1.0, "emerald": 2.5, "gold": 5.0}
STAGES = ["small_{}_bud", "medium_{}_bud", "large_{}_bud", "{}_cluster"]
EACH, SPEED, TICKS = 588, 20, 40  # a block gets SPEED random ticks in 4096 places a tick

args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
args.add_argument("--setup", type=Path, required=True)
args.add_argument("--engine", required=True)
args.add_argument("--threads", default="off")
args.add_argument("--out", type=Path, help="where the servers go, or a folder that nobody asked for")
args = args.parse_args()
setup = tomllib.loads(args.setup.read_text())
head, rest = (REPO / "mods/geore/src/common.toml").read_text().split("[Balancing.Growth]")
growth, spawn = rest.split("[Balancing.GeOreSpawnRate]")
for ore, rate in RATES.items():
    growth, found = re.subn(rf"(?m)^(\t+{ore}) = 1\.0", rf"\1 = {rate}", growth)
    assert found == 1, ore
CONFIG = f"{head}[Balancing.Growth]{growth}[Balancing.GeOreSpawnRate]{spawn}"


def steps(make):
    """How many steps the buds of each ore made."""
    with make() as server:
        for rule in ["random_tick_speed 0", "spawn_mobs false"]:
            server.run(f"gamerule {rule}")
        server.run("forceload add -48 -48 47 47")
        while "Test passed" not in server.run("execute if loaded 47 0 47") or "not loaded" in server.run(
                "execute if block -48 0 -48 stone"):
            pass
        server.freeze()
        server.run("function twin:plant")
        # The clock goes on for exactly as long as this says.
        server.run(f"gamerule random_tick_speed {SPEED * 100}")
        for _ in range(TICKS):
            server.step()
        server.run("gamerule random_tick_speed 0")
        out = {}
        for n, ore in enumerate(RATES):
            y, out[ore] = -58 + 4 * n, 0
            for size, stage in enumerate(STAGES, 1):
                answer = server.run(f"fill -44 {y - 1} -44 43 {y + 1} 22 minecraft:air replace geore:{stage.replace('{}', ore)}")
                found = re.search(r"(\d+)", answer)
                out[ore] += size * (int(found[1]) if found else 0)
        return out


def expected(rate):
    """The steps the rule gives on average: each side is a row of up to four steps."""
    tries, chance = SPEED * 100 * TICKS, rate / 5 / 6 / 4096
    mean = tries * chance
    return EACH * 6 * sum(1 - sum(math.exp(-mean) * mean ** k / math.factorial(k) for k in range(step)) for step in range(1, 5))


places = [(x, z) for x in range(-42, 42, 3) for z in range(-42, 21, 3)]
assert len(places) == EACH
# In one go: a command of its own for each takes Horizon minutes
plant = "\n".join(f"setblock {x} {-58 + 4 * n} {z} geore:budding_{ore}" for n, ore in enumerate(RATES) for x, z in places)
files = {"files": {"config/geore-common.toml": CONFIG,
                   "world/datapacks/plant/pack.mcmeta": '{"pack":{"description":"twin","min_format":1,"max_format":9999}}',
                   "world/datapacks/plant/data/twin/function/plant.mcfunction": plant}}
home = args.out or Path(tempfile.mkdtemp(prefix="growth-"))
home.mkdir(parents=True, exist_ok=True)
try:
    with ThreadPoolExecutor(2) as pool:
        java = pool.submit(steps, lambda: servers.JavaServer(home / "java", setup["java"] | files))
        ours = pool.submit(steps, lambda: servers.HorizonServer(
            home / "horizon", setup["horizon"] | files | {"engine_path": args.engine, "threads": args.threads}))
        java, ours = java.result(), ours.result()
finally:
    servers.kill_all()
wrong = False
for ore, rate in RATES.items():
    right = expected(rate)
    # The number of steps varies about as much as its square root; four times that is one chance in thousands.
    room = 4 * math.sqrt(right)
    off = [abs(n - right) > room for n in (java[ore], ours[ore])]
    wrong |= any(off)
    print(f"{ore:8} rate {rate:3}: Java {java[ore]:5}  here {ours[ore]:5}  by the rule {right:7.0f} give or take {room:.0f}", "OFF" if any(off) else "")
sys.exit(wrong)
