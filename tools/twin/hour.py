#!/usr/bin/env python3
"""An hour of play in a few minutes: does the mod keep memory it never gives back, and does it freeze the server now and then?

    hour.py SPEED.toml --setup SETUP.toml --out FOLDER [--idle GAME] [--only SCENE]

It plays Horizon twice beside each other, with our mod and without it, and lets both clocks go as fast as they can (`/tick sprint`)
for an hour of the game's own time. That is played once on empty ground, and once with each scene of the speed check, so that the mod
has something to do. A scene in speed.toml can say:

    hour = 100               how many copies stand there for this; without it the smallest number that the speed check has
    each_tick = ["..."]      commands that every copy does again in every tick, for what only costs something when it happens
    hour = "why"             this scene shows nothing here

An hour goes in rounds. After each round both games say how much memory they use. The growth is the middle one of the growths between any
two rounds, so one jump doesn't count, and what the game without the mod grows by itself is taken off. While a round goes, the server is
asked something all the time: a freeze is a long silence. A long silence can also be this computer's, so it only counts when the game
without the mod, which goes at the same time, has none like it in most rounds, and when a second play says the same.

What this can't see: something that goes by the real clock and not by game time. That needs a play of a real hour.
Ends with 0, with 1 when the mod keeps memory or freezes the server, and with 2 when it couldn't be played.
"""
import argparse
import json
import statistics
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import room
import speed
from servers import ServerError, end_together
from speed import NotMeasured
from twin import FLOOR, maker

HOUR = 72000  # ticks
ROUNDS, WARM = 12, 2  # and how many rounds it plays first, because every game fills its lists at the start
GROWS = 50  # MB an hour that the mod may add. Ours add 0 to 10, and a planted bug that is hardly worth the name 210
SILENT = 1.8, 40  # a freeze: this many times as long as without the mod, and this many milliseconds more
QUIET = 'quiet'


def scenes(script):
    """{name: scene} of what is played, with nothing on the ground as the first."""
    out = {QUIET: {'name': QUIET, 'do': [], 'copies': [0], 'apart': 2}}
    for scene in script.get('scene', []):
        if not isinstance(scene.get('hour'), str):
            out[scene['name']] = {**scene, 'copies': [scene.get('hour', min(scene['copies']))]}
    return out


def growth(memory):
    """MB an hour, as the middle one of the growths between any two rounds."""
    pairs = [(memory[j] - memory[i]) / (j - i) for i in range(len(memory)) for j in range(i + 1, len(memory))]
    return statistics.median(pairs) * ROUNDS


def each_tick(server, scene, copies, with_mod):
    """Lets every copy do its commands again in every tick, from a data pack."""
    if not scene.get('each_tick') or not with_mod and 'plain_do' in scene:
        return
    side, _, packs = speed.pack({**scene, 'do': scene['each_tick'], 'plain_do': scene['each_tick']}, copies, with_mod)
    lines = [f'execute positioned 0 {FLOOR + 1} 0 run {line}' for name, text in packs['speed'].items() if name.endswith('.mcfunction') for line in text.split('\n')]
    server.write_files({'world/datapacks/hour/pack.mcmeta': '{"pack":{"description":"hour","min_format":1,"max_format":9999}}',
                        'world/datapacks/hour/data/hour/function/t.mcfunction': '\n'.join(lines) + '\n',
                        'world/datapacks/hour/data/minecraft/tags/function/tick.json': '{"values":["hour:t"]}'})
    server.run('reload')


