#!/usr/bin/env python3
"""Does Lithostitched make the same land? Both games make 100 chunks from the same data pack and the same seed, and every block, biome and
chest is compared.

    land.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER --packs w1 drip ...
    land.py ... --packs bare --learn     # writes natural-java.json: where the land of the two Minecraft versions differs by itself

packs.py writes the packs, each with one group of what the mod can do. The two versions of Minecraft make a few columns of land differently,
also without the mod. Those are in natural-java.json, and only there anything may differ. LEFT has the few other things, each with its reason.
Ends with 0 when nothing else differs, and with 1 when something does.
"""
import argparse
import collections
import gzip
import hashlib
import json
import os
import struct
import subprocess
import sys
import time
import tomllib
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'twin'))
import servers  # noqa: E402

SEED = '4242'
NATURAL = HERE / 'natural-java.json'
FLAT = {'big', 'mines', 'fill', 'pick'}  # their ground is flat, so nothing at all differs by itself
# What may differ beside natural-java.json: {pack: (blocks at most, things that hold something at most, what has to be in the name of one of the
# two blocks, why)}. Each was tried without the mod too, in Mojang's own 26.4.1 server or in Horizon, or twice in Java.
PLANTS = (30, 2, ('moss', 'grass', 'litter', 'mushroom', 'leaves', 'heart', 'log'), 'Plants beside such a column, which t_plain2 has with only the game\'s own trees')
BEARD = (10, 0, ('stone', 'dirt', 'grass_block', 'water'), 'Under a building one column is a block higher or lower: the two versions round the ground differently')
LEFT = {
    'surface': (1, 0, ('calcite',), 'How steep it is there hangs on the column beside it, which is one of those that differ by themselves'),
    'conditions': (8, 0, ('concrete',), "Horizon's own bug, also without mods: what a chunk puts over the border into the next counts as ground there. See MOD.md"),
    'w1': (3, 0, ('iron_block', 'gold_block'), 'Where veins of two chunks meet, the last one wins. Which one that is also differed between two runs of Java'),
    'b_house': (20, 1, ('grass', 'dirt', 'cobblestone', 'oak_fence', 'jigsaw', 'oak_log', 'poppy'),
                'A pen and a smithy in the same place: the last one wins. Java itself made it both ways, 44 blocks of difference in five starts'),
    'b_wet': (260, 2, ('water', 'dirt_path', 'gravel', 'jigsaw', 'dirt', 'cobblestone', 'spruce_fence'),
              'Water goes on running, and two buildings in each other. Whether three spruce fences join the rock two chunks away also differed between runs of Java. '
              'The oak ones always do'),
    'other': (120, 6, ('chest', 'netherrack', 'nether_brick', 'stone', 'cobweb', 'rail', 'plank', 'fence'),
              "Mojang's own 26.4.1 makes two chests beside each other single ones, and of two buildings in the same place the last one wins, by chance"),
    'fill': (1, 1, ('chest', 'barrel'), 'What a structure picks once for itself also differed between two runs of Java'),
    'pick': (1, 1, ('chest', 'barrel'), 'What a structure picks once for itself also differed between two runs of Java'),
    'vill': (600, 4, ('leaves', 'log', 'hay_block', 'dandelion', 'poppy', 'daisy', 'bluet', 'cornflower', 'door', 'dirt', 'stone', 'water', 'grass', 'tulip'),
             "Trees, flowers, hay and four chests of a village: without the mod Mojang's own two versions differ by as many"),
    **{name: PLANTS for name in ('t_heart', 't_litter', 't_pale', 't_plain2')},
    'jig': BEARD, **{name: BEARD for name in ('bend', 'bury', 'beard_box', 'encapsulate')},
}
# 26.4 writes these down too, or in more words. Beds are no longer among the things that hold something.
NEWER = {'speed_multiplier', 'total_brew_time', 'total_fuel', 'allow_op_features', 'filtered_messages', 'ticks_in_hive'}


