#!/usr/bin/env python3
"""Says whether this copy of the public project has every file it was made with. A run doesn't start when it hasn't.

    tools/public/complete.py MOD

`files.txt` names every file with its SHA-256; export.py wrote it. A file can get lost on the way: Git left the older builds
out of the first upload, and a check that had nothing to play said SKIPPED, which looks harmless.
"""
import hashlib
import subprocess
import sys
from pathlib import Path

LIST = 'files.txt'


def written(files):
    """The text of the list, for {path: contents}."""
    return ''.join(f'{hashlib.sha256(data).hexdigest()}  {path}\n' for path, data in sorted(files.items()))


def wrong(folder, there):
    """What is missing, different or unknown among `there`, the paths that were uploaded."""
    try:
        listed = {path: total for total, path in (line.split('  ', 1) for line in (folder / LIST).read_text().splitlines())}
    except (OSError, ValueError) as error:
        return [f'{LIST} can\'t be read: {error}']
    found = [] if listed else [f'{LIST} is empty']
    for path, total in listed.items():
        if path not in there or not (folder / path).is_file():
            found.append(f'missing: {path}')
        elif hashlib.sha256((folder / path).read_bytes()).hexdigest() != total:
            found.append(f'not the file it was made with: {path}')
    return found + [f'not on the list: {path}' for path in sorted(set(there) - set(listed) - {LIST})]


def uploaded(folder):
    said = subprocess.run(['git', '-C', str(folder), 'ls-files', '-z'], capture_output=True, text=True, check=True).stdout
    return [path for path in said.split('\0') if path]


def main():
    folder = Path(__file__).resolve().parents[2]
    there = uploaded(folder)
    found = wrong(folder, there) + [f'there is no mod {mod}' for mod in sys.argv[1:] if f'mods/{mod}/horizon-mod.toml' not in there]
    print('\n'.join(found) or f'All {len(there) - 1} files are there.')
    if found:
        print('NOT STARTED: make the upload again with tools/public/upload.py.')
    return bool(found)


if __name__ == '__main__':
    sys.exit(main())
