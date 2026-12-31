#!/usr/bin/env python3
"""The whole pack's small tests on GitHub's computers, side by side (map, D222). Started by `everybody.py --whole --there`; checks.yml calls the rest.

    apart.py split COMPUTERS FOLDER     # which servers each computer plays
    apart.py play PIECES FOLDER         # one of them: gets the pack's engine, or builds it for all, and plays its servers
    apart.py join REPORT.json...        # everything together. A server without an answer is NOT TESTED

It uses the same project, workflow, upload and waiting as a mod's own tests (tools/public). A private mod, or one whose maker only said yes to the pack
owner, never goes there: export.py refuses it, and the answer names it with how to play it here.
"""
import argparse
import hashlib
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(Path(__file__).parent), str(REPO / "tools/workshop"), str(REPO / "tools/twin"), str(REPO / "tools/public")]
import everybody  # noqa: E402

PACK = "pack.json"  # which mods and files the public project got. Only made there
TIMES = REPO / "tools/pack/times.json"  # how long each server took, by who is in it
MOST = 40  # computers, of the 60 that all threads share
AT_ONCE = 3  # servers on one computer
KEY = "engine"  # what the one that builds hands to the others, see games.sh
PATIENCE = 1500


def todo(mods):
    """{mod: (its script, all its situations)} of the mods that have some."""
    import twin
    found = {}
    for mod in sorted(mods):
        if (file := REPO / "tools/twin/scripts" / mod / "twin.toml").exists():
            script = twin.load_script(file)
            found[mod] = script, script["case"]
    return found


def called(one):
    """The name of a server: who is in it, with how many situations."""
    if one.get("slow"):
        return f"{one['parts'][0][0]}/{one['parts'][0][1]}: {one['slow']}"
    return " + ".join(f"{mod}/{world} ({len(cases)})" for mod, world, cases in one["parts"])


def servers(work):
    """{its name: how long it takes about}, in the order of everybody.shared_worlds."""
    known, found = json.loads(TIMES.read_text()) if TIMES.exists() else {}, {}
    for one in everybody.shared_worlds(work):
        cases = [case for part in one["parts"] for case in part[2]]
        guess = 40 + 2 * len(cases) + sum(case["ticks"] for case in cases if case.get("alone")) / 20 + (everybody.waits(cases[0]) if one.get("slow") else 0)
        found[called(one)] = known.get(called(one), guess)
    return found


def share(took, computers):
    """[[server]] for each computer, the longest first. The first computer builds the engine for the others and gets the least."""
    groups = [[] for _ in range(computers)]
    busy = lambda group: max([sum(took[name] for name in group) / AT_ONCE, *(took[name] for name in group)], default=0)  # noqa: E731
    for name in sorted(took, key=lambda name: (-took[name], name)):
        min(groups, key=lambda group: (busy([*group, name]), len(group))).append(name)
    return sorted((group for group in groups if group), key=busy), max(map(busy, groups))


def enough(took, most=MOST):
    """As many computers as make it quicker. Fewer when the longest server decides."""
    return min(most, len(took), max(1, math.ceil(sum(took.values()) / AT_ONCE / max(took.values()))))


def split(computers, folder):
    took = servers(todo(row["id"] for row in json.loads((REPO / PACK).read_text())))
    groups, longest = share(took, computers)
    folder.mkdir(parents=True)
    (folder / "all.json").write_text(json.dumps([
        {"number": f"{n:02}", "mod": "pack", "about": f"{longest / 60:.0f} min, {len(group)} servers", "pieces": group,
         "gives": KEY if n == 1 and len(groups) > 1 else "", "gets": KEY if n > 1 else ""} for n, group in enumerate(groups, 1)]))
    print(f"{len(took)} servers on {len(groups)} computers, the longest about {longest / 60:.0f} min after the engine is there")
    return 0


# -- on one of GitHub's computers


