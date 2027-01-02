#!/usr/bin/env python3
"""Real land and the list of biomes, in Java and in ours: things no script of the twin run can say.

    land.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--part search] [--part list] [--threads regions]

search: a player looks for biomes from several places in each dimension, with Search for Next. The place, the points looked at and all the
        places found have to be the same, and all of it together may not take longer than in Java.
list:   what the server tells a player who uses the compass, with several settings. Minecraft 26.4.1 has biomes that 26.1.2 hasn't: those
        are left out, and named.
SETUP.toml is the twin run's. Both games play beside each other. About two minutes for each part.
"""
import argparse
import json
import re
import struct
import sys
import threading
import time
import tomllib
import traceback
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / 'tools/twin'))
import players  # noqa: E402
import servers  # noqa: E402
from bot import string  # noqa: E402

MOD, SEED = 'naturescompass', '424242'
CHANNELS = [[1, f'{MOD}:{name}', MOD, way] for name, way in (('search', 0), ('search_for_next', 0), ('teleport', 0), ('sync', 1))]
# (dimension, where the player is, biomes to look for, how often to search for the next one)
SEARCHES = [
    ('overworld', (8, 90, 8), ('desert', 'jungle', 'mushroom_fields', 'cherry_grove', 'deep_dark', 'lush_caves', 'warm_ocean'), 1),
    ('overworld', (-5000, 200, 3000), ('plains', 'ice_spikes', 'badlands', 'dripstone_caves', 'river'), 2),
    ('the_nether', (8, 100, 8), ('warped_forest', 'soul_sand_valley', 'basalt_deltas', 'plains'), 1),
    ('the_end', (8, 100, 8), ('end_highlands', 'small_end_islands', 'the_end'), 1),
]
SETTINGS = {
    'as it comes': {},
    'left out and with levels': {'biomeBlacklist': '["minecraft:*ocean*", "minecraft:?esert", "gone:*"]', 'defaultXpLevels': 2, 'maxNextSearches': 7,
                                 'perBiomeXpLevels': '["minecraft:deep_dark,3", "minecraft:*jungle*,1", "minecraft:plains,9", "minecraft:river,0", "nothing"]'},
    'no teleport': {'allowTeleport': 'false', 'maxNextSearches': 0},
}
# Two dimensions more, and a biome that is hidden by the tag
PACK = {
    'pack.mcmeta': {'pack': {'description': 'land', 'min_format': 1, 'max_format': 9999}},
    'data/twin/dimension/squares.json': {'type': 'minecraft:the_end', 'generator': {'type': 'minecraft:noise', 'settings': 'minecraft:end', 'biome_source': {
        'type': 'minecraft:checkerboard', 'biomes': ['minecraft:plains', 'minecraft:the_void', 'minecraft:jungle'], 'scale': 3}}},
    'data/twin/dimension/one.json': {'type': 'minecraft:overworld', 'generator': {'type': 'minecraft:noise', 'settings': 'minecraft:overworld', 'biome_source': {
        'type': 'minecraft:fixed', 'biome': 'minecraft:desert'}}},
    'data/c/tags/worldgen/biome/hidden_from_locator_selection.json': {'values': ['minecraft:taiga']},
}


class Reader:
    def __init__(self, data):
        self.data, self.at = data, 0

    def take(self, form):
        value, = struct.unpack_from(form, self.data, self.at)
        self.at += struct.calcsize(form)
        return value

    def short(self):
        """A number as Minecraft packs it."""
        out = shift = 0
        while True:
            byte = self.take('>B')
            out |= (byte & 127) << shift
            shift += 7
            if byte < 128:
                return out

    def text(self):
        size = self.short()
        self.at += size
        return self.data[self.at - size:self.at].decode()


def told(data, ours):
    """What the message to the player says. Ours counts its lists in Horizon's way, and has each biome's tags at its end."""
    read = Reader(data)
    count = read.short if ours else lambda: read.take('>i')
    out = {'can teleport': read.take('>?'), 'next searches': read.take('>i'), 'free levels': read.take('>?'), 'biomes': []}
    for _ in range(count()):
        name = read.text()
        where = [read.text() for _ in range(count())]
        out['biomes'].append([name, sorted(where), read.take('>i')])
        if ours:
            for _ in range(count()):
                read.text()
    if read.at != len(data):
        raise ValueError(f'{len(data) - read.at} bytes too many')
    out['biomes'].sort()  # Java's own order is another one at each start, and the screen sorts them
    return out


class Game:
    def __init__(self, server):
        self.server, self.ours = server, server.engine == 'Horizon'
        self.players = players.Players(server, CHANNELS)
        for rule in ('advance_time false', 'spawn_mobs false', 'random_tick_speed 0'):
            server.run(f'gamerule {rule}')
        self.players.join(0, 'Anna', (8.5, 200, 8.5), 'spectator')
        self.bot, self.name = self.players.bots[0, 'Anna'], self.players.name(0, 'Anna')
        self.lists = []
        self.bot.messages = {f'{MOD}:sync': lambda data: self.lists.append(told(data, self.ours)) or ('list', len(data))}
        server.run(f'item replace entity {self.name} weapon.mainhand with {MOD}:{MOD}')

    def compass(self):
        said = self.server.run(f'data get entity {self.name} Inventory[0].components')
        return {key: re.sub(r'\s+', '', value) for key, value in re.findall(r'"?naturescompass:(\w+)"?: ((?:\[(?:\[[^\]]*\],? ?)*\])|[^,}]+)', said)}

    def send(self, what, data=b''):
        self.bot.send('custom_payload', string(f'{MOD}:{what}') + data)

    def ask(self, what, data=b'', limit=60):
        """Until the search is over: (what the compass says, seconds). Its answer always differs from what the compass said before."""
        before, begin = self.compass(), time.time()
        self.send(what, data)
        while (now := self.compass()) == before or now.get('compass_state') == '1':
            if time.time() > begin + limit:
                raise TimeoutError(f'{what} has no answer: {now}')
            time.sleep(0.02)
        return now, time.time() - begin

    def search(self, biome, place):
        x, y, z = place
        self.server.run(f'item replace entity {self.name} weapon.mainhand with {MOD}:{MOD}')
        return self.ask('search', string(f'minecraft:{biome}') + struct.pack('>Q', (x & 0x3ffffff) << 38 | (z & 0x3ffffff) << 12 | y & 0xfff))

    def again(self):
        return self.ask('search_for_next')


