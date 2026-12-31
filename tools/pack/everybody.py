#!/usr/bin/env python3
"""The mods' own situations, played with the whole pack in (map, D206, step 4).

    python3 tools/pack/everybody.py ENGINE --setups DIR --files FILE... --new MOD...    # after a mod joined or changed
    python3 tools/pack/everybody.py ENGINE --setups DIR --files FILE... --whole         # everything of everybody, before a big evening of play
    python3 tools/pack/everybody.py --whole --there                                     # the same on GitHub's computers, in half the time. See apart.py
    options: --plan (only say what would be played), --just MOD "situation"..., --at-once 3, --out DIR

ENGINE is the pack's own engine (docs/how-to/whole-pack.md says how it's built), FILES are the mods in it, and DIR has one <mod>.toml for each mod of
ours, as tools/twin/setup.py writes it.

What it plays: everything of the new mod and of every mod that it meets at a spot where one can take something from the other (spots.py). Of all
others a small part, another part each time, so that over many mods everything gets its turn.

Java isn't played again: each situation already says what the original does. Where ours differs on purpose, it must give exactly the answer that
is written down for ours. **LOOK** at whatever is left: play it with `--just` in an engine without the new mod. The same answer there? Then the new
mod didn't do it. Not the same? That's a clash: tools/pack/halve.py says with whom.
"""

import argparse
import collections
import copy
import hashlib
import json
import random
import re
import shutil
import socket
import sys
import threading
import time
import tomllib
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor, as_completed
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SCRIPTS = REPO / "tools/twin/scripts"
sys.path[:0] = [str(REPO / "tools/twin"), str(Path(__file__).parent)]
import spots  # noqa: E402

SMALL = 8  # situations of a mod that shares nothing with the new one
ALLOWED = ("on_purpose", "cannot_tell", "order_may_differ")


def plan(mods, new, ours, whole=False):
    """{mod: 'all' or 'some'}: how much of each mod of ours is played, the new ones first."""
    if whole:
        return dict.fromkeys(ours, "all")
    met = set()
    for spot in spots.spots(mods):
        if not spot["quiet"] and set(new) & set(spot["mods"]):
            met |= set(spot["mods"])
    first = [mod for mod in ours if mod in new]
    return {mod: "all" if mod in new or mod in met else "some" for mod in [*first, *(mod for mod in ours if mod not in new)]}


def some(cases, turn):
    """A few situations of one mod: of its busiest world, because each world costs a start. `turn` picks others each time."""
    easy = [case for case in cases if not case.get("alone")]
    if not easy:
        return cases[:1]
    worlds = [case["world"] for case in easy]
    world = max(sorted(set(worlds)), key=worlds.count)
    easy = [case for case in easy if case["world"] == world]
    if len(easy) <= SMALL:
        return easy
    start = int(hashlib.sha256(turn.encode()).hexdigest(), 16) % len(easy)
    step = len(easy) / SMALL
    return [easy[at] for at in sorted({int(start + step * i) % len(easy) for i in range(SMALL)})]


def texts(answer):
    if isinstance(answer, str):
        yield answer
    elif isinstance(answer, (dict, list)):
        for one in answer.values() if isinstance(answer, dict) else answer:
            yield from texts(one)


def as_written(case, answer):
    """The written answers of ours that this one doesn't give. A name of a player and a number that changes match anything."""
    said, missing = list(texts(answer)), []
    for one in case.get("on_purpose", []):
        if isinstance(one.get("port"), str):
            pattern = re.compile(".*?".join(re.escape(part) for part in re.split(r"@@.*?@@|#", one["port"])), re.S)
            if not any(pattern.search(text) for text in said):
                missing.append(f"{one['watch']}: ours should say {one['port'][:200]}")
    return missing