def engine_for_all(base, out):
    """The server engine with every mod of the pack in it, and our test mods, as whole-pack.md says."""
    import checks
    rows = json.loads((REPO / PACK).read_text())
    for row in rows:
        if hashlib.sha256((REPO / row["file"]).read_bytes()).hexdigest() != row["sha256"]:
            raise SystemExit(f"{row['file']} isn't the file that is in the pack")
    helpers = {}
    for row in rows:
        mod = checks.Mod(row["id"], base.env, out)
        helpers |= {name: folder for name, folder in mod.others_beside().items() if name not in {row["id"] for row in rows}}
    packages = [*(REPO / row["file"] for row in rows), *(base.pack(name, folder) for name, folder in sorted(helpers.items()))]
    print(f"{time.strftime('%T')} {len(helpers)} test mods are packed", flush=True)
    base.build_game(packages, out)
    return out / "engine"


def play(pieces, folder):
    import checks
    import shutil
    env, began = os.environ | checks.workshop(), time.time()
    rows = json.loads((REPO / PACK).read_text())
    out = Path(env["HZ"]) / "checks/pack"
    out.mkdir(parents=True)
    base = checks.Mod(sorted(row["id"] for row in rows)[0], env, out).for_check("pack")
    said = lambda what: print(f"{time.strftime('%T')} {what}, after {time.time() - began:.0f} s", flush=True)  # noqa: E731
    gives, gets = env.get("GIVES"), env.get("GETS")
    with (out / "games.log").open("w") as log:
        base.fetch_early(log)
        try:
            chosen = "twin" if gets else "twin package launcher other-mods"
            subprocess.run([str(REPO / "tools/workshop/setup.sh")], env=env | {"CHOSEN": chosen}, check=True)
            said("The tools are there")
            place = Path(env["GAMES"]) / "in" / KEY / "game" if gets else None
            while place and not place.exists() and time.time() - began < PATIENCE:
                time.sleep(1)
            if not place or not place.exists():
                chosen = "twin package launcher other-mods"
                subprocess.run([str(REPO / "tools/workshop/setup.sh")], env=env | {"CHOSEN": chosen}, check=True)
                place = engine_for_all(base, out)
                if gives:
                    half = Path(env["GAMES"]) / "out" / f"{KEY}.half"
                    shutil.copytree(place, half / "game")
                    half.rename(half.with_name(KEY))  # at once, because the next step waits for it
            said("The engine is there")
        except checks.Outcome as error:
            print(error.note, *error.details, (out / "pack.log").read_text()[-8000:], sep="\n")
            return 3
        finally:
            if base.fetching:
                base.fetching.wait()
    print((out / "games.log").read_text()[-1500:])
    text = (Path(env["HZ"]) / "twin" / f"{base.id}-{env['TAG']}.toml").read_text()
    setups = out / "setups"
    setups.mkdir()
    for row in rows:
        (setups / f"{row['id']}.toml").write_text(text)
    (folder / "servers.json").write_text(json.dumps(pieces))
    done = subprocess.run([sys.executable, str(REPO / "tools/pack/everybody.py"), str(place / "horizon-engine"), "--setups", str(setups), "--files", *(str(REPO / row["file"]) for row in rows),
                           "--whole", "--servers", str(folder / "servers.json"), "--tell", str(folder / "report.json"), "--at-once", str(AT_ONCE), "--out", str(out / "played")], env=env)
    said("All servers are done")
    return 0 if done.returncode in (0, 1) and (folder / "report.json").exists() else 3


# -- and everything together


def joined(parts, expected):
    """(what to look at {mod: [(situation, why)]}, {mod: how many situations}, the servers without an answer). Nobody counts a server twice."""
    look, count, seen = {}, {}, []
    for part in parts:
        seen += part["servers"]
        for mod, wrong in part["look"].items():
            look.setdefault(mod, []).extend(wrong)
        for mod, many in part["count"].items():
            count[mod] = count.get(mod, 0) + many
    if strange := set(seen) - set(expected):
        raise SystemExit(f"Nobody knows these servers, so these answers are of another pack: {', '.join(sorted(strange))[:500]}")
    if twice := sorted({name for name in seen if seen.count(name) > 1}):
        raise SystemExit(f"Played twice: {', '.join(twice)[:500]}")
    return look, count, [name for name in expected if name not in seen]


