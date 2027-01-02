#!/usr/bin/env python3
"""Does the mod put the same things in new land? For every mod whose original adds ores, plants, trees or buildings.

    new_land.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--notes MOD.toml]

The original's own files say where something of it can be: in which biomes and as which building. Java is asked where the nearest of each is,
both games make the land there, and a bigger stretch of each dimension too. Then it compares

- every block of the mod, place by place, and what is in it
- where the mod's buildings stand, and every block inside them

Minecraft draws a plant's or an ore's luck by its place in the list of all of them, and the newer game has more in that list. So ours plays
with a data pack that takes those out, or a mod's ores would all lie elsewhere though nobody did anything wrong. What still isn't in the
same place is a mistake, and it says whether there are as many and as high, chunk by chunk.
What the files name and Java never made isn't tested, and then it ends with 2. `tools/twin/ordinary/MOD.toml` can say why that's right:

    [[no_land]]
    names = ["mymod:coal_geode"]
    why = "switched off as players get it"

    [[elsewhere]]  # it may be in other places, but there have to be as many and as high
    names = ["mymod:berry_bush"]
    why = "the original draws its places by the clock"

Where ours differs on purpose, as the pack owner decided, that can hide everything beside it. Such a file is then played as the original has it, in our
game only, and the rest is compared:

    [[land_as_original]]
    file = "data/mymod/tags/worldgen/biome/has_ice.json"
    text = '{"replace": true, "values": []}'
    why = "D106: the original names a tag that is gone, so its ice never comes up"

Ends with 0 when it is the same, 1 when not, 2 when something couldn't be looked at.
"""
import argparse
import collections
import io
import json
import math
import re
import sys
import time
import tomllib
import zipfile
from concurrent.futures import ThreadPoolExecutor
from fnmatch import fnmatchcase
from pathlib import Path

import land
import old_world
import servers
from until import NotDone, until

SEED = '424242'
DIMENSIONS = 'minecraft:overworld', 'minecraft:the_nether', 'minecraft:the_end'
STRETCH = {'minecraft:overworld': (64, 64, 16), 'minecraft:the_nether': (64, 64, 12), 'minecraft:the_end': (80, 80, 12)}  # the End's outer islands
AROUND, BUILDING = 8, 6  # chunks of land around the nearest such biome or building
SPOTS = 12  # different biomes and buildings that are looked for
SAME_PLACES = .97  # of the mod's blocks have to be exactly where Java has them. Where two things want one place, chance decides in Java too
SURE = 4.5  # times as far apart as chance brings them
FEW = 10  # separate places where one game has it and the other has none at all: that isn't chance any more
NEAR = 1000, -4000, 6000  # where it begins to look for the nearest
HIGHER = 2  # blocks that a building may stand higher or lower
ALIKE = .9  # of the blocks inside a building. The ground around it differs a little between the two versions
NOT_MODS = 'minecraft', 'neoforge', 'c', 'forge', 'common'


def words(value):
    """Every text in some JSON."""
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for one in value.values():
            yield from words(one)
    elif isinstance(value, list):
        for one in value:
            yield from words(one)


