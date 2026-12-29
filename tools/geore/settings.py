#!/usr/bin/env python3
"""Does every setting of GeOre do what it does in Java? For each ore its growth, how many geodes it gets, and its switch.

    settings.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER --part growth
    settings.py ... --part land --worlds 0 1 2 3      # some of the eight worlds
    settings.py ... --part land --java                # lets the original make them too, and writes down what it said

Playing every setting alone would take hours. Here all change at once, and each goes up and down in an order that no other setting has.
So two that got mixed up, or one that does nothing, show at once.

`growth`: both games go through seven rounds in one running world, each with a new settings file. An ore's growth is high in three of them.
`land`: eight new worlds. An ore has many geodes in four of them. In two of the others its number is nearly nothing, and in the last
two its switch is off. What the original does there is in settings-java.json: it takes eight minutes, and its answer is always the same
while its version is, which the file says.
`nether`: the two switches of what grows in the Nether, each off once while the other is on. Both games make that land.
"""
import argparse
import collections
import itertools
import json
import re
import shutil
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import geodes

sys.path.insert(0, str(geodes.REPO / 'tools/twin'))
import servers  # noqa: E402

SAVED = Path(__file__).with_name('settings-java.json')
CONFIG = 'config/geore-common.toml'
ROUNDS, WORLDS = 7, 8
HIGH, LOW = 5.0, 0.01
BLOCKS, SPEED, TICKS = 24, 2000, 30  # of each ore, the random ticks, and for how long
CORNER, SIDE = 1024, 256
NETHER = ('generateQuartzInNetherGeore', 'generateBuddingAncientDebris')
STAGES = ('small_{}_bud', 'medium_{}_bud', 'large_{}_bud', '{}_cluster')


def lines():
    """(the part of the file, the name, the line) of every line."""
    part = ''
    for line in geodes.DEFAULTS.splitlines():
        if found := re.match(r'\s*\[(.+)\]', line):
            part = found[1]
        found = re.match(r'\s*(\w+) = ', line)
        yield part, found[1] if found else None, line


def codes(rounds, high):
    return itertools.combinations(range(rounds), high)


def plain(name):
    return re.sub(r'generate|geore$|_|spawnmultiplier|multiplier', '', name.lower())


def growing():
    """{ore's name in the file: the rounds in which it grows quickly}."""
    return dict(zip((name for part, name, _ in lines() if name and part == 'Balancing.Growth'), codes(ROUNDS, 3)))