def nbt(data):
    at = 0

    def take(form, size):
        nonlocal at
        at += size
        return struct.unpack_from(form, data, at - size)[0]

    def text():
        nonlocal at
        size = take('>H', 2)
        at += size
        return data[at - size:at].decode('utf-8', 'replace')

    def many(form, wide):
        nonlocal at
        size = take('>i', 4)
        at += size * wide
        return struct.unpack_from(f'>{size}{form}', data, at - size * wide)

    simple = {1: ('>b', 1), 2: ('>h', 2), 3: ('>i', 4), 4: ('>q', 8), 5: ('>f', 4), 6: ('>d', 8)}

    def value(kind):
        if kind in simple:
            return take(*simple[kind])
        if kind == 8:
            return text()
        if kind == 9:
            inner, size = take('>b', 1), take('>i', 4)
            return [value(inner) for _ in range(size)]
        if kind == 10:
            out = {}
            while inner := take('>b', 1):
                name = text()
                out[name] = value(inner)
            return out
        return many(*{7: ('b', 1), 11: ('i', 4), 12: ('Q', 8)}[kind])

    take('>b', 1)
    text()
    return value(10)


def chunks(world):
    """{(x, z): its data} of every finished chunk of the overworld."""
    out = {}
    for region in sorted((world / 'dimensions/minecraft/overworld/region').glob('*.mca')):
        data = region.read_bytes()
        for i in range(1024 if len(data) >= 8192 else 0):
            start = (struct.unpack_from('>I', data, 4 * i)[0] >> 8) * 4096
            if not start:
                continue
            size, how = struct.unpack_from('>IB', data, start)
            packed = data[start + 5:start + 4 + size]
            chunk = nbt({1: gzip.decompress, 2: zlib.decompress, 3: bytes}[how](packed))
            if (chunk.get('Status') or chunk.get('status') or '').endswith('full'):
                out[chunk['xPos'], chunk['zPos']] = chunk
    return out


def state(one, usual):
    """A block in one form for both games. 26.4 leaves out what is as usual, so this does for both."""
    if isinstance(one, dict) and '' in one:
        one = one['']
    if isinstance(one, str):
        return one
    name, more = one.get('Name') or one.get('id'), one.get('Properties') or one.get('properties') or {}
    # How far a leaf is from its trunk: the two versions work that out at other moments, also for the game's own trees
    more = ','.join(f'{k}={v}' for k, v in sorted(more.items()) if usual.get(name, {}).get(k) != v and not (k == 'distance' and name.endswith('_leaves')))
    return f'{name}[{more}]' if more else name


def cells(held, count, least):
    """(palette, which of it each cell has, or nothing when all are the same)"""
    palette, data = held['palette'], held.get('data')
    if data is None or len(palette) == 1:
        return palette[:1], None
    bits = max(least, (len(palette) - 1).bit_length())
    each, mask = 64 // bits, (1 << bits) - 1
    return palette, [word >> bits * n & mask for word in data for n in range(each)][:count]


def differing(java, ours, count):
    """The numbers of the cells that differ, with both values."""
    (a, ia), (b, ib) = java, ours
    if a == b and ia == ib:
        return
    for n in range(count):
        x, y = a[ia[n] if ia else 0], b[ib[n] if ib else 0]
        if x != y:
            yield n, x, y


def plainly(held):
    """What a chest, sign or such holds, in one form for both games."""
    if isinstance(held, dict):
        return {k: plainly(v) for k, v in held.items() if k not in NEWER}
    if isinstance(held, list):
        return [plainly(one) for one in held]
    return held


class Biomes:
    """Java 26.1.2 saves one biome for every 4 blocks, and works out each block's own from the nearest of 8 with a bit of chance. 26.4 saves
    each block's own. So this works out Java's."""

    def __init__(self, land):
        self.land, self.saved, self.moved = land, {}, {}
        self.seed = int.from_bytes(hashlib.sha256(struct.pack('<q', int(SEED))).digest()[:8], 'little')
        levels = [s['Y'] for s in next(iter(land.values()))['sections'] if 'biomes' in s]
        self.low, self.high = min(levels) * 4, max(levels) * 4 + 3

    def quart(self, x, y, z):
        y = min(max(y, self.low), self.high)
        key = x >> 2, z >> 2, y >> 2
        if key not in self.saved:
            chunk = self.land.get(key[:2])
            self.saved[key] = next((cells(s['biomes'], 64, 1) for s in chunk['sections'] if s['Y'] == key[2]), None) if chunk else None
        held = self.saved[key]
        return held and held[0][held[1][(y & 3) << 4 | (z & 3) << 2 | x & 3] if held[1] else 0]

    def shift(self, at):
        if at not in self.moved:
            small, value = (1 << 64) - 1, self.seed

            def after(value, more):
                return (value * (value * 6364136223846793005 + 1442695040888963407) + more) & small
            for more in (*at, *at):
                value = after(value, more & small)
            out = []
            for _ in range(3):
                out.append((((value >> 24) % 1024) / 1024 - 0.5) * 0.9)
                value = after(value, self.seed)
            self.moved[at] = out
        return self.moved[at]

    def block(self, x, y, z):
        """The biome of one block, or nothing when that hangs on a chunk that isn't there."""
        x, y, z = x - 2, y - 2, z - 2
        best = None
        for i in range(8):
            corner = tuple((v >> 2) + (i >> bit & 1) for v, bit in ((x, 2), (y, 1), (z, 0)))
            away = [(v & 3) / 4 - (i >> bit & 1) for v, bit in ((x, 2), (y, 1), (z, 0))]
            far = sum((a + b) ** 2 for a, b in zip(away, self.shift(corner)))
            if best is None or far < best[0]:
                best = far, corner
        return self.quart(*best[1])