def judge(case, answer, script):
    """None when it's as it should be, or what to look at."""
    import twin
    if not answer or "error" in answer:
        if case.get("stops") or script["worlds"][case["world"]].get("stops_because"):
            return None  # a world that has to stop
        return "ERROR " + (answer or {}).get("error", "not played")[-300:]
    bare = {key: value for key, value in copy.deepcopy(case).items() if key not in ALLOWED} | {"plain": False}
    runs = {"java": [answer, answer], "port": answer, "java_plain": None, "port_plain": None}
    try:
        found = twin.judge(bare, runs, script.get("ignore", []), script.get("tolerance", 0.0), False, {}, script.get("mod"))
    except Exception as error:  # noqa: BLE001  one odd situation must not cost the others
        return f"couldn't be judged: {error!r}"[:300]
    if found["verdict"] == "same":
        return None
    why = str(found.get("why"))
    if "didn't stop with" in why:
        return None  # only the original breaks there
    if case.get("on_purpose"):
        return "; ".join(as_written(case, answer)) or None
    return None if any(key in case for key in ALLOWED) else why[:400]


# --- Many mods in one server ------------------------------------------------------------------------------------------
# The whole pack takes 17 seconds to start, and a mod by itself wants up to 13 worlds. So worlds of different mods that ask for the same go in one
# server: 177 starts become about 20. Whatever isn't as it should be there is played again as its own mod always plays it, and only that counts.

HANDS = 24  # situations in which a player does something at the same moment
WHOLE = "!files ", "!gone ", "!reload"  # what isn't one situation's own
# These too, but only for a moment: two who both ban the same address in one go, and the second one's command does nothing.
TURNS = "ban", "ban-ip", "pardon", "pardon-ip", "time", "weather", "difficulty", "gamerule", "whitelist", "op", "deop", "defaultgamemode", "setworldspawn"
MOST = 60  # situations in one server: each brings its own players
LONG = 60  # seconds that a situation only waits, by the clock. Several of those at once slow each other down, and then nobody has an answer in time


def alike(one, two):
    """Whether two worlds want nothing that the other can't have."""
    return all(two.get(key, value) == value for key, value in one.items())


def waits(case):
    return sum(float(seconds) for seconds in re.findall(r'"!wait ([0-9.]+)', json.dumps(case)))


def shared_worlds(work):
    """`work`: {mod: (its script, its situations)}. [{properties, files, packs, dimensions, more, parts: [(mod, world, situations)]}], one for each server."""
    asked, bins, slow = [], [], []
    for mod, (script, cases) in work.items():
        for case in cases:
            if not case.get("alone") and waits(case) >= LONG:  # a server for itself, played as its own mod does it
                slow.append({"slow": case["name"], "parts": [(mod, case["world"], [case])]})
        cases = [case for case in cases if case.get("alone") or waits(case) < LONG]
        for name in dict.fromkeys(case["world"] for case in cases):
            asked.append((mod, script, script["worlds"][name], [case for case in cases if case["world"] == name]))
    for mod, script, world, cases in sorted(asked, key=lambda one: -len(one[3])):
        properties, files, packs = world.get("properties", {}), world.get("files", {}).get("horizon", {}), world.get("packs", {})
        dimensions = {json.dumps(one, sort_keys=True): one for one in world.get("dimensions", [])}
        # Land is different at another spot, and a world that has to stop takes the others along.
        own = properties.get("level-type") or properties.get("generator-settings") or world.get("stops_because") or script.get("hotbar_first")
        for one in bins:
            mods = {part[0] for part in one["parts"]}
            if (not own and not one["own"] and one["properties"] == properties and mod not in mods and sum(len(part[2]) for part in one["parts"]) + len(cases) <= MOST
                    and alike(files, one["files"]) and alike(packs, one["packs"]) and alike(script.get("files", {}), one["more"])
                    and not any(other in path for path in files for other in mods) and not any(mod in path for path in one["files"])):
                break
        else:
            one = {"properties": properties, "files": {}, "packs": {}, "dimensions": {}, "more": {}, "parts": [], "own": bool(own), "world": world}
            bins.append(one)
        one["files"] |= files
        one["packs"] |= packs
        one["dimensions"] |= dimensions
        one["more"] |= script.get("files", {})
        one["parts"].append((mod, world["name"], cases))
    return bins + slow


