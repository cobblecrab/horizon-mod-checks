#!/usr/bin/env python3
"""Looks at Horizon's built parts before GitHub keeps them for the next run, where anybody can read them.

    parts.py HZ              # the folders, one a line, are in checks.yml too
    parts.py --only FOLDER   # a game that one computer hands to the others

They have to be whole, and nothing of Minecraft may be in them: no file with the fingerprint of one of Mojang's, and no
program of Java's.
"""
import hashlib
import json
import os
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'twin'))
import setup  # noqa: E402

NATIVE = 'launcher-work/launcher/native'
PARTS = ['tool', 'perf', 'launcher-work/launcher/rust', 'launcher-work/launcher/cargo',
         *(f'{NATIVE}/{name}' for name in ('source', 'sdk', 'tools', 'prebuilt', 'prebuilt-package'))]


def missing(hz, commit):
    """What a computer that gets these parts would have to make again."""
    return [name for name in ('tool/bin/cargo-horizon-mod', 'perf/horizon-perf', f'{NATIVE}/source/{commit}/.pin',
                              f'{NATIVE}/source/{commit}/LICENSE') if not (hz / name).is_file()] + \
           [name for name in PARTS if not (hz / name).is_dir()]


def mojangs(version='26.4.1'):
    """The SHA-1 of every file of Minecraft, from Mojang's own lists."""
    with tempfile.TemporaryDirectory() as folder:
        about = setup.about_version(Path(folder), version)
        index = about['assetIndex']
        listed = json.loads(setup.fetch(index['url'], Path(folder) / 'index.json', ('sha1', index['sha1'])).read_text())['objects']
    return {d['sha1'] for d in about['downloads'].values()} | {one['hash'] for one in listed.values()}


def forbidden(hz, theirs, parts=PARTS):
    files = [p for name in parts for p in (hz / name).rglob('*') if p.is_file() and not p.is_symlink() and p.stat().st_size]
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        marks = pool.map(lambda p: hashlib.sha1(p.read_bytes()).hexdigest(), files)
        return [str(p.relative_to(hz)) for p, mark in zip(files, marks) if mark in theirs or p.suffix in ('.jar', '.class')]


def main():
    if sys.argv[1] == '--only':
        wrong = forbidden(Path(sys.argv[2]), mojangs(), ['.'])
        print(*(f'Minecraft\'s: {name}' for name in wrong), 'Not handed over' if wrong else 'Nothing of Minecraft in it', sep='\n')
        return bool(wrong)
    hz = Path(sys.argv[1])
    gone, wrong = missing(hz, os.environ['COMMIT']), forbidden(hz, mojangs())
    print(*(f'missing: {name}' for name in gone), *(f'Minecraft\'s: {name}' for name in wrong), sep='\n')
    print('Not kept' if gone or wrong else 'Whole, and nothing of Minecraft in it')
    return bool(gone or wrong)


if __name__ == '__main__':
    sys.exit(main())