class Original:
    """What the original's files say about land."""
    def __init__(self, jars):
        self.files, self.spaces, self.blocks = {}, set(), set()
        for jar in jars:
            with zipfile.ZipFile(jar) as inside:
                for name in inside.namelist():
                    if found := re.fullmatch(r'assets/([^/]+)/blockstates/(.+)\.json', name):
                        self.blocks.add(':'.join(found.groups()))
                    found = re.fullmatch(r'data/([^/]+)/(worldgen/(?:biome|configured_feature|placed_feature|structure)|neoforge/biome_modifier)/(.+)\.json', name)
                    if found:
                        try:
                            self.files[found[2].rpartition('/')[2], f'{found[1]}:{found[3]}'] = json.loads(inside.read(name))
                        except ValueError:  # the game leaves it out too
                            pass
        self.blocks = {one for one in self.blocks if one.partition(':')[0] not in NOT_MODS}
        self.spaces = {one.partition(':')[0] for one in self.blocks} | {name.partition(':')[0] for _, name in self.files} - set(NOT_MODS)

    def of(self, kind):
        return {name: said for (one, name), said in self.files.items() if one == kind}

    def biomes(self):
        """{what a biome has to be: the features that go there}, in the words that /locate takes."""
        out = collections.defaultdict(list)
        for said in self.of('biome_modifier').values():
            features = said.get('features')
            if not features or 'remove' in said.get('type', ''):
                continue
            chosen = said.get('biomes')
            some = [chosen] if isinstance(chosen, str) else [one for one in chosen if isinstance(one, str)][:3] if isinstance(chosen, list) else ['#minecraft:is_overworld']
            for one in some:
                out[one] += [features] if isinstance(features, str) else features
        for name, said in self.of('biome').items():
            if name.partition(':')[0] not in NOT_MODS:
                out[name] += [one for step in said.get('features', []) for one in ([step] if isinstance(step, str) else step)]
        return dict(out)

    def grows(self):
        """{feature: the mod's blocks that it is made of}, of those that some biome gets."""
        placed, made, out = self.of('placed_feature'), self.of('configured_feature'), {}

        def blocks(said, seen=()):
            found = set()
            for word in words(said):
                if word in self.blocks:
                    found.add(word)
                for more in (placed, made):
                    if word in more and (id(more), word) not in seen:
                        found |= blocks(more[word], (*seen, (id(more), word)))
            return found
        for feature in {one for some in self.biomes().values() for one in some}:
            out[feature] = blocks(placed.get(feature, {}))
        return out


GAMES = re.compile(r'data/minecraft/(worldgen/biome/[a-z_]+|tags/block/(\w+_replaceables?|replaceable\w*|base_stone_\w+|features_cannot_replace))\.json')


def game_of(reports):
    """The game's own biomes, and its lists of what ores and such may replace: {name: what its file says}."""
    with zipfile.ZipFile(Path(reports).parents[1] / 'server.jar') as outer:
        inner = next(name for name in outer.namelist() if re.match(r'META-INF/versions/.*\.jar$', name))
        with zipfile.ZipFile(io.BytesIO(outer.read(inner))) as game:
            return {name: json.loads(game.read(name)) for name in game.namelist() if GAMES.fullmatch(name)}


def as_before(java, ours):
    """A data pack for the newer game without the plants and such that the older one doesn't have, and the names of those. Ores may replace what
    they did in the older one too: 26.4 took tuff away from them, the game's own ores included."""
    def named(biomes):
        return {one for said in biomes.values() for step in said.get('features', []) for one in ([step] if isinstance(step, str) else step)}
    new, files = named(ours) - named(java), {}
    for name, said in ours.items():
        if 'values' in said:
            if gone := [one for one in java.get(name, said)['values'] if one not in said['values']]:
                files[name] = json.dumps({'values': gone})
            continue
        left = [step if isinstance(step, str) else [one for one in step if one not in new] for step in said['features']]
        if left != said['features']:
            files[name] = json.dumps({**said, 'features': left})
    return {'as_before': {'pack.mcmeta': '{"pack":{"description":"twin","min_format":1,"max_format":9999}}', **files}}, sorted(new)


def nearest(java, ours, kind, name):
    """(dimension, chunk x, chunk z) of the nearest one, or None when no dimension has it. Of buildings one where both games have it: in land of a
    kind that only the newer one knows, ours has none."""
    found = []
    for near in NEAR:
        for dimension in DIMENSIONS:
            asked = f'execute in {dimension} positioned {near} 64 {near} run locate {kind} {name}'
            said = [re.search(r'\[(-?\d+), (?:~|-?\d+), (-?\d+)\]', server.run(asked)) for server in ((java, ours) if kind == 'structure' else (java,))]
            if said[0]:
                found.append((dimension, int(said[0][1]) >> 4, int(said[0][2]) >> 4))
                if len(said) == 1 or said[1] and said[1].groups() == said[0].groups():
                    return found[-1]
                break
        else:
            return None
    return found[0]


def places(java, ours, original):
    """{what it is there for: (dimension, first chunk x, first chunk z, how many each way)}, and the names of what Java found nowhere."""
    found, nowhere, dimensions = {}, [], set()
    asked = [*(('biome', one, AROUND) for one in sorted(original.biomes())), *(('structure', one, BUILDING) for one in sorted(original.of('structure')))]
    for kind, name, size in asked[:SPOTS]:
        spot = nearest(java, ours, kind, name)
        if spot is None:
            nowhere.append(name)
            continue
        dimensions.add(spot[0])
        found[name] = spot[0], spot[1] - size // 2, spot[2] - size // 2, size
    nowhere += [name for _, name, _ in asked[SPOTS:]]
    if original.biomes():
        found |= {f'a stretch of {dimension}': (dimension, *STRETCH[dimension]) for dimension in DIMENSIONS if dimension in dimensions}
    return found, nowhere