def tell(files, mods):
    parts = [json.loads(Path(file).read_text()) for file in files]
    work = todo(mods)
    look, count, gone = joined(parts, servers(work))
    for mod, (_, cases) in work.items():
        wrong = look.get(mod, [])
        print(f"{mod}: {count.get(mod, 0) - len(wrong)} of {len(cases)} as they should be", *(f"   LOOK {name}: {why}" for name, why in wrong), sep="\n")
    for name in gone:
        print(f"   NOT TESTED, no answer: {name}")
    bad = sum(map(len, look.values()))
    print(f"{sum(count.values())} situations on {len(parts)} computers. {bad or 'None'} to look at" + (f", {len(gone)} servers NOT TESTED." if gone else "."))
    return (1 if bad else 2 if gone else 0), {name: took for part in parts for name, took in part["took"].items()}


def with_new(rows, files):
    """The pack as it will be with these finished files in it, before pack.py --add takes them in."""
    import checks
    import pack
    new = {}
    for file in map(Path, files):
        said = pack.said(file)
        new[said["id"]] = said | {"from": "ours", "file": f"builds/{said['id']}/{said['version']}/{file.name}"}
        if not file.resolve().is_relative_to(checks.BUILDS.resolve() / said["id"]):
            raise SystemExit(f"{file} wasn't handed over: it isn't in {checks.BUILDS}/{said['id']}/")
    return [new.pop(row["id"], row) for row in rows] + list(new.values())


def order(plan_only=False, computers=None, run=None, files=()):
    """From our own computer: uploads, waits and tells."""
    import export
    import pack
    import there
    rows, stay = export.of_the_pack(with_new(pack.rows(), files))
    took = servers(todo(row["id"] for row in rows))
    computers = min(computers or enough(took), MOST)
    groups, longest = share(took, computers)
    print(f"{len(took)} servers with {len(rows)} mods on {len(groups)} computers: about {longest / 60:.0f} minutes, and about 9 more to build the pack", flush=True)
    for mod, why in stay.items():
        print(f"STAYS HERE {mod}: {why}. Play it on our own computer, with everybody in: everybody.py ENGINE --setups DIR --files FILE... --new {mod}")
    if plan_only:
        return 0
    more = f" --files {' '.join(map(str, files))}" if files else ""
    if run is None:
        run = there.start("pack", [], computers, pack=rows)
    elif run == 0:
        run = there.runs("try-pack")[0]["id"]
    print(f"https://github.com/{there.PROJECT}/actions/runs/{run}", flush=True)
    try:
        if not there.wait(run, "pack", "whole pack"):
            print(f"Not done yet. Go on waiting with: tools/pack/everybody.py --whole --there --run {run}{more}")
            return 3
        parts = there.fetch(run, "pack", Path(there.checks.workshop()["HZ"]) / "there/pack")
    except there.Later as until:
        print(f"{until}. Go on then with: tools/pack/everybody.py --whole --there --run {run}{more}")
        return 3
    with there.as_played(run) as repo:  # repairs may have changed the lists meanwhile
        code = subprocess.run([sys.executable, str(repo / "tools/pack/apart.py"), "join", *map(str, parts), "--mods", *(row["id"] for row in rows), "--times", str(TIMES)]).returncode
    if stay:
        print(f"Without {', '.join(stay)}: private, so not on GitHub. Until that is played here, the whole pack is NOT TESTED.")
    return code or (2 if stay else 0)


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("what", choices=("split", "play", "join"))
    ask.add_argument("given", nargs="*")
    ask.add_argument("--mods", nargs="+")
    ask.add_argument("--times", type=Path)
    args = ask.parse_args()
    if args.what == "split":
        return split(int(args.given[0]), Path(args.given[1]))
    if args.what == "play":
        return play(json.loads(Path(args.given[0]).read_text()), Path(args.given[1]))
    code, took = tell(args.given, args.mods or [row["id"] for row in json.loads((REPO / PACK).read_text())])
    if args.times and took:
        known = json.loads(args.times.read_text()) if args.times.exists() else {}
        args.times.write_text(json.dumps(dict(sorted((known | took).items())), indent=1) + "\n")
    return code


if __name__ == "__main__":
    sys.exit(main())