def one_script(one, name, scripts):
    """The script of one server, as if one mod had written it. {the name of a situation in it: (mod, situation)} beside it."""
    owners, cases = {}, []
    for mod, _, some_cases in one["parts"]:
        for case in some_cases:
            case = {**copy.deepcopy(case), "name": f"{mod}: {case['name']}", "world": name}
            owners[case["name"]] = mod
            cases.append(case)
    if len(one["parts"]) > 1:  # alone it keeps its own ground
        for slot, case in enumerate(sorted(cases, key=lambda case: bool(case.get("alone")))):
            case["slot"] = slot
    used = [scripts[mod] for mod, *_ in one["parts"]]
    script = {key: [row for each in used for row in each.get(key, [])] for key in ("channels", "mask")}
    script |= {"messages": {key: value for each in used for key, value in each.get("messages", {}).items()}, "files": one["more"], "running": False, "case": cases}
    for key in ("hotbar_first", "own_data"):
        if found := [each[key] for each in used if key in each]:
            script[key] = found[0]
    # What a mod adds to items is read as that mod wrote it down, and never in the items of another mod (58 situations at once ended with a TypeError).
    script["own_data_of"] = {case["slot"]: scripts[owners[case["name"]]].get("own_data") for case in cases}
    world = {**one["world"], "name": name, "properties": one["properties"], "files": {"horizon": one["files"]}, "packs": one["packs"]}
    if one["dimensions"]:
        world["dimensions"] = list(one["dimensions"].values())
    return script | {"worlds": {name: world}}, owners


def ticks_that_count(cases):
    """The ticks in which somebody does something or something is read. Of all ticks that is one in five."""
    return {tick for case in cases for tick in (*case.get("read", range(1, case["ticks"] + 1)), *(step["at"] for step in case.get("step", [])), case["ticks"])}


def needs_a_turn(command):
    """Whether it changes something for the whole server, so that no other situation may do the same at that moment."""
    return command.startswith(WHOLE) or command.lstrip("/").split(" ", 1)[0] in TURNS


def quiet_port():
    """A port that no program gets by chance. The computer hands out those from 32768 to whoever connects somewhere, and the pack takes 20
    seconds to start: in between one of all our lines took a server's port, three times in one evening."""
    while True:
        with socket.socket() as one:
            try:
                one.bind(("", port := random.randrange(12000, 32000)))
                return port
            except OSError:
                continue


