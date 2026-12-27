#!/usr/bin/env python3
"""How long a tick takes in both games, without the mod and with it, for one, many and very many copies of a scene.

    speed.py SCRIPT.toml --setup SETUP.toml --out FOLDER

SCRIPT.toml has one `[[scene]]` or more:

    name = "..."             what it shows
    copies = [100, 1000]     how many copies stand there; a new world for each, about 4 minutes
    apart = 2                blocks between two copies, which are placed in a square on a flat world
    do = ["..."]             the commands that make one copy, at its own place
    plain_do = ["..."]       instead of `do` without the mod, for a scene of the mod's own things: something of the
                             game itself that is as close as it gets
    count = "item"           a kind of entity that must still be there at the end, once for each copy
    dimensions, files        as in a world of the twin run

Instead of scenes it can say `nothing = "why"`, for a mod that does nothing by itself.

The game itself says how long its ticks take (`/tick query`). Only one server runs at a time, and a busy computer makes
the numbers worthless, so then nothing is measured. The report is `speed.md` in the folder, `speed.json` for a program.
Ends with 0, with 1 when the mod costs clearly more than it does in Java, and with 2 when nothing could be measured.
"""
import argparse
import json
import re
import statistics
import subprocess
import sys
import time
import tomllib
from pathlib import Path

from servers import ServerError, end_together
from twin import FLOOR, maker

WARM = 20  # seconds the scene runs first: Java compiles what it runs often, Horizon fills its lists
READINGS, EVERY = 5, 5.2  # and how many seconds apart. One covers the last 100 ticks, which are 5 seconds
BUSY = 0.35  # part of the processor other programs may use at most
CLEARLY = 1.5, 1.0  # the mod costs clearly more than in Java: this many times as much, and this many milliseconds more
TICK = 50  # milliseconds there are for one


class NotMeasured(RuntimeError):
    pass


def others_use(seconds=2):
    def now():
        numbers = [int(n) for n in Path('/proc/stat').read_text().split('\n', 1)[0].split()[1:]]
        return sum(numbers), numbers[3] + numbers[4]
    before = now()
    time.sleep(seconds)
    after = now()
    return 1 - (after[1] - before[1]) / (after[0] - before[0])


def memory(server):
    """MB that the server's processes really use: all that run in its folder."""
    total = 0
    for here in Path('/proc').glob('[0-9]*/cwd'):
        try:
            if here.readlink() == server.folder:
                total += int(re.search(r'VmRSS:\s+(\d+)', (here.parent / 'status').read_text())[1])
        except (OSError, TypeError):
            continue
    if total < 50_000:
        raise NotMeasured(f'the server seems to use {total} kB, so its processes were not found')
    return round(total / 1024)


def pack(scene, copies, with_mod):
    side = int(copies ** 0.5 + 0.999)
    do = scene['do'] if with_mod else scene.get('plain_do', scene['do'])
    lines = [f'execute positioned ~{(i % side - side // 2) * scene["apart"]} ~ ~{(i // side - side // 2) * scene["apart"]} run {c}'
             for i in range(copies) for c in do]
    parts = [lines[i:i + 10000] for i in range(0, len(lines), 10000)]  # a function has a limit
    files = {f'data/speed/function/p{i}.mcfunction': '\n'.join(part) for i, part in enumerate(parts)}
    return side, len(parts), {'speed': files | {
        'pack.mcmeta': '{"pack":{"description":"speed","min_format":1,"max_format":9999}}'}}


def query(answer):
    found = re.search(r'Average time per tick: ([\d.]+)ms.*?P95: ([\d.]+)ms.*?P99: ([\d.]+)ms', answer, re.S)
    if not found:
        raise NotMeasured(f'no times in {answer!r}')
    return tuple(map(float, found.groups()))


def measure(make, scene, copies, with_mod, folder):
    side, parts, packs = pack(scene, copies, with_mod)
    if (busy := others_use()) > BUSY:
        raise NotMeasured(f'other programs use {busy:.0%} of the processor')
    world = {'files': scene.get('files', {}), 'properties': {}}
    server = make(world, with_mod, folder)
    server.setup['packs'] = packs  # a twin run without the mod has none, but this scene needs its own there too
    server.QUICK = ()  # here a run is long enough for Java's best code
    with server:
        reach = side * scene['apart'] // 2 + 16
        for rule in ('spawn_mobs false', 'doMobSpawning false', 'advance_weather false', 'doWeatherCycle false'):
            server.run('gamerule ' + rule)
        for x in range(-reach, reach + 1, 240):  # /forceload takes 256 chunks at a time
            for z in range(-reach, reach + 1, 240):
                server.run(f'forceload add {x} {z} {min(x + 239, reach)} {min(z + 239, reach)}')
        deadline = time.time() + 120
        for x, z in ((-reach, -reach), (reach, reach), (0, 0)):
            while 'not loaded' in server.run(f'execute positioned {x} {FLOOR} {z} run data get block ~ ~ ~').lower():
                if time.time() > deadline:
                    raise NotMeasured('the ground never loaded')
                time.sleep(0.5)
        empty = memory(server)
        for part in range(parts):
            if 'nknown' in (said := server.run(f'execute positioned 0 {FLOOR + 1} 0 run function speed:p{part}')):
                raise NotMeasured(said)
        time.sleep(WARM)
        report = server.engine == 'Horizon' and server.run(f'horizon-report {int(READINGS * EVERY)}')
        readings = []
        for _ in range(READINGS):
            time.sleep(EVERY)
            readings.append(query(server.run('tick query')))
        used = memory(server)
        if kind := scene.get('count'):
            there = len(re.findall('has the following entity data', server.run(f'execute as @e[type={kind}] run data get entity @s Pos')))
            if there != copies:
                raise NotMeasured(f'{there} of {copies} were left at the end')
        if report:
            time.sleep(1.5)
    parts = sorted(folder.glob('reports/*.hzperf'))
    return {'mean': statistics.median(r[0] for r in readings), 'p99': statistics.median(r[2] for r in readings),
            'worst': max(r[2] for r in readings), 'memory': used, 'memory_empty': empty,
            'where': str(parts[-1]) if parts else ''}