def searches(game, out):
    seconds = 0
    for dimension, (x, y, z), biomes, times in SEARCHES:
        game.server.run(f'execute in minecraft:{dimension} run tp {game.name} {x}.5 {y} {z}.5')
        game.bot.wait(lambda x=x, z=z: abs(game.bot.position[0] - x) < 1 and abs(game.bot.position[2] - z) < 1, 'way to its place')
        time.sleep(1)
        for biome in biomes:
            name = f'{biome} from {x} {y} {z} in {dimension}'
            for n in range(1 + times):
                says, took = game.again() if n else game.search(biome, (x, y, z))
                out[f'{name}, search {n + 1}'] = says
                seconds += took
                if says.get('compass_state') != '2':
                    break
    out['seconds'] = seconds


def the_list(game, out):
    for mode in ('survival', 'creative'):
        for level in ('deop', 'op'):
            game.server.run(f'gamemode {mode} {game.name}')
            game.server.run(f'{level} {game.name}')
            before = len(game.lists)
            game.bot.use()
            game.bot.wait(lambda before=before: len(game.lists) > before, 'list')
            out[f'{mode}, {level}'] = game.lists[-1]


def play(kind, setup, folder, job, out):
    try:
        with kind(folder, setup) as server:
            job(Game(server), out)
    except Exception as error:
        traceback.print_exc(limit=-3)
        out['stopped'] = f'{kind.__name__}: {error!r}'


def both(args, setup, name, job, world):
    """The same in both games beside each other."""
    results = {}, {}
    java = threading.Thread(target=play, args=(servers.JavaServer, setup['java'] | world, args.out / f'{name}-java', job, results[0]))
    ours = threading.Thread(target=play, args=(servers.HorizonServer, setup['horizon'] | world | {
        'mods': [], 'threads': args.threads, 'engine_path': str(args.engine.resolve())}, args.out / f'{name}-ours', job, results[1]))
    for one in (java, ours):
        one.start()
    for one in (java, ours):
        one.join()
    (args.out / f'{name}.json').write_text(json.dumps(results, indent=1))
    return results


def compare(java, ours, say):
    """How many answers differ. No answers at all is one too."""
    wrong = 0 if java else 1
    for name in {**java, **ours}:
        a, b = java.get(name), ours.get(name)
        if a != b or name == 'stopped':
            wrong += 1
            if isinstance(a, dict) and isinstance(b, dict):  # only what differs in it
                a, b = ({key: [row for row in value if row not in other[key]] if key == 'biomes' else value
                         for key, value in one.items() if value != other.get(key)} for one, other in ((a, b), (b, a)))
            say(f'DIFFERENT {name}\n  Java: {a}\n  ours: {b}')
    return wrong


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('--setup', required=True, type=Path)
    ask.add_argument('--engine', required=True, type=Path)
    ask.add_argument('--out', required=True, type=Path)
    ask.add_argument('--part', action='append', choices=['search', 'list'])
    ask.add_argument('--threads', default='off')
    args = ask.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    setup, wrong = tomllib.loads(args.setup.read_text()), 0
    parts = args.part or ['search', 'list']
    if 'search' in parts:
        java, ours = both(args, setup, 'search', searches, {'properties': {'level-type': 'minecraft:normal', 'level-seed': SEED, 'generate-structures': 'false', 'allow-flight': 'true'}})
        times = java.pop('seconds', 0), ours.pop('seconds', 0)
        wrong += compare(java, ours, print)
        found = sum(one.get('compass_state') == '2' for one in java.values() if isinstance(one, dict))
        print(f'{len(java)} searches, {found} of them found something. All together Java {times[0]:.1f} s, ours {times[1]:.1f} s')
        if not found or found == len(java):
            wrong += 1
            print('PROVES NOTHING: Java has to find some biomes and not others')
        if times[1] > times[0] * 1.1 + 1:
            wrong += 1
            print('SLOWER than in Java')
    if 'list' in parts:
        for name, values in SETTINGS.items():
            files = {f'config/{MOD}-common.toml': '[General]\n' + ''.join(f'{key} = {value}\n' for key, value in values.items())}
            java, ours = both(args, setup, f'list {name}', the_list, {'properties': {}, 'files': files, 'packs': {'land': {key: json.dumps(value) for key, value in PACK.items()}}})
            known = {row[0] for one in java.values() if isinstance(one, dict) for row in one['biomes']}
            hidden = {}
            for one in ours.values():
                if isinstance(one, dict):
                    hidden |= {row[0]: None for row in one['biomes'] if row[0] not in known}
                    one['biomes'] = [row for row in one['biomes'] if row[0] in known]
            wrong += compare(java, ours, print)
            print(f'{name}: {len(known)} biomes in the list. Only in ours: {", ".join(hidden) or "none"}')
    print('the same as in Java' if not wrong else f'{wrong} things differ')
    return bool(wrong)


if __name__ == '__main__':
    sys.exit(main())