def compare(java, ours, usual):
    """[(x, y, z, Java's block, ours)], how many biome cells differ, and the block entities that do."""
    blocks, biomes, held, known = [], 0, [], Biomes(java)
    for key in sorted(java.keys() & ours.keys()):
        both = [{s['Y']: s for s in one[key]['sections'] if 'block_states' in s} for one in (java, ours)]
        for level in sorted(both[0].keys() | both[1].keys()):
            pair = [one.get(level) or {'block_states': {'palette': ['minecraft:air']}, 'biomes': {'palette': ['none']}} for one in both]
            kinds = []
            for one in pair:
                palette, which = cells(one['block_states'], 4096, 4)
                kinds.append(([state(p, usual) for p in palette], which))
            blocks += [(key[0] * 16 + (n & 15), level * 16 + (n >> 8), key[1] * 16 + (n >> 4 & 15), x, y) for n, x, y in differing(*kinds, 4096)]
            theirs, mine = (one['biomes'] for one in pair)
            if len(theirs['palette']) > 1 or len(mine['palette']) > 1:  # near a border: 1 in 13 blocks, which is quick enough
                palette, which = cells(mine, 4096, 1)
                for n in range(0, 4096, 13):
                    there = known.block(key[0] * 16 + (n & 15), level * 16 + (n >> 8), key[1] * 16 + (n >> 4 & 15))
                    small = (n >> 10) << 4 | (n >> 6 & 3) << 2 | n >> 2 & 3
                    here = palette[which[n if len(which) == 4096 else small] if which else 0]
                    biomes += there is not None and there != here
            else:
                biomes += theirs['palette'] != mine['palette']
        here = [{(e['x'], e['y'], e['z']): plainly({k: v for k, v in e.items() if k not in ('x', 'y', 'z', 'keepPacked', 'components')})
                 for e in one[key].get('block_entities', []) if e['id'] != 'minecraft:bed'} for one in (java, ours)]
        held += [(*at, here[0].get(at), here[1].get(at)) for at in sorted(here[0].keys() | here[1].keys()) if here[0].get(at) != here[1].get(at)]
    return blocks, biomes, held


def make(server):
    """Makes the land around the world's middle, and gives it back."""
    with server:
        if hasattr(server.rcon, 'socket'):
            server.rcon.socket.settimeout(600)  # Java makes all the land it is asked for before it answers
        server.run('gamerule minecraft:random_tick_speed 0')
        server.run('forceload add -48 -48 47 47')
        for _ in range(240):
            if all('passed' in server.run(f'execute if loaded {x} 0 {z}') for x in (-41, 7, 40) for z in (-41, 7, 40)):
                break
            time.sleep(0.5)
        else:
            raise SystemExit(f'{server.folder.name}: the land wasn\'t there after 2 minutes')
        time.sleep(4)
        if server.engine == 'Java':
            server.run('save-all flush')
    return chunks(server.folder / 'world')