def play(started, scene, copies, with_mod):
    """(MB after every round, the longest silence of every round in milliseconds, how many seconds the hour took)."""
    server, parts, _ = started
    server.run('tick unfreeze')
    for part in range(parts if copies else 0):
        if 'nknown' in (said := server.run(f'execute positioned 0 {FLOOR + 1} 0 run function speed:p{part}')):
            raise NotMeasured(said)
    each_tick(server, scene, copies, with_mod)
    ticks, memory, silences, began = HOUR // ROUNDS, [], [], 0
    for number in range(-WARM, ROUNDS):
        began = began or number == 0 and time.time()
        until = server.game_time() + ticks
        server.run(f'tick sprint {ticks}')
        last, longest = time.perf_counter(), 0.0
        while server.game_time() < until:
            now = time.perf_counter()
            longest, last = max(longest, now - last), now
        time.sleep(0.6)  # a sprint that just ended gives back what only it needed
        if number >= 0:
            memory.append(speed.memory(server))
            silences.append(round(longest * 1000))
    return memory, silences, round(time.time() - began)


def freezes(ours, without):
    """Whether most rounds with the mod have a silence that the same round without it doesn't have."""
    a, b = statistics.median(ours), statistics.median(without)
    return a > b * SILENT[0] and a - b > SILENT[1]


def both(setup, scene, folder):
    """One hour of a scene with our mod and without it, beside each other."""
    copies = scene['copies'][0]

    def one(side):
        with_mod = side == 'ours'
        server = None
        try:
            started = speed.start(maker(setup, 'horizon' if with_mod else 'without'), scene, copies, with_mod, folder / side)
            server = started[0]
            return play(started, scene, copies, with_mod)
        finally:
            if server:
                server.stop()
    with room.place('server'), room.place('server'), ThreadPoolExecutor(2) as pool:
        began = time.time()
        return dict(zip(('ours', 'without'), pool.map(one, ('ours', 'without')))) | {'seconds': time.time() - began}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('script', type=Path)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--idle', type=Path, help='the game with a mod in it that does nothing, to compare with; else the plain game')
    parser.add_argument('--only', action='append', help='play this scene')
    args = parser.parse_args()
    setup, out = tomllib.loads(args.setup.read_text()), args.out.resolve()
    out.mkdir(parents=True)
    setup['without'] = {**setup['horizon'], 'plain': str(args.idle or setup['horizon']['plain'])}
    there = scenes(tomllib.loads(args.script.read_text()))
    if unknown := set(args.only or ()) - set(there):
        raise SystemExit(f'no scene has that name: {", ".join(sorted(unknown))}')
    rows, failed = [], False
    for number, (name, scene) in enumerate((n, s) for n, s in there.items() if not args.only or n in args.only):
        row, seconds = {'scene': name}, 0  # without waiting for a place on this computer
        try:
            for again in range(2):
                said = both(setup, scene, out / f'{number}-{again}')
                ours, without = said['ours'], said['without']
                seconds += said['seconds']
                more = growth(ours[0]) - max(0, growth(without[0]))
                row |= {'grows': round(more), 'memory': ours[0], 'memory_without': without[0], 'silences': ours[1], 'silences_without': without[1], 'took': ours[2]}
                row['freezes'] = freezes(ours[1], without[1])
                print(f'{name}: {more:.0f} MB an hour more than without the mod ({ours[0][0]} to {ours[0][-1]} MB, without it {without[0][0]} to {without[0][-1]}). '
                      f'Longest silence of a round: {statistics.median(ours[1]):.0f} ms, without it {statistics.median(without[1]):.0f}. {ours[2]} s', flush=True)
                if not row['freezes'] and more <= GROWS:
                    break
            row['verdict'] = 'freezes' if row['freezes'] else 'grows' if more > GROWS else 'fine'
            failed |= row['verdict'] != 'fine'
        except (NotMeasured, ServerError) as error:
            print(f'Not played: {name}: {error}', flush=True)
            row['verdict'] = 'not played'
        rows.append(row | {'all': round(seconds)})
    (out / 'hour.json').write_text(json.dumps(rows, indent=1))
    return 1 if failed else 2 if any(r['verdict'] == 'not played' for r in rows) or not rows else 0


if __name__ == '__main__':
    end_together()
    sys.exit(main())
