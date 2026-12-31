#!/usr/bin/env python3
"""Plays what a robot player of the usual twin run can't do: clicks on a chosen spot of a block's side, the left button on that spot, and
the buttons of the original's two windows, whose messages carry a window's number that ours don't need. Both games, side by side.

    clicks.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--part 1/4] [--only NAME]

SETUP.toml is the twin run's. The situations are written by twin.py --clicks. Ends with 0 when all are the same as in Java, 1 when one differs.
"""
import argparse
import json
import math
import struct
import subprocess
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "tools/twin"), str(REPO / "tools/workshop")]
import players  # noqa: E402
import twin  # noqa: E402
from bot import string, varint  # noqa: E402

usual = players.Players.act
NAMES = ("aim", "hit", "recipe", "mode", "slot", "apply")
# What ours calls the applicator's three messages: one, with a number in front
OURS = {"mode": 0, "slot": 1, "apply": 2}
JAVA = {"mode": "camo_applicator_set_mode", "slot": "camo_applicator_set_slot", "apply": "camo_applicator_configure_modifier", "recipe": "select_framing_saw_recipe"}


def message(bot, action, values):
    """What the original's window sends, and what ours does."""
    java = bot.brand != "horizon"
    if java:
        signed = [value & 0xffffffff for value in values]  # as Minecraft packs a number below zero
        data = varint(bot.menu) + (varint(signed[0]) + bytes([values[1]]) if action == "apply" else varint(signed[0]))
        bot.send("custom_payload", string("framedblocks:" + JAVA[action]) + data)
    elif action == "recipe":
        bot.send("custom_payload", string("framedblocks:select_framing_saw_recipe") + struct.pack(">i", values[0]))
    else:
        data = struct.pack(">i", values[0]) + (bytes([values[1]]) if action == "apply" else b"")
        bot.send("custom_payload", string("framedblocks:camo_applicator") + varint(OURS[action]) + data)


def act(self, slot, step, labels, middle):
    label, action, args = players.parse(step, labels)
    spot = action == "use_on" and len(args) == 8
    if action not in NAMES and not spot:
        return usual(self, slot, step, labels, middle)
    bot = self.bots[slot, label]
    if not bot.open:
        return None
    corner = [math.floor(m) for m in middle]
    if spot or action == "hit":
        x, y, z = (a + int(b) for a, b in zip(corner, args))
        if action == "hit":
            bot.dig(x, y, z, int(args[3]))
        else:
            bot.sequence += 1
            place = (x & 0x3ffffff) << 38 | (z & 0x3ffffff) << 12 | y & 0xfff
            bot.send("use_item_on", varint(int(args[4])) + struct.pack(">Q", place) + varint(int(args[3])) + struct.pack(">3f", *map(float, args[5:])) + b"\0\0" + varint(bot.sequence))
    elif action == "aim":
        eye = bot.position[0], bot.position[1] + (1.27 if getattr(bot, "low", False) else 1.62), bot.position[2]
        x, y, z = (a + float(b) - c for a, b, c in zip(corner, args, eye))
        bot.look(math.degrees(math.atan2(-x, z)), -math.degrees(math.atan2(y, math.hypot(x, z))))
    else:
        message(bot, action, [int(value) for value in args])
    self.settle([bot])
    return None


def sneaking(self, on, usual=players.Bot.sneak):
    self.low = on
    usual(self, on)


def ready():
    """Teaches the robot players all this."""
    players.ACTIONS |= set(NAMES)
    players.Players.act = act
    players.Bot.sneak = sneaking


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--setup", type=Path, required=True)
    args.add_argument("--engine", required=True)
    args.add_argument("--out", type=Path, required=True)
    args.add_argument("--part", default="1/1", help="which part of the worlds, such as 2/4")
    args.add_argument("--only", action="append", default=[])
    args = args.parse_args()
    ready()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    made = out / "clicks.toml"
    made.write_text(subprocess.run([sys.executable, REPO / "tools/framedblocks/twin.py", "--clicks"], check=True, capture_output=True, text=True).stdout)
    script, setup = twin.load_script(made), tomllib.loads(args.setup.read_text())
    script["running"] = False
    part, of = map(int, args.part.split("/"))
    keep = [name for n, name in enumerate(script["worlds"]) if n % of == part - 1]
    script["case"] = [case for case in script["case"] if case["world"] in keep]
    setup["horizon"] |= {"with_mods": args.engine, "threads": "off"}
    results = twin.run(script, setup, out, args.only, 2)
    (out / "result.json").write_text(json.dumps(results, indent=1))
    print(twin.report(results))
    words = {result["verdict"] for result in results}
    return 1 if "different" in words else 2 if words - {"same", "same end"} else 0


if __name__ == "__main__":
    sys.exit(main())