def play(name, args, setup, usual):
    """One pack in both games: what differs."""
    folder = args.out / name
    known = ';'.join(f'{version}={Path(setup[side]["reports"]).parents[1] / "server.jar"}' for side, version in (('java', '26.1.2'), ('horizon', '26.4.1')))
    subprocess.run([sys.executable, str(HERE / 'packs.py'), name, str(folder)], check=True,
                   env={**os.environ, 'LITHO_SERVERS': known, **({'RARE': '5'} if name.startswith('t_') else {})})
    settings = {'properties': {'level-type': 'minecraft:normal', 'level-seed': SEED, 'generate-structures': 'true'}, 'files': {}}
    sides = {}
    for side, kind, more in (('java', servers.JavaServer, {}), ('ours', servers.HorizonServer, {'mods': [], 'engine_path': args.engine, 'threads': args.threads})):
        pack = {str(p.relative_to(folder / side)): p for p in (folder / side).rglob('*') if p.is_file()}

        def write(server, pack=pack):
            for path, file in pack.items():
                to = server.folder / 'world/datapacks/try' / path
                to.parent.mkdir(parents=True, exist_ok=True)
                to.write_bytes(file.read_bytes())
        sides[side] = type(kind.__name__, (kind,), {'write_packs': write})(folder / f'{side}-server', {**setup['java' if side == 'java' else 'horizon'], **settings, **more})
    with ThreadPoolExecutor(2) as pool:
        java, ours = pool.map(make, sides.values())

    def again(number):
        """Where Java makes something else the next time: {place}. Of two buildings in one place the last one wins, and which that is hangs on the threads."""
        other = type(sides['java'])(folder / f'java-server-{number}', {**setup['java'], **settings})
        blocks, _, held = compare(java, make(other), usual)
        return {d[:3] for d in blocks + held}
    return (len(java.keys() & ours.keys()), *compare(java, ours, usual), again)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--engine', required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--packs', nargs='+', required=True)
    parser.add_argument('--threads', choices=('off', 'parallel', 'regions'), default='off', help="how Horizon's server shares the work")
    parser.add_argument('--learn', action='store_true')
    args = parser.parse_args()
    setup, bad = tomllib.loads(args.setup.read_text()), False
    reports = json.loads((Path(setup['horizon']['reports']) / 'blocks.json').read_text())
    usual = {name: next((s.get('properties', {}) for s in block['states'] if s.get('default')), {}) for name, block in reports.items()}
    natural = set(map(tuple, json.loads(NATURAL.read_text()))) if NATURAL.exists() else set()
    for name in args.packs:
        many, blocks, biomes, held, again = play(name, args, setup, usual)
        if args.learn:
            NATURAL.write_text(json.dumps(sorted({(x, z) for x, _, z, *_ in blocks}), separators=(',', ':')) + '\n')
            print(f'{len(blocks)} blocks in {len({(b[0], b[2]) for b in blocks})} columns differ by themselves')
            continue
        by_itself = set() if name in FLAT else natural
        odd, odd_held = ([d for d in all_of if (d[0], d[2]) not in by_itself] for all_of in (blocks, held))
        if name.startswith(('t_', 'b_')):
            # Which of two trees or buildings stood there first hangs on the land around, and that isn't there beyond the last row of chunks.
            odd, odd_held = ([d for d in all_of if -64 <= d[0] < 64 and -64 <= d[2] < 64] for all_of in (odd, odd_held))
        most, most_held, words, why = LEFT.get(name, (0, 0, (), ''))

        def judged():
            unknown = [d for d in odd if words and not any(word in block for word in words for block in d[3:])]
            return many < 100 or biomes or unknown or len(odd) > most or len(odd_held) > most_held
        wrong, chance = judged(), 0
        for number in (2, 3):  # only what Java makes the same every time counts
            if not wrong or many < 100 or biomes:
                break
            by_chance = again(number)
            before = len(odd) + len(odd_held)
            odd, odd_held = ([d for d in all_of if d[:3] not in by_chance] for all_of in (odd, odd_held))
            chance += before - len(odd) - len(odd_held)
            wrong = judged()
        bad |= bool(wrong)
        print(f'{"DIFFERENT" if wrong else "SAME"} {name}: {many} chunks, {len(blocks)} blocks differ, {len(odd)} of them where the land is the same (at most {most}), '
              f'{biomes} biome cells, {len(odd_held)} of the things that hold something (at most {most_held}){": " + why if why else ""}{f". {chance} more that Java itself makes differently from one start to the next" if chance else ""}', flush=True)
        for (x, y), n in collections.Counter((d[3], d[4]) for d in odd).most_common(8):
            print(f'    {n} {x} -> {y}, such as at {next(d[:3] for d in odd if d[3:] == (x, y))}')
        for d in odd_held[:3]:
            print('    ', str(d)[:400])
    return 1 if bad else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    finally:
        servers.kill_all()