def make(server, spots):
    """Makes the land of these spots."""
    if hasattr(server.rcon, 'socket'):
        server.rcon.socket.settimeout(600)  # Java makes all the land it is asked for before it answers
    server.run('gamerule random_tick_speed 0')
    for dimension, x, z, size in spots:
        server.run(f'execute in {dimension} run forceload add {x * 16} {z * 16} {(x + size) * 16 - 1} {(z + size) * 16 - 1}')
    for dimension, x, z, size in spots:
        left = [(cx, cz) for cx in range(x, x + size) for cz in range(z, z + size)]

        def there():
            while left and 'passed' in server.run(f'execute in {dimension} if loaded {left[-1][0] * 16} 0 {left[-1][1] * 16}'):
                left.pop()
            return not left
        until(there, f'the land of {dimension} at {x} {z} was made', 240)
    server.run('save-all flush')


def folder_of(server, dimension):
    name, world = dimension.partition(':')[2], server.folder / 'world'
    old = {'overworld': world / 'region', 'the_nether': world / 'DIM-1/region', 'the_end': world / 'DIM1/region'}[name]
    return next((one for one in (world / 'dimensions/minecraft' / name / 'region', old) if one.exists()), old)


class Land(dict):
    """{(dimension, chunk x, chunk z): a chunk}. One is only taken apart when somebody asks for it: that takes a while, and most have nothing of the mod."""
    def __getitem__(self, at):
        if isinstance(data := super().__getitem__(at), bytes):
            self[at] = data = old_world.nbt(data)
        return data

    def with_any(self, spaces):
        """The chunks that hold something whose name begins so."""
        marks = [f'{space}:'.encode() for space in spaces]
        return [(at, self[at]) for at in sorted(self) if isinstance(data := super(Land, self).__getitem__(at), dict) or any(mark in data for mark in marks)]


def read(server, spots):
    """The land of these spots, when all of it was saved."""
    out, wanted = Land(), {(d, cx, cz) for d, x, z, size in spots for cx in range(x, x + size) for cz in range(z, z + size)}

    def saved():
        for dimension, rx, rz in {(d, cx >> 5, cz >> 5) for d, cx, cz in wanted - out.keys()}:
            try:
                there = old_world.region(folder_of(server, dimension) / f'r.{rx}.{rz}.mca')
            except (OSError, ValueError, StopIteration):
                continue
            for d, cx, cz in sorted(wanted - out.keys()):
                if (d, cx >> 5, cz >> 5) == (dimension, rx, rz) and (data := there.get(f'chunk {cx & 31} {cz & 31}')):
                    if b'minecraft:full' in data:
                        out[d, cx, cz] = data
        return not wanted - out.keys()
    until(saved, 'the land was saved', 60, .5)
    return out


def cells(chunk):
    """Every section of a chunk: (how high, its 4096 blocks as the game saved them)."""
    for section in chunk['sections']:
        if 'block_states' in section:
            yield section['Y'] * 16, old_world.cells(section['block_states'], *old_world.CELLS['block_states'])


def own_blocks(chunks, spaces):
    """{(dimension, x, y, z): name} of every block of the mod. Without its words: the two games leave out other ones, and the twin run compares those."""
    out = {}
    for (dimension, cx, cz), chunk in chunks.with_any(spaces):
        for low, blocks in cells(chunk):
            named = {one: land.word(one).partition('[')[0] for one in set(blocks)}
            if any(name.partition(':')[0] in spaces for name in named.values()):
                for n, one in enumerate(blocks):
                    if named[one].partition(':')[0] in spaces:
                        out[dimension, cx * 16 + (n & 15), low + (n >> 8), cz * 16 + (n >> 4 & 15)] = named[one]
    return out


