#!/usr/bin/env python3
"""Runs cargo for a mod that calls another mod's code, such as a mod with a button in JEI.

    python3 tools/launcher-build/together.py <mod> test
    python3 tools/launcher-build/together.py <mod> clippy --all-targets -- -D warnings
    python3 tools/launcher-build/together.py <mod> --list                            # the folders of all the mods it needs
    python3 tools/launcher-build/together.py <mod> --with jei test                    # also with a mod that it can do without
    python3 tools/launcher-build/together.py <mod> --from /another/copy/mods test     # when the other mod isn't in this clone yet
    python3 tools/launcher-build/together.py <mod> --end FILE.rs test NAME           # with a test of ours at the end of its code, see with_test

Only Horizon's launcher puts mods together, so in the mod's own folder cargo doesn't know the other one. This copies the mod and
everything it needs to ~/hz/together, side by side and with one mod kit for all, and runs cargo there. Nothing in the repo changes.
The mod kit has to be in the mod's folder already: `cargo horizon-mod check` puts it there, also when it then fails on the other mod.
"""

import fcntl
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LEAVE = shutil.ignore_patterns("target", ".horizon", "*.hmod")


def needs(folder):
    """The mods of ours whose code this one calls."""
    return named((folder / "horizon-mod.toml").read_text())


def named(manifest):
    """The same, from the text of its horizon-mod.toml."""
    return [name for name, how in tomllib.loads(manifest).get("dependencies", {}).items()
            if name not in ("minecraft", "horizon") and not (isinstance(how, dict) and how.get("optional"))]


def find(mod, places):
    for place in places:
        if (place / mod / "Cargo.toml").exists():
            return place / mod
    raise SystemExit(f"{mod} isn't in {' or '.join(map(str, places))}")


def around(mod, places):
    """Every mod of ours that has to be there with it, also behind another one: {its name: its folder, or None when it isn't in any of these places}."""
    todo, found = [mod], {}
    while todo:
        name = todo.pop(0)
        if name not in found:
            found[name] = next((place / name for place in places if (place / name / "horizon-mod.toml").exists()), None)
            todo += needs(found[name]) if found[name] else []
    del found[mod]
    return found


def missing(mod, places):
    return sorted(name for name, folder in around(mod, places).items() if not folder)


def linked(cargo, kit, others, features=()):
    """A Cargo.toml with the shared mod kit and the other mods in it. The launcher gives a mod a feature for each one that it can do without."""
    cargo = cargo.replace('".horizon/sdk/', f'"{kit}/')
    lines = "".join(f'{name} = {{ package = "{package}", path = "../{name}" }}\n' for name, package in others)
    cargo = re.sub(r"(?m)^\[dependencies\]\n", lambda found: found[0] + lines, cargo, count=1)
    if features:
        names = ", ".join(f'"{name}"' for name in features)
        cargo += f"\n[features]\ndefault = [{names}]\n" + "".join(f"{name} = []\n" for name in features)
    return cargo


def stage(mod, places, work, extra=()):
    kit = find(mod, places) / ".horizon/sdk"
    if not kit.exists():
        raise SystemExit(f"{mod} has no mod kit yet: run `cargo horizon-mod check` in its folder once")
    todo, done = [mod], set()
    while todo:
        name = todo.pop()
        if name in done:
            continue
        done.add(name)
        source, target = find(name, places), work / name
        if target.exists():
            shutil.rmtree(target)
        shutil.copytree(source, target, ignore=LEAVE)  # keeps the times, so cargo only builds what changed
        optional = [other for other in extra if name == mod and other not in needs(source)]
        others = needs(source) + optional
        packages = [(other, tomllib.loads((find(other, places) / "Cargo.toml").read_text())["package"]["name"]) for other in others]
        (target / "Cargo.toml").write_text(linked((source / "Cargo.toml").read_text(), kit.resolve(), packages, optional))
        shutil.copystat(source / "Cargo.toml", target / "Cargo.toml")
        todo += others
    return work / mod


def with_test(folder, mod, test):
    """Puts a test that is the same for every mod at the end of the copy's code. MOD_ID and MOD_TYPE in it become this mod's."""
    file = folder / "src/lib.rs"
    code = file.read_text()
    kinds = re.findall(r"(?m)^#\[(?:mod_api::)?horizon_mod\]\s*(?:#\[[^\n]*\]\s*)*impl\s+(?:\w+::)*Hooks\s+for\s+(\w+)", code)
    if len(kinds) != 1:
        raise SystemExit(f"{mod}: found {len(kinds)} times #[horizon_mod] in src/lib.rs, and it has to be there once")
    file.write_text(code + test.read_text().replace("MOD_ID", mod).replace("MOD_TYPE", kinds[0]))


def main(argv):
    mod, *rest = argv
    places = [REPO / "mods"]
    if rest[:1] == ["--from"]:
        places.append(Path(rest[1]).resolve())
        rest = rest[2:]
    extra = []
    while rest[:1] == ["--with"]:
        extra.append(rest[1])
        rest = rest[2:]
    test = None
    if rest[:1] == ["--end"]:
        test = Path(rest[1]).resolve()
        rest = rest[2:]
    if rest == ["--list"]:
        if gone := missing(mod, places):
            raise SystemExit(f"{mod} needs {', '.join(gone)}, which isn't in mods/ here")
        print("\n".join(map(str, around(mod, places).values())))
        return 0
    work = Path(os.environ.get("HZ", Path.home() / "hz")) / "together"
    work.mkdir(parents=True, exist_ok=True)
    with (work / "lock").open("w") as lock:  # two at once would take the folders away from each other, and cargo waits for itself anyway
        fcntl.flock(lock, fcntl.LOCK_EX)
        folder = stage(mod, places, work, extra)
        if test:
            with_test(folder, mod, test)
        return subprocess.run(["cargo", *rest], cwd=folder, env={**os.environ, "CARGO_TARGET_DIR": os.environ.get("TOGETHER_TARGET", str(work / "target"))}).returncode


if __name__ == "__main__":
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    sys.exit(main(sys.argv[1:]))
