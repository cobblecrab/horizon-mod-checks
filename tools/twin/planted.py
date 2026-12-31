#!/usr/bin/env python3
"""Plays a script on builds that were broken on purpose, and says which of those mistakes nobody noticed.

    planted.py SCRIPT.toml BREAKS.toml --setup SETUP.toml --reference FOLDER --out FOLDER

It is no part of twin.py, because every change in there makes the original play everything anew, and this never changes what a game says.
"""
import argparse
import contextlib
import functools
import json
import shutil
import sys
import threading
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import breaks
import twin
from rcon import RconError
from servers import ServerError, kill

AT_LEAST, TIMES = 300, 4  # seconds a server always gets, and how many times what the sound play of its world took
DIED, HANGS = 'our server broke down', 'it hangs'


class Broke(Exception):
    """A play that ended before it said anything. `sign` is DIED, HANGS, or None when only the connection broke."""
    def __init__(self, sign, error, place):
        logs = [log.read_text(errors='replace').splitlines() for log in sorted(place.glob('*/twin-server.log'))]
        self.sign, self.last = sign, [line[:300] for log in logs for line in log[-3:]]
        super().__init__('\n'.join([f'{sign or "the connection broke"}: {str(error)[-600:]}', 'the last its log said:', *(self.last or ['nothing'])]))


def usual(reference, world):
    """Seconds the sound play of this world took, or None when nobody wrote that down."""
    took = [float(file.read_text()) for file in reference.glob('port*/*/took') if file.parts[-2] == world and file.parts[-3] != 'port-plain']
    return max(took, default=None)


@contextlib.contextmanager
def limited(make, limit):
    """A `make` for twin.play_all whose servers are stopped when they run longer than `limit(world folder's name)` says, and the names of those."""
    over, hung = threading.Event(), []

    def watch(server):
        while not over.wait(1):
            process, most = server.process, limit(server.folder.name)
            if process and process.poll() is None and most and time.time() - server.began > most:
                hung.append(server.folder.name)
                return kill(process.pid)

    def make_watched(*args):
        server = make(*args)
        threading.Thread(target=watch, args=(server,), daemon=True).start()
        return server
    try:
        yield make_watched, hung
    finally:
        over.set()


