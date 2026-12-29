"""What the games without our mod did in an earlier run, so that nobody plays the very same again.

The original with the mod, the original without it, and plain Horizon don't change when our mod does. What they said is kept for
each world, under a name made of everything that decides it: the situations and their places, the world's files and settings, the
original's file and those of the games, and the program that plays. When any of it changes, the name is another, and it is played.
Only what was asked and the server's log are kept, nothing of a world and no file of a game. A world in which ours was different, or
that couldn't be compared, is forgotten: then all games play it again next time.

TWIN_RECORDED names the folder. Without it nothing is kept or looked up.

    recorded.py join TO FOLDER...    # puts what several computers kept together in TO, and throws away what is old or doesn't belong"""
import functools
import gzip
import hashlib
import json
import os
import re
import shutil
import sys
import time
import zlib
from pathlib import Path

LOGS = 'twin-server.log', 'ended.txt', 'logs/latest.log', 'logs/*.log.gz', 'took'
OWN = 'answers.json', 'used', 'about.json'  # what isn't from the server's folder
DAYS = 30  # what nobody asked for in so many days is thrown away
JUDGED = 'not_survival', 'not_with', 'stacks_by_chance', 'ignore', 'expect', 'expect_text', 'order_may_differ', 'cannot_tell', 'on_purpose'


def as_played(case):
    """A situation without what only matters for judging it."""
    return {k: v for k, v in case.items() if k not in JUDGED}


@functools.cache
def inside(file):
    with open(file, 'rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def files(found):
    """The same setting with what is in a file instead of its name."""
    if isinstance(found, dict):
        return {k: files(v) for k, v in found.items()}
    if isinstance(found, list):
        return [files(v) for v in found]
    return inside(found) if isinstance(found, str) and found.startswith('/') and Path(found).is_file() else found


class Recorded:
    def __init__(self, folder, played):
        """`played` is what twin.py's run() writes down about a run."""
        self.folder, self.played, self.used = Path(folder), played, set()

    @classmethod
    def there(cls, played):
        folder = os.environ.get('TWIN_RECORDED')
        return cls(folder, played) if folder else None

    def place(self, one, cases, world):
        """Where the answers of set `one` in this world lie. Two plays of the original are two answers, or it would only be compared with itself."""
        everything = {
            'one': one, 'cases': [as_played(c) for c in cases if c['world'] == world], 'world': self.played['worlds'][world],
            **{k: v for k, v in self.played.items() if k in ('files', 'mask', 'running', 'tool')},
            **({'threads': self.played['threads'], 'plain': files(self.played['plain'])} if one == 'port_plain' else {'java': files(self.played['java'])}),
        }
        return self.folder / hashlib.sha256(json.dumps(everything, sort_keys=True).encode()).hexdigest()[:32]

    def find(self, one, cases, world, folder):
        """The answers, with the logs put where a play would have left them. None when it wasn't played yet, or is of our mod."""
        if not re.fullmatch(r'java-\d+|java_plain|port_plain', one):
            return None
        there = self.place(one, cases, world)
        if not (there / 'answers.json').exists():
            return None
        said = json.loads((there / 'answers.json').read_text())
        if set(said) != {c['name'] for c in cases if c['world'] == world}:
            return None
        for log in there.rglob('*'):
            if log.is_file() and log.name not in OWN:
                to = folder / log.relative_to(there)
                to.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(log, to)
        (folder / 'recorded').write_text(there.name)
        self.used.add((world, there))
        (there / 'used').write_text(str(int(time.time())))
        return said

    def keep(self, one, cases, world, folder, said):
        if not re.fullmatch(r'java-\d+|java_plain|port_plain', one) or any('error' in answer for answer in said.values()):
            return
        there = self.place(one, cases, world)
        self.used.add((world, there))
        made = there.with_name(f'{there.name}.{os.getpid()}.part')
        shutil.rmtree(made, ignore_errors=True)
        made.mkdir(parents=True)
        for log in (log for what in LOGS for log in folder.glob(what) if log.is_file()):
            to = made / log.relative_to(folder)
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(log, to)
        (made / 'answers.json').write_text(json.dumps(said))
        (made / 'about.json').write_text(json.dumps({'one': one, 'world': world, 'cases': sorted(said), 'running': self.played['running'], 'tool': self.played['tool']}))
        (made / 'used').write_text(str(int(time.time())))
        try:
            made.rename(there)  # at once, so nobody finds half of it
        except OSError:  # another program was first
            shutil.rmtree(made)

    def forget(self, worlds):
        """What was said in these worlds is played again next time. So a play of the original that went wrong can't stay."""
        for world, there in self.used:
            if world in worlds:
                shutil.rmtree(there, ignore_errors=True)


def text(file):
    try:
        return b'\0' not in (gzip.decompress(file.read_bytes()) if file.suffix == '.gz' else file.read_bytes())
    except (OSError, EOFError, zlib.error):  # its server was killed while packing
        return False


def fits(there):
    """Whether this is what `keep` makes, and nothing else: a log or an answer, small, and text."""
    found = [p for p in there.rglob('*') if p.is_file()]
    return all((there / name).is_file() for name in OWN) and all(
        p.relative_to(there).as_posix() in (*OWN, 'twin-server.log', 'ended.txt', 'took') or p.parent == there / 'logs' and p.name.endswith(('.log', '.log.gz')) for p in found
    ) and not any(p.is_symlink() or not text(p) for p in found)


def join(to, folders, now=None):
    """(how many there are, how many are new). What is already in `to` stays, unless nobody asked for it for a long time."""
    to.mkdir(parents=True, exist_ok=True)
    before = {p.name for p in to.iterdir()}
    for there in (p for folder in folders if folder.is_dir() for p in sorted(folder.iterdir()) if p.is_dir() and fits(p)):
        if not (to / there.name).exists():
            shutil.copytree(there, to / there.name)
        elif (there / 'used').read_text() > (to / there.name / 'used').read_text():
            shutil.copy2(there / 'used', to / there.name / 'used')
    for there in list(to.iterdir()):
        if not there.is_dir() or not fits(there) or int((there / 'used').read_text() or 0) < (now or time.time()) - DAYS * 86400:
            shutil.rmtree(there) if there.is_dir() else there.unlink()
    left = {p.name for p in to.iterdir()}
    return len(left), len(left - before)


if __name__ == '__main__':
    if len(sys.argv) < 4 or sys.argv[1] != 'join':
        sys.exit(__doc__)
    there, new = join(Path(sys.argv[2]), [Path(p) for p in sys.argv[3:]])
    print(f'{there} worlds of the games without our mod are recorded, {new} of them new')