def spreading():
    """{ore, as `plain`: the worlds in which it has many geodes}."""
    return {plain(name): code for name, code in zip((name for part, name, _ in lines() if name and part == 'Balancing.GeOreSpawnRate'), codes(WORLDS, WORLDS // 2))}


def growth_file(number):
    fast = growing()
    return '\n'.join(re.sub(r'= .*', f'= {HIGH if number in fast[name] else LOW}', line) if part == 'Balancing.Growth' and name else line for part, name, line in lines()) + '\n'


def land_file(world):
    many, out = spreading(), []
    for part, name, line in lines():
        code = many.get(plain(name)) if name else None
        rest = [n for n in range(WORLDS) if code and n not in code]
        if part == 'Balancing.GeOreSpawnRate' and code:
            line = re.sub(r'= .*', f'= {LOW if world in rest[:2] else HIGH}', line)
        elif name and re.match(r'generate\w+Geore$', name) and 'Nether' not in name:
            assert code, f'{name} has no number of geodes'
            line = re.sub(r'= .*', f'= {"false" if world in rest[2:] else "true"}', line)
        out.append(line)
    return '\n'.join(out) + '\n'


def until(what, ask, seconds=60):
    end = time.time() + seconds
    while not ask():
        if time.time() > end:
            raise servers.ServerError(f'{what} took over {seconds} s')
        time.sleep(0.1)


def growth(make):
    """[{ore: how many steps its buds made} for every round]."""
    ores, out = list(growing()), []
    plant = '\n'.join(f'setblock {x * 3} {-58 + 4 * (n % 8)} {n // 8 * 8 + z * 3} geore:budding_{geodes_name(ore)}' for n, ore in enumerate(ores) for x in range(BLOCKS // 2) for z in range(2))
    with make({CONFIG: growth_file(0), 'world/datapacks/p/pack.mcmeta': '{"pack":{"description":"p","min_format":1,"max_format":9999}}',
               'world/datapacks/p/data/p/function/plant.mcfunction': plant}) as server:
        for rule in ('random_tick_speed 0', 'spawn_mobs false'):
            server.run('gamerule ' + rule)
        server.run('forceload add -16 -16 63 63')
        until('the ground', lambda: 'passed' in server.run('execute if loaded 60 0 60').lower())
        server.freeze()
        for number in range(ROUNDS):
            server.write_files({CONFIG: growth_file(number)})
            time.sleep(3)  # both games look at a changed file by themselves
            server.run('function p:plant')
            server.run(f'gamerule random_tick_speed {SPEED}')
            for _ in range(TICKS):
                server.step()
            server.run('gamerule random_tick_speed 0')
            steps = {}
            for n, ore in enumerate(ores):
                y, z, steps[ore] = -58 + 4 * (n % 8), n // 8 * 8, 0
                for size, stage in enumerate(STAGES, 1):
                    said = re.search(r'\d+', server.run(f'fill -1 {y - 1} {z - 1} {BLOCKS // 2 * 3} {y + 1} {z + 4} minecraft:air replace geore:{stage.replace("{}", geodes_name(ore))}'))
                    steps[ore] += size * int(said[0]) if said else 0
            out.append(steps)
    return out


def geodes_name(ore):
    """An ore's name in the settings file as its blocks say it."""
    return re.sub(r'(?<=[a-z])(?=[A-Z])', '_', ore).lower()


def nether_file(off):
    """Quartz as often as can be, and one switch of the Nether off."""
    return '\n'.join(re.sub(r'= .*', f'= {"false" if name == off else HIGH if part == "Balancing.GeOreSpawnRate" else "true"}', line)
                     if name and (part == 'Balancing.GeOreSpawnRate' or name in NETHER) else line for part, name, line in lines()) + '\n'


def land(make, text, nether=False):
    """{ore: how many blocks of its geodes there are}."""
    server = make({CONFIG: text})
    where = 'execute in minecraft:the_nether run ' if nether else ''
    server.setup['properties'] = {'level-type': 'minecraft:normal'}
    with server:
        for rule in ('random_tick_speed 0', 'spawn_mobs false'):
            server.run('gamerule ' + rule)
        server.run(f'{where}forceload add {CORNER} {CORNER} {CORNER + SIDE - 1} {CORNER + SIDE - 1}')
        for x, z in itertools.product(range(CORNER, CORNER + SIDE, 48), repeat=2):
            until('the land', lambda: 'passed' in server.run(f'{where}execute if loaded {x} 40 {z}').lower(), 300)
        server.run('save-all flush')
        time.sleep(2)
    count = collections.Counter()
    for region in server.folder.glob('world/**/region/*.mca'):
        if 'the_end' not in str(region) and 'DIM1/' not in str(region) and bool(re.search('nether|DIM-1', str(region))) == nether:
            count.update(plain(geodes.ore(block)) for block in geodes.found(region)[0].values() if block.startswith('geore:'))
    shutil.rmtree(server.folder, ignore_errors=True)
    return dict(count)


def many(rows):
    """{ore: in which of these rounds it has a lot}, against the most it has in any."""
    return {ore: [n for n, row in enumerate(rows) if row.get(ore, 0) > max(r.get(ore, 0) for r in rows) * 0.3] for ore in sorted({ore for row in rows for ore in row})}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--engine', required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--part', choices=('growth', 'land', 'nether'), required=True)
    parser.add_argument('--worlds', type=int, nargs='+', default=list(range(WORLDS)))
    parser.add_argument('--java', action='store_true')
    args = parser.parse_args()
    setup, out = tomllib.loads(args.setup.read_text()), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)

    def java(name):
        return lambda files: servers.JavaServer(out / f'java-{name}', setup['java'] | {'files': files})

    def ours(name):
        return lambda files: servers.HorizonServer(out / f'ours-{name}', setup['horizon'] | {'files': files, 'engine_path': args.engine, 'threads': 'off'})
    wrong = []
    if args.part == 'growth':
        with ThreadPoolExecutor(2) as pool:
            here, there = pool.map(lambda one: growth(one('growth')), (ours, java))
        for ore, code in growing().items():
            fast = [many(rows)[ore] if any(row[ore] for row in rows) else [] for rows in (there, here)]
            if fast != [list(code)] * 2:
                wrong.append(f'{ore}: high in rounds {list(code)}, grew quickly in Java in {fast[0]} and here in {fast[1]}: {[r[ore] for r in there]} and {[r[ore] for r in here]}')
        print(f'{len(growing())} ores in {ROUNDS} rounds')
    elif args.part == 'nether':
        with ThreadPoolExecutor(2) as pool:
            here, there = pool.map(lambda one: [land(one(off), nether_file(off), True) for off in NETHER], (ours, java))
        for off, a, b in zip(NETHER, there, here):
            print(f'{off} off: in Java {a}, here {b}')
            if set(a) != set(b):
                wrong.append(f'{off} off')
        if set(there[0]) == set(there[1]) or not all(there):
            print('that land shows nothing')
            return 2
    else:
        version, about = [Path(jar).name for jar in setup['java']['mods']], json.loads(SAVED.read_text()) if SAVED.exists() else {}
        if args.java:
            about = {'original': version, 'settings': [land_file(w) for w in range(WORLDS)], 'worlds': [land(java(w), land_file(w)) for w in range(WORLDS)]}
            SAVED.write_text(json.dumps(about, indent=1) + '\n')
        if about.get('original') != version or about['settings'] != [land_file(w) for w in range(WORLDS)]:
            print(f'{SAVED.name} is from another version or from other settings. Make it again: settings.py --part land --java')
            return 2
        ores = sorted({ore for row in about['worlds'] for ore in row})
        code = {ore: [n for n, row in enumerate(about['worlds']) if ore in row] for ore in ores}  # how many there are is a matter of chance, whether there are any isn't
        with ThreadPoolExecutor(2) as pool:
            here = dict(zip(args.worlds, pool.map(lambda w: land(ours(w), land_file(w)), args.worlds)))
        for world, row in here.items():
            for ore in sorted({*ores, *row}):
                if (ore in row) != (world in code.get(ore, ())):
                    wrong.append(f'world {world}, {ore}: {row.get(ore, 0)} blocks, in Java {about["worlds"][world].get(ore, 0)}')
        unlike = {ore: (list(c), code.get(ore)) for ore, c in spreading().items() if code.get(ore) != list(c)}
        print(f'worlds {args.worlds}, {len(code)} ores. In Java these don\'t grow in this land or don\'t follow their own settings: {unlike}')
    print(*(f'DIFFERENT {line}' for line in wrong), 'different' if wrong else 'the same as Java', sep='\n')
    return bool(wrong)


if __name__ == '__main__':
    try:
        sys.exit(main())
    finally:
        servers.kill_all()