def all_at_once():
    """twin.py's own player, but all situations side by side also ask, act and join at the same moment. Horizon answers one command a tick on each
    line, so 60 lists one after another take 3 seconds, and 60 lines at once a moment. A player who does something waits a while for the game,
    and 20 of them can wait together. Each situation has its own ground and its own order inside, so which one goes first changes nothing."""
    import twin
    from rcon import Lines

    class Bots(dict):
        """Each player reads items as its own mod says."""
        own_data_of = {}

        def __setitem__(self, who, bot):
            bot.own_data = self.own_data_of.get(who[0], bot.own_data)
            super().__setitem__(who, bot)

    class Everybody(twin.Player):
        def __init__(self, *args):
            super().__init__(*args)
            self.waiting, self.busy, self.own = [], [], threading.local()
            self.hands, self.door = ThreadPoolExecutor(HANDS), threading.Lock()
            self.server.run = self.run_on_own_line(self.server.run)
            self.needed = self.wanted = None
            self.one_step, self.server.step = self.server.step, self.step

        def run_on_own_line(self, run):
            """Whoever works beside the others has a line of its own to the game."""
            def own(command):
                if not getattr(self.own, "beside", False):
                    return run(command)
                if not getattr(self.own, "line", None):
                    said = json.loads((self.server.folder / ".horizon/engine.json").read_text())
                    self.own.line = Lines(said["port"], said["token"])
                    with self.door:  # only a few may be logging in at once
                        self.own.line.open.append(self.own.line._line())
                return self.own.line.ask([command])[command]
            return own

        def beside(self, what, *args):
            self.own.beside = True
            try:
                return what(*args)
            finally:
                self.own.beside = False

        def do(self, case, name):
            """A list that is one piece for the game itself goes with the others' lists. One in which a player does something goes beside them."""
            slot, pieces = case["slot"], twin.parts(twin.lists(case).get(name, ()))
            if not pieces:
                return
            if any(needs_a_turn(command) for _, commands in pieces for command in commands):
                self.send()
                super().do(case, name)  # it changes the server for everybody
            elif len(pieces) > 1 or twin.alone(pieces[0][1][0]):
                self.busy.append(self.hands.submit(self.beside, super().do, case, name))
            else:
                first, commands = pieces[0]
                if len(commands) > 1:
                    told = f"function twinlist:s{slot}/{name}_{first}"
                else:
                    told = twin.noting(slot, name, first, twin.fill(commands[0], slot, twin.label_all(case), case.get("players", ()), self.spacing))
                self.waiting.append((case, name, self.at(slot, told)))

        def send(self):
            """Everything that waits is done when this is over."""
            waiting, self.waiting = self.waiting, []
            said = self.server.ask([told for *_, told in waiting]) if waiting else {}
            busy, self.busy = self.busy, []
            for one in busy:
                one.result()
            for case, name, told in waiting:
                if "nknown function" in said[told] or any(bad in said[told] for bad in twin.REFUSED):
                    super().do(case, name)  # one by one, it says which command the game can't read

        def read_all(self, batch, last=()):
            self.send()
            if self.needed is not None and not batch and not last:
                return  # a tick that nobody reads
            super().read_all(batch, last)
            if self.needed is None and self.wanted is not None:  # the first reading: from here on the clock may leap
                self.needed, self.wanted, self.tick, self.owed = self.wanted, None, 0, 0

        def step(self):
            """One tick, or a debt: ticks in which nobody does or reads anything are played together with the next one that counts."""
            if self.needed is None:
                return self.one_step()
            self.tick, self.owed = self.tick + 1, self.owed + 1
            if self.tick not in self.needed:
                return None
            owed, self.owed = self.owed, 0
            if owed == 1:
                return self.one_step()
            before = self.server.now if self.server.now is not None else self.server.game_time()
            if "step" not in (said := self.server.run(f"tick step {owed}")).lower():
                raise twin.ServerError(f"the game did not step: {said!r}")
            until = time.time() + 30 + owed / 10
            while (now := self.server.game_time()) < before + owed:
                if time.time() > until:
                    raise twin.ServerError(f"{owed} ticks never finished")
            if now != before + owed:
                raise twin.ServerError(f"{owed} steps moved the clock by {now - before} ticks")
            self.server.now = now
            return None

        def ready(self, script, cases):
            """As twin.py's, but all grounds at once."""
            super().ready(script, [])  # this also stops the clock
            self.server.run("tick unfreeze")
            self.server.run("tick rate 20")
            for case in cases:
                x = case["slot"] * self.spacing
                self.server.run(f"forceload add {x - 16} -16 {x + 31} 31")
            until, left = time.time() + 120, [case["slot"] for case in cases]
            while left:
                self.server.ask([self.at(slot, f'summon marker ~ ~ ~ {{Tags:["{twin.CANARY}"]}}') for slot in left])
                asked = {slot: self.at(slot, f"execute if entity @e[tag={twin.CANARY},distance=..2]") for slot in left}
                said = self.server.ask(asked.values())
                self.server.run(f"kill @e[tag={twin.CANARY}]")
                left = [slot for slot in left if "passed" not in said[asked[slot]].lower()]
                if left and time.time() > until:
                    raise twin.ServerError(f"the ground of case {left[0]} never loaded")
            for case in cases:
                super().do(case, "before")  # one after another: the second "time set noon" of one tick changes nothing, and that looks like a mistake
            time.sleep(1)
            self.rate = 100 if any(case.get("players") for case in cases) else 1000
            self.server.freeze(self.rate)
            time.sleep(0.5)

        def play(self, script, cases):
            """Everybody comes in side by side first. twin.py then finds them there."""
            self.script, self.players.bots = script, Bots()
            self.players.bots.own_data_of = script["own_data_of"]
            come, join = {}, self.players.join
            for case in cases:
                one = {"case": case, "slot": case["slot"], "labels": twin.label_all(case)}
                for label in case.get("players", []):
                    come[case["slot"], label] = self.place(one, label), case.get("mode", "survival")
            self.players.know_names()
            jobs = [self.hands.submit(self.beside, join, *who, *where) for who, where in come.items()]
            for job in jobs:
                job.result()

            def once(slot, label, *where):
                """Who came in already isn't let in twice. Somebody who leaves and comes back in the middle of a situation is."""
                if not come.pop((slot, label), None):
                    join(slot, label, *where)

            self.players.join, self.wanted = once, ticks_that_count(cases)
            try:
                return super().play(script, cases)
            finally:
                self.players.join, self.needed, self.wanted = join, None, None

    return Everybody


