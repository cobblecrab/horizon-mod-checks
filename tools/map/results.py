"""The result files of the automatic checks: tools/workshop/checks.py writes them, fill.py reads them.

One file for each run and mod, /mnt/project-files/checks/runs/<mod>/<time>.json. A file is never changed again, so what a
run found stays as it was. It carries fingerprints of what was checked and with what. A result only counts as long as the
mod, that check and the Horizon build are all still the same. What a check depends on is in tools/workshop/touches.py.
"""

import json
import os
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools/workshop"))
import touches  # noqa: E402

# CHECKS_SAVED is for trying the checks out: another folder, and the map hears nothing of it
SAVED = Path(os.environ.get("CHECKS_SAVED", "/mnt/project-files/checks"))
RUNS = SAVED / "runs"
STATUSES = ("PASS", "FAIL", "NOT PROVEN", "NOT TESTED", "SKIPPED")


def git(*words, given=None):
    return subprocess.run(["git", "-C", str(REPO), *words], input=given, capture_output=True, text=True, check=True).stdout


def lying(*folders):
    """{path: git's hash of the contents} of these folders as they lie here, saved in git or not."""
    listed = git("ls-files", "-z", "-co", "--exclude-standard", *folders).split("\0")
    paths = [p for p in dict.fromkeys(listed) if p and (REPO / p).is_file()]
    return dict(zip(paths, git("hash-object", "--stdin-paths", given="".join(f"{p}\n" for p in paths)).split(), strict=True))


def here(mod):
    """The fingerprints as the files lie in this folder."""
    text = lambda path: (REPO / path).read_text()  # noqa: E731
    return touches.marks(mod, lying(*(f"mods/{one}" for one in (mod, *touches.needed(mod, text))), "tools", touches.DECISIONS, touches.ALLOWED), text)


def state(mod):
    """Enough to tell later which of the mod's files changed: the newest commit, and what differs from it."""
    now, saved = lying(f"mods/{mod}"), at("HEAD", mod)
    return {"commit": git("rev-parse", "HEAD").strip(), "unsaved": {p: now.get(p) for p in now.keys() | saved.keys() if now.get(p) != saved.get(p)}}


def at(commit, mod):
    lines = [line.split("\t") for line in git("ls-tree", "-r", "-z", commit, f"mods/{mod}").split("\0") if line]
    return {path: about.split()[2] for about, path in lines}


def changed(mod, run):
    """The files of the mod, as paths in its folder, that are different now from what this run saw. None when nobody can tell."""
    try:
        then = at(run["state"]["commit"], mod) | run["state"]["unsaved"]
    except (KeyError, TypeError, subprocess.CalledProcessError):  # an old form, or a commit that was never pushed
        return None
    now = lying(f"mods/{mod}")
    return sorted(p.removeprefix(f"mods/{mod}/") for p in now.keys() | then.keys() if now.get(p) != then.get(p))


def differences(rows):
    """What the checks found different from the original: {check, where, what, java, ours, decision, why}. What several checks
    found is there once, under the first."""
    found = {}
    for row in rows:
        for one in row.get("different", ()):
            found.setdefault(json.dumps(one, sort_keys=True), {"check": row["check"], **one})
    return list(found.values())


def save(mod, version, build, before, results, checks, left=None):
    """Writes one run down and lets the map follow. `before` is what here() gave when the run began, `results` the
    list checks.py makes, and `checks` every check there is, {key: (name, ...)}. `left` is what a quick run left out: {check:
    the kinds of changes that were judged not to touch it}."""
    now = datetime.now(timezone.utc)
    ran = [r for r in results if r["note"] != "not asked for"]
    run = {"mod": mod, "version": version, "build": build, "finished": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
           # A mod that changed while it was checked: nobody knows which files a check saw, so this fits none
           "marks": before if here(mod) == before else {"mod": "changed while it was being checked", "checks": {}},
           "state": state(mod), "full": len(ran) == len(checks), "left": left or {},
           "names": {key: about[0] for key, about in checks.items()},
           # "explained" is why a planted mistake was never seen. Without it a NOT PROVEN holds the mod up
           # Everything in which ours isn't like the original, see docs/checks.md
           **({"different": differences(ran)} if any("different" in r for r in ran) else {}),
           "checks": [{key: r[key] for key in ("check", "status", "note", "took", "explained") if key in r} for r in ran]}
    folder = RUNS / mod
    folder.mkdir(parents=True, exist_ok=True)
    file = folder / f"{now:%Y%m%d-%H%M%S}.json"
    part = file.with_suffix(".part")
    part.write_text(json.dumps(run, indent=1))
    part.replace(file)
    if "CHECKS_SAVED" not in os.environ:
        subprocess.run([sys.executable, str(REPO / "tools/map/fill.py"), "--quiet"], check=False)
    return file


def read(mod, wrong):
    """Every run of a mod, the oldest first. One that can't be read is named in `wrong` and left out."""
    runs = []
    for file in sorted((RUNS / mod).glob("*.json")):
        try:
            run = json.loads(file.read_text())
            datetime.strptime(run["finished"], "%Y-%m-%dT%H:%M:%SZ")
            # "tools" is how it was until December 27, 2026: one fingerprint for all checks, so those runs only count as old
            if run["mod"] != mod or "mod" not in run["marks"] or not {"checks", "tools"} & set(run["marks"]) or not run["build"] or not run["names"] or not run["checks"]:
                raise ValueError("something is missing")
            for one in run["checks"]:
                if one["status"] not in STATUSES or one["check"] not in run["names"]:
                    raise ValueError(f"unknown status or check: {one['status']}, {one['check']}")
        except (OSError, ValueError, KeyError, TypeError) as error:
            wrong.append(f"checks/runs/{mod}/{file.name} is broken ({error}). That run doesn't count, the ones before it do.")
            continue
        runs.append(run)
    return sorted(runs, key=lambda run: run["finished"])