def slowest(reader, capture, mod):
    """What Horizon's own reader says about a capture: the parts of a tick, and the functions that take the most time."""
    if not reader or not capture:
        return 'Nothing: Horizon\'s reader for its captures (`--reader`) or the capture is missing.'
    done = subprocess.run([reader, 'summary', capture], capture_output=True, text=True)
    if done.returncode:
        raise NotMeasured(f'horizon-perf: {done.stderr[-500:]}')
    kept, on = [], False
    for line in done.stdout.splitlines():
        on = line.startswith(('tick phases', 'hot functions', 'by entity type', 'by block type')) or on and line.startswith(' ')
        if on:
            kept.append(re.sub(r' +\[\w:[^]]*\]$', '', line)[:140])
    if mod:
        done = subprocess.run([reader, 'query', 'hot', '--by', 'total', '--match', mod, '--limit', '8', capture], capture_output=True, text=True)
        found = json.loads(done.stdout)['rows'] if not done.returncode else []
        kept.append("the mod's own functions" + ('' if found else ': too quick to be seen'))
        kept += [f'  {row["full"].rpartition(f"{mod}::")[2][:48]:48} {row["self"]:8.2f} {row["total"]:13.2f}' for row in found]
    return '\n'.join(kept)


def judge(row):
    """`cost` is what the mod adds. Less than nothing is noise."""
    cost = {game: max(0.0, row[game]['mean'] - row[f'{game}_plain']['mean']) for game in ('java', 'port')}
    times, more = CLEARLY
    slower = cost['port'] > cost['java'] * times and cost['port'] - cost['java'] > more
    too_long = row['port']['mean'] > TICK >= row['java']['mean']
    return cost, 'slower' if slower or too_long else 'fine'


def table(rows):
    lines = ['| Scene | Copies | Java | Java with the mod | Horizon | Horizon with our mod | The mod costs, Java / ours | Slowest ticks, Java / ours | Memory, Java / ours |',
             '|---|---|---|---|---|---|---|---|---|']
    for r in rows:
        lines.append(f'| {r["scene"]} | {r["copies"]} | {r["java_plain"]["mean"]:.1f} ms | {r["java"]["mean"]:.1f} ms | '
                     f'{r["port_plain"]["mean"]:.1f} ms | {r["port"]["mean"]:.1f} ms | {r["cost"]["java"]:.1f} / {r["cost"]["port"]:.1f} ms'
                     f'{" **slower**" if r["verdict"] == "slower" else ""} | {r["java"]["p99"]:.1f} / {r["port"]["p99"]:.1f} ms | '
                     f'{r["java"]["memory"]} / {r["port"]["memory"]} MB |')
    return '\n'.join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('script', type=Path)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--mod', help="its id, to name the mod's own functions")
    parser.add_argument('--reader', type=Path, help="Horizon's own program horizon-perf, which names the slowest parts")
    args = parser.parse_args()
    setup, out = tomllib.loads(args.setup.read_text()), args.out.resolve()
    out.mkdir(parents=True)
    sides = {'java_plain': ('java', False), 'java': ('java', True), 'port_plain': ('horizon', False), 'port': ('horizon', True)}
    rows = []
    try:
        for number, scene in enumerate(tomllib.loads(args.script.read_text())['scene']):
            for copies in scene['copies']:
                row = {'scene': scene['name'], 'copies': copies}
                for side, (engine, with_mod) in sides.items():
                    row[side] = measure(maker(setup, engine), scene, copies, with_mod, out / f'{number}-{copies}' / side)
                    print(f'{scene["name"]}, {copies}, {side}: {row[side]["mean"]:.2f} ms, {row[side]["memory"]} MB', flush=True)
                row['cost'], row['verdict'] = judge(row)
                rows.append(row)
        where = slowest(args.reader, rows[-1]['port']['where'], args.mod)
    except (NotMeasured, ServerError) as error:
        print(f'Not measured: {error}')
        return 2
    last = rows[-1]
    (out / 'speed.md').write_text(f'{table(rows)}\n\nWhere Horizon spends its time in the last scene with our mod:\n\n```text\n'
                                  f'{where}\n```\n')
    (out / 'speed.json').write_text(json.dumps(rows, indent=1))
    print((out / 'speed.md').read_text())
    return 1 if any(r['verdict'] == 'slower' for r in rows) else 0


if __name__ == '__main__':
    end_together()
    sys.exit(main())