def play(script, engine, setups, folder, at_once=1, one_by_one=False):
    """{situation: what the pack did}."""
    import servers
    import twin
    plain = twin.Player
    twin.Player = plain if one_by_one else all_at_once()  # only in this program, twin.py itself stays as it is
    servers.free_port = quiet_port
    setup = tomllib.loads((setups / f"{next(iter(sorted(file.stem for file in setups.glob('*.toml'))))}.toml").read_text())
    setup["horizon"]["with_mods"] = str(engine)
    shutil.rmtree(folder, ignore_errors=True)
    try:
        return twin.play_sets(script, script["case"], {"port": (twin.maker(setup, "horizon"), True, folder)}, at_once, go_on=True)["port"]
    finally:
        twin.Player = plain


# Each server has a program of its own beside it: its test players are Python, and one Python does one thing at a time.

def one_server(one, name, scripts, engine, setups, out):
    """(what isn't as it should be [(mod, situation, why)], how many situations, seconds, how many mods)."""
    if one.get("slow"):
        (mod, _, cases), began = one["parts"][0], time.time()
        return [(mod, *wrong) for wrong in by_itself(mod, scripts[mod], [case["name"] for case in cases], engine, setups, out, name)], 1, time.time() - began, 1
    script, owners = one_script(one, name, scripts)
    began = time.time()
    got = play(script, engine, setups, out / name)
    (out / f"{name}.json").write_text(json.dumps(got))
    wrong = [(owners[case["name"]], case["name"].partition(": ")[2], why) for case in script["case"]
             if (why := judge(case, got.get(case["name"]), {**scripts[owners[case["name"]]], "worlds": script["worlds"]}))]
    return wrong, len(owners), time.time() - began, len(one["parts"])


def by_itself(mod, script, names, engine, setups, out, called=None):
    called = called or f"again-{mod}"
    script = {**script, "running": False, "case": [case for case in script["case"] if case["name"] in names]}
    got = play(script, engine, setups, out / called, one_by_one=True)  # exactly as the mod's own test does it
    (out / f"{called}.json").write_text(json.dumps(got))
    return [(case["name"], why) for case in script["case"] if (why := judge(case, got.get(case["name"]), script))]