def buildings(chunks, spaces):
    """{(building, dimension, chunk x, chunk z): [the box of each part]}"""
    out = {}
    for (dimension, cx, cz), chunk in chunks.with_any(spaces):
        for name, start in (chunk.get('structures') or {}).get('starts', {}).items():
            if name.partition(':')[0] in spaces and start.get('id') != 'INVALID':
                out[name, dimension, cx, cz] = [list(part['BB']) for part in start.get('Children', []) if 'BB' in part]
    return out


def inside(chunks, dimension, boxes):
    """{place: name} of every block in these boxes, as far as the land is there."""
    out = {}
    for cx, cz in sorted({(x, z) for a, _, c, d, _, f in boxes for x in range(a >> 4, (d >> 4) + 1) for z in range(c >> 4, (f >> 4) + 1)}):
        if (dimension, cx, cz) not in chunks:
            continue
        chunk = chunks[dimension, cx, cz]
        for low, blocks in cells(chunk):
            for a, b, c, d, e, f in boxes:
                for y in range(max(b, low), min(e, low + 15) + 1):
                    for z in range(max(c, cz * 16), min(f, cz * 16 + 15) + 1):
                        for x in range(max(a, cx * 16), min(d, cx * 16 + 15) + 1):
                            out[x, y, z] = land.word(blocks[(y - low) * 256 + (z & 15) * 16 + (x & 15)]).partition('[')[0]
    return out


def apart(java, ours):
    """How far two lists of numbers, one for each chunk, are from each other, in steps of what chance does."""
    count = len(java)
    a, b = sum(java) / count, sum(ours) / count
    spread = sum((n - a) ** 2 for n in java) + sum((n - b) ** 2 for n in ours)
    return abs(a - b) * count / math.sqrt(max(spread, 1))