def run_breaks(script, plan, setup, reference, out, only=(), every_world=False, at_once=5):
    """Plays the script on builds broken on purpose and says which breaks nobody noticed.

    A break of the original is compared with the sound original, a break of the port with the sound
    port. A break is done with at the first world that notices it, unless `every_world`, so only one
    that nobody notices costs a full run. A case marked `order_may_differ` only counts what is still different at the end, because
    that is all it would report in a real run.

    With several threads a mistake shows by chance. So it gets the pauses of shared.py, as in the check. The situations that can
    notice it (`by`, or all of the worlds in `try`) are played up to PLAYS times, until it shows. Each time is a start of its own on the ground
    where the sound game played them, as the check does it: on other ground the players have other names and stand elsewhere, and that alone
    is a difference (found with Curios, December 29, 2026). After that comes the whole script once, if it never showed. A mistake that still doesn't show isn't proven to be harmless or impossible.

    The sound run can still be on its way from another computer, see ../workshop/games.py. Only the comparing waits for it, not the
    building and playing.

    A play whose connection or server broke, or that ran far longer than the sound one (see `limited`), says nothing yet. Such a mistake is
    played once more after all the others, alone on the computer. Dying twice or hanging twice is the mistake showing, because the sound
    game never does."""
    @functools.cache
    def sound():
        return json.loads((twin.there_now(reference) / 'runs.json').read_text())
    building, places = threading.Lock(), threading.Semaphore(at_once)  # one build already uses every core
    running = script.get('running', False)

    def notices(case, broken):
        name = case['name'].rpartition(' #')[0] or case['name'] if running else case['name']
        if not running:
            if 'cannot_tell' in case:  # chance decides there, or Horizon itself: it can differ without the mistake too, and the check wouldn't call it different
                return False
            return twin.caught(script, case, (sound()['java'][0] if broken['side'] == 'java' else sound()['port'])[case['name']],
                               broken[case['name']])[0]
        runs = {'java': [r[name] for r in sound()['java'] if name in r], 'port': broken[case['name']],
                'java_plain': sound()['java_plain'].get(name), 'port_plain': sound()['port_plain'].get(name)}
        return twin.noticed_with_threads(script, case, runs)

    def attempt(number, item, before=None):
        """Plays one mistake. `before` is how the first try broke, when this is the second."""
        begin = time.time()
        engine, folder = item['side'], out / (f'{number:02}-again' if before else f'{number:02}')
        entry, waited = {'name': item['name'], 'side': engine, 'noticed': [], 'error': None, 'plays': 0}, []

        def wait_for_sound():
            since = time.time()
            places.release()  # another mistake can be played meanwhile
            try:
                sound()
            finally:
                places.acquire()
            waited.append(time.time() - since)

        def play_broken(cases, place):
            """The names of the cases that notice it."""
            def limit(world):
                if not (reference / 'runs.json').exists():  # nobody knows yet how long is long
                    return None
                own = sum(c['world'] == world for c in script['case'])
                more = max(1, sum(c['world'] == world for c in cases) / max(1, own))  # with regions the same ones are played again and again
                return max(AT_LEAST, TIMES * more * (usual(reference, world) or 0))
            hung = []
            try:
                with limited(twin.maker(built, engine), limit) as (make, hung):
                    broken = twin.play_all(script, cases, make, True, place)
                wait_for_sound()
                found = [c['name'] for c in cases if notices(c, {**broken, 'side': engine})]
            except (ServerError, RconError, OSError) as error:  # such as players thrown out because their region died, or all of it
                died = twin.broke_down(place)
                if hung or isinstance(error, TimeoutError) or 'a tick never finished' in str(error):
                    raise Broke(HANGS, error, place) from error
                if not running or not died and 'threw out' not in str(error):
                    raise Broke(DIED if died else None, '\n'.join([*died[:1], str(error)]), place) from error
                found = [f'{cases[0]["world"]}: {line[:200]}' for line in died[:1] or [str(error)]]
            if running:
                wait_for_sound()
                found += [f'log: {line[:200]}' for line in twin.unexpected(twin.without_pauses(twin.new_complaints(place, reference / 'port-plain', reference / 'java-1')), setup)[0]]
            return found

        try:
            with building:
                begin = time.time()  # not while it waits for the others
                built = breaks.build(item, setup, folder / 'build')
            likely = item.get('try', [])  # only the order: a break nobody notices still plays them all
            if running:
                able = [c for c in script['case'] if (c['name'] in item['by'] if 'by' in item else c['world'] in likely)]
                if not able:
                    raise twin.ScriptError('no situation of that name or world is played with regions')
                entry['situations'] = len(able)
                for n in range(1, twin.PLAYS + 1):
                    entry['noticed'] = play_broken([{**c, 'name': f'{c["name"]} #{n}'} for c in able], folder / f'again{n}')
                    entry['plays'] += len(able)
                    if entry['noticed']:
                        break
            for world in sorted(script['worlds'], key=lambda name: name not in likely):
                cases = [c for c in script['case'] if c['world'] == world]
                if cases and (every_world or not entry['noticed']):
                    entry['noticed'] += play_broken(cases, folder / 'once')
        except Broke as broke:
            entry['error'], entry['broke'] = str(broke)[-1500:], broke.sign or 'the connection'
            if before and broke.sign and before['broke'] == broke.sign:
                try:
                    wait_for_sound()  # it has to be there and sound, or nothing can be said
                    entry['noticed'], entry['error'] = [f'{broke.sign}, twice: {" | ".join(broke.last[-1:])}'], None
                except twin.ScriptError as error:
                    entry['error'] = str(error)
        except (ServerError, twin.ScriptError, RconError, OSError, breaks.BuildError) as error:
            entry['error'] = str(error)[-1500:]
        shutil.rmtree(folder / 'build', ignore_errors=True)  # a built game is over a gigabyte
        if before:
            entry['first_try'] = before['error']
        state = 'AGAIN' if 'broke' in entry and not before else 'ERROR' if entry['error'] else 'caught' if entry['noticed'] else 'NOT PROVEN' if running else 'MISSED'
        often = f' of {entry["plays"]} plays' if running else ' cases'
        print(f'{state:10} {item["name"]} ({engine}): {len(entry["noticed"])}{often}', flush=True)
        entry['took'] = round(time.time() - begin - sum(waited))
        return entry

    chosen = [(i + 1, b) for i, b in enumerate(plan['break'])
              if (b['name'] in only if only else b.get('threads', False) == running)]
    def in_turn(numbered):
        with places:
            return attempt(*numbered)
    with ThreadPoolExecutor(len(chosen) or 1) as pool:
        results = list(pool.map(in_turn, chosen))
    for i, first in enumerate(results):
        if 'broke' in first:
            print(f'{first["name"]} is played once more, alone, because the first try broke: {first["error"]}', flush=True)
            with places:
                results[i] = attempt(*chosen[i], before=first)
    ran = [r for r in results if not r['error']]
    print(f'{sum(bool(r["noticed"]) for r in ran)} of {len(ran)} breaks caught, '
          f'{len(results) - len(ran)} could not be tried')
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('script', type=Path)
    parser.add_argument('plan', type=Path)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--reference', type=Path, required=True, help='the --out folder of a sound run. It may still be coming: a FOLDER.none beside it says that it won\'t')
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--only', action='append', default=[])
    parser.add_argument('--threads', choices=('off', 'regions'), default='off',
                      help='regions: the breaks marked `threads = true`, with pauses at what regions share; --reference was played that way too')
    parser.add_argument('--world', action='append', default=[], help='only this world, when --reference has no other. A break nobody notices there is told as missed')
    parser.add_argument('--every-world', action='store_true', help='count all cases that notice a break')
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True)
    script, setup = twin.load_script(args.script), tomllib.loads(args.setup.read_text())
    script['running'], setup['horizon']['threads'] = args.threads == 'regions', args.threads
    script['case'] = [c for c in script['case'] if args.threads not in c.get('not_with', {}) and (not args.world or c['world'] in args.world)]
    results = run_breaks(script, tomllib.loads(args.plan.read_text()), setup, args.reference, out, args.only,
                         args.every_world, **({'at_once': 2} if script['running'] else {}))
    (out / 'breaks.json').write_text(json.dumps(results, indent=1))
    return 1 if any(not r['noticed'] and not r['error'] for r in results) else 2 if any(r['error'] for r in results) else 0


if __name__ == '__main__':
    sys.exit(main())