def play_all(work, engine, setups, out, at_once, only=None, took=None):
    """{mod: [(situation, what to look at)]}. `only` are the names of the servers to play, see apart.py, and how long each took goes in `took`."""
    import apart
    scripts = {mod: script for mod, (script, _) in work.items()}
    look, bins = {mod: [] for mod in work}, shared_worlds(work)
    order = sorted(range(len(bins)), key=lambda at: -sum(case["ticks"] if case.get("alone") else 2 for part in bins[at]["parts"] for case in part[2]))

    if only is not None:
        if unknown := set(only) - {apart.called(one) for one in bins}:
            raise SystemExit(f"There are no such servers: {', '.join(sorted(unknown))}")
        order = [at for at in order if apart.called(bins[at]) in only]

    again = {}
    print(f"{sum(len(part[2]) for at in order for part in bins[at]['parts'])} situations in {len(order)} servers", flush=True)
    with ProcessPoolExecutor(at_once) as pool:
        jobs = {pool.submit(one_server, bins[at], f"w{at}", {mod: scripts[mod] for mod, *_ in bins[at]["parts"]}, engine, setups, out): at for at in order}
        for job in as_completed(jobs):
            at, (wrong, count, seconds, parts) = jobs[job], job.result()
            if took is not None:
                took[apart.called(bins[at])] = round(seconds)
            print(f"server {at}: {count} situations of {parts} mods in {seconds:.0f} s" + (f", {len(wrong)} again" if wrong else ""), flush=True)
            reasons = collections.defaultdict(list)
            for mod, name, why in wrong:
                reasons[" ".join(why.split())[-200:]].append(f"{mod}: {name}")
            for why, names in reasons.items():
                print(f"   {len(names)} x {why}: {'; '.join(names)[:1000]}", flush=True)
            for mod, name, why in wrong:
                if not bins[at].get("slow"):
                    again.setdefault(mod, []).append(name)
                else:
                    look[mod].append((name, why))

    with ProcessPoolExecutor(at_once) as pool:
        jobs = {pool.submit(by_itself, mod, scripts[mod], names, engine, setups, out): mod for mod, names in again.items()}
        for job in as_completed(jobs):
            mod, wrong = jobs[job], job.result()
            print(f"{mod}: {len(again[mod])} again in its own world, {len(wrong)} still to look at", flush=True)
            look[mod] += wrong
    return look


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("engine", type=Path, nargs="?")
    ask.add_argument("--setups", type=Path)
    ask.add_argument("--files", nargs="+", type=Path, default=[])
    ask.add_argument("--new", nargs="+", default=[])
    ask.add_argument("--just", nargs="+")
    ask.add_argument("--whole", action="store_true")
    ask.add_argument("--plan", action="store_true")
    ask.add_argument("--at-once", type=int, default=3)
    ask.add_argument("--out", type=Path, default=Path("/tmp/together"))
    ask.add_argument("--there", action="store_true", help="with --whole: on GitHub's computers. Private mods stay here, and it names them. --files: new or changed mods that go with the pack")
    ask.add_argument("--computers", type=int, help="with --there: how many at most")
    ask.add_argument("--run", type=int, help="with --there: go on waiting for this run, 0 is the newest")
    ask.add_argument("--servers", type=Path, help="only the servers in this list, for one of several computers")
    ask.add_argument("--tell", type=Path, help="writes the answers in this file, for apart.py")
    args = ask.parse_args()
    if args.there:
        if not args.whole or args.engine or args.new or args.just:
            ask.error("--there is for --whole and nothing else, but for --files with a mod that isn't in the pack yet")
        import apart
        return apart.order(args.plan, args.computers, args.run, args.files)
    if not args.engine or not args.setups:
        ask.error("which ENGINE, and where are the --setups?")
    args.out.mkdir(parents=True, exist_ok=True)
    if args.just:
        work, just = {args.just[0]: "all"}, args.just[1:]
    else:
        mods, just = [spots.read(file) for file in args.files], ()
        inside = {mod.id for mod in mods}
        if not args.whole and not (args.new and set(args.new) <= inside):
            raise SystemExit("Say with --new which of the FILES are new, or --whole")
        ours = sorted(file.stem for file in args.setups.glob("*.toml") if file.stem in inside and (SCRIPTS / file.stem / "twin.toml").exists())
        work = plan(mods, args.new, ours, args.whole)
        if left := sorted(inside - set(ours)):
            print(f"No situations of our own, so not played: {', '.join(left)}")
        print(f"All of: {', '.join(mod for mod, how in work.items() if how == 'all')}")
        if small := [mod for mod, how in work.items() if how == "some"]:
            print(f"{SMALL} at most of: {', '.join(small)}", flush=True)
    if args.plan:
        return 0
    import twin
    began, turn, todo = time.time(), " ".join(sorted(args.new)), {}
    for mod, how in work.items():
        script = twin.load_script(SCRIPTS / mod / "twin.toml")
        cases = [case for case in script["case"] if case["name"] in just] if just else script["case"] if how == "all" else some(script["case"], turn + mod)
        if just and len(cases) != len(just):
            raise SystemExit(f"{mod} has no situation {set(just) - {case['name'] for case in cases}}")
        todo[mod] = script, cases
    only, took = json.loads(args.servers.read_text()) if args.servers else None, {}
    look = play_all(todo, args.engine, args.setups, args.out, args.at_once, only, took)
    if args.tell:
        import apart
        count = {}
        for one in shared_worlds(todo):
            if apart.called(one) in took:
                for mod, _, cases in one["parts"]:
                    count[mod] = count.get(mod, 0) + len(cases)
        args.tell.write_text(json.dumps({"mod": "pack", "servers": sorted(took), "took": took, "count": count, "look": {mod: wrong for mod, wrong in look.items() if wrong}}))
        return 1 if any(look.values()) else 0
    for mod, wrong in look.items():
        print(f"{mod}: {len(todo[mod][1]) - len(wrong)} of {len(todo[mod][1])} as they should be", *(f"   LOOK {name}: {why}" for name, why in wrong), sep="\n")
    bad = sum(map(len, look.values()))
    print(f"{sum(len(cases) for _, cases in todo.values())} situations in {(time.time() - began) / 60:.1f} minutes. {bad or 'None'} to look at.")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
