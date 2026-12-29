#!/usr/bin/env python3
"""Keeps what could get lost, in the project's private files: every original mod, and every version of ours that was tested.

    python3 tools/workshop/keep.py            # gets every original that isn't kept yet, and looks at all of them
    python3 tools/workshop/keep.py --check    # only looks

Originals are in originals/<mod>/, with the name their maker gave them. The twin run takes them from there first. checks.py
keeps each package it tested by itself, in tested/<mod>/<version>/, named after its SHA-256. builds/ is something else: only
versions that were handed over. These files are other people's work, so they never go in the repo or anywhere public.
"""

import hashlib
import os
import sys
import tempfile
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / 'tools/twin'))
import setup as twin_setup  # noqa: E402

FILES = Path(os.environ.get('PROJECT_FILES', '/mnt/project-files'))


def tested(package, mod, version):
    """Keeps one tested package. Gives its place, or None when there is nothing to keep or nowhere to keep it."""
    if not (FILES.is_dir() and package.is_file()):
        return None
    data = package.read_bytes()
    place = FILES / 'tested' / mod / version / f'{mod}-{version}-{hashlib.sha256(data).hexdigest()[:12]}.hmod'
    if not place.exists():
        place.parent.mkdir(parents=True, exist_ok=True)
        part = place.with_suffix('.part')
        part.write_bytes(data)
        part.replace(place)
    return place


def keep(data, mod, name):
    """Keeps an original's file. Gives its place, or None when there is nowhere to keep it."""
    if not FILES.is_dir():
        return None
    place = FILES / 'originals' / mod / name
    if not place.exists():
        place.parent.mkdir(parents=True, exist_ok=True)
        part = place.with_name(place.name + '.part')
        part.write_bytes(data)
        part.replace(place)
    return place


def originals(get=True):
    """(mod, what is wrong or None) for every mod with an original.toml."""
    for paper in sorted(REPO.glob('tools/twin/scripts/*/original.toml')):
        for mod, original in twin_setup.beside(tomllib.loads(paper.read_text()), paper.parent.name):
            yield mod, kept_well(mod, original, get)


def kept_well(mod, original, get):
    """What is wrong with our copy of one original, or None."""
    kept = FILES / 'originals' / mod
    name = twin_setup.file_name(original)
    try:
        if not (kept / name).exists():
            if not get:
                return 'not kept yet'
            with tempfile.TemporaryDirectory() as aside:
                twin_setup.original_jar(original, aside, kept)
        good = hashlib.sha512((kept / name).read_bytes()).hexdigest() == original['sha512']
        return None if good else f'{kept / name} is not the file it should be'
    except (OSError, SystemExit) as error:
        return f'could not be kept: {error}'


def main():
    if set(sys.argv[1:]) - {'--check'}:
        raise SystemExit(__doc__)
    if not FILES.is_dir():
        raise SystemExit(f'{FILES} is not on this computer')
    wrong = 0
    for mod, problem in originals('--check' not in sys.argv):
        print(f'{mod}: {problem or "kept"}')
        wrong += bool(problem)
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