def compare(java, ours, chunks, elsewhere=()):
    """[what is wrong], and [what is only said], about the mod's own blocks. `chunks`: those that both games made. `elsewhere`: the names of what
    may be in other places, as long as there is as much of it and as high."""
    wrong, said, names = [], [], sorted({*java.values(), *ours.values()})
    for name in names:
        here, there = ({at for at, one in blocks.items() if one == name} for blocks in (java, ours))
        same = len(here & there)
        if same >= SAME_PLACES * max(len(here), len(there)) or max(len(here), len(there)) - same <= 2:
            said.append(f'{name}: {len(here)} in Java, {len(there)} in ours, {same} in the same place')
            continue

        def each(blocks, band=None):
            found = collections.Counter((d, x >> 4, z >> 4) for d, x, y, z in blocks if band is None or y // 16 == band)
            return [found[one] for one in chunks]
        bands = sorted({y // 16 for _, _, y, _ in here | there})
        far = {'in all': apart(each(here), each(there)), **{f'from {band * 16} to {band * 16 + 15} high': apart(each(here, band), each(there, band)) for band in bands}}
        most = max(far, key=far.get)
        line = f'{name}: {len(here)} in Java, {len(there)} in ours, {same} in the same place'
        areas = len({(d, x // 48, y // 48, z // 48) for d, x, y, z in here ^ there})
        if far[most] > SURE or not (here and there) and areas >= FEW:
            wrong.append(f'{line}. {most} that is {far[most]:.1f} times what chance does')
        else:
            (said if any(fnmatchcase(name, one) for one in elsewhere) else wrong).append(f'{line}. As many and as high as in Java, as far as chance can tell')
    return wrong, said


def compare_buildings(java, ours, chunks_java, chunks_ours, elsewhere=()):
    wrong, said = [], []
    for one in sorted(java.keys() | ours.keys()):
        name = f'{one[0]} in {one[1]} at chunk {one[2]} {one[3]}'
        if one not in java or one not in ours:
            wrong.append(f'{name}: only in {"Java" if one in java else "ours"}')
            continue
        here, there = java[one], ours[one]
        up = there[0][1] - here[0][1] if here and there else 0  # the ground can be a little higher in the newer version
        a, b = inside(chunks_java, one[1], here), inside(chunks_ours, one[1], there)
        both = [(at, higher) for at in a if (higher := (at[0], at[1] + up, at[2])) in b]
        same = sum(a[at] == b[higher] for at, higher in both) / max(1, len(both))
        line = f'{name}: {len(here)} parts in Java, {len(there)} in ours{f" and {up} higher" if up else ""}, {same:.1%} of {len(both)} blocks the same'
        fine = len(here) == len(there) and abs(up) <= HIGHER and len(both) >= ALIKE * len(a)
        (said if fine and (same >= ALIKE or any(fnmatchcase(one[0], name) for name in elsewhere)) else wrong).append(line)
    return wrong, said


def newer_land(chunks_java, chunks_ours):
    """The chunks where ours has a biome that the older game doesn't know: all of its land is another there, and nothing can be compared."""
    def biomes(chunk):
        return {land.word(one) if not isinstance(one, str) else one for section in chunk['sections'] for one in section.get('biomes', {}).get('palette', ())}
    known = collections.Counter(one for at in chunks_java for one in biomes(chunks_java[at]))
    return {at for at in chunks_ours if any(one.startswith('minecraft:') and one not in known for one in biomes(chunks_ours[at]))}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--engine', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--notes', type=Path)
    args = parser.parse_args()
    setup = tomllib.loads(args.setup.read_text())
    original = Original(setup['java']['mods'])
    if not original.biomes() and not original.of('structure'):
        print('The original adds nothing to new land.')
        return 0
    said_of_it = tomllib.loads(args.notes.read_text()) if args.notes and args.notes.exists() else {}
    notes, elsewhere = said_of_it.get('no_land', []), [name for one in said_of_it.get('elsewhere', []) for name in one['names']]
    same = {'properties': {'level-type': 'minecraft:normal', 'level-seed': SEED, 'generate-structures': 'true'}, 'files': {}}
    args.out.mkdir(parents=True, exist_ok=True)
    began = time.time()
    pack, new = as_before(game_of(setup['java']['reports']), game_of(setup['horizon']['reports']))
    print(f'Left out of our game, because the older one doesn\'t know it: {", ".join(new) or "nothing"}', flush=True)
    for one in said_of_it.get('land_as_original', []):
        pack['as_before'][one['file']] = one['text']
        print(f'Played as the original has it: {one["file"]}, because {one["why"]}', flush=True)
    with servers.JavaServer(args.out / 'java', {**setup['java'], **same}) as java, \
            servers.HorizonServer(args.out / 'ours', {**setup['horizon'], **same, 'engine_path': args.engine, 'mods': [], 'packs': {**setup['horizon'].get('packs', {}), **pack}}) as ours, ThreadPoolExecutor(2) as pool:
        found, nowhere = places(java, ours, original)
        for what, spot in found.items():
            print(f'  {what}: {spot[3]} by {spot[3]} chunks of {spot[0]} from {spot[1]} {spot[2]}', flush=True)
        spots = sorted(set(found.values()))

        def made(server):
            make(server, spots)
            return read(server, spots)
        chunks_java, chunks_ours = pool.map(made, (java, ours))
    for at in (newer := newer_land(chunks_java, chunks_ours)):
        del chunks_java[at], chunks_ours[at]
    blocks = [own_blocks(chunks, original.spaces) for chunks in (chunks_java, chunks_ours)]
    wrong, said = compare(*blocks, sorted(chunks_java), elsewhere)
    stand = [buildings(chunks, original.spaces) for chunks in (chunks_java, chunks_ours)]
    more_wrong, more_said = compare_buildings(*stand, chunks_java, chunks_ours, elsewhere)
    came = {*blocks[0].values(), *(one[0] for one in stand[0])}
    missing = {*nowhere, *(f'{feature} ({", ".join(sorted(made_of - came))})' for feature, made_of in original.grows().items() if made_of and not made_of & came),
               *(original.of('structure').keys() - came)}
    left = sorted(one for one in missing if not any(fnmatchcase(one.partition(' ')[0], name) for note in notes for name in note['names']))
    for line in said + more_said:
        print('SAME     ', line)
    for line in wrong + more_wrong:
        print('DIFFERENT', line)
    for one in left:
        print('NEVER CAME UP in Java, so nothing is known about it:', one)
    print(f'{len(chunks_java)} chunks of land{f" without {len(newer)} of a kind that the older game does not have" if newer else ""}, {len(said + more_said)} the same, {len(wrong + more_wrong)} different, {len(left)} never came up. {time.time() - began:.0f} seconds')
    return 1 if wrong or more_wrong else 2 if left or not said + more_said else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except NotDone as error:
        print(error)
        sys.exit(2)
    finally:
        servers.kill_all()
