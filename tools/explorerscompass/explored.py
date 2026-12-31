#!/usr/bin/env python3
"""A data pack brings a new structure to a world that somebody explored before. In land that was saved already it is nowhere, so the
compass has to pass over the places where it would have been.

    explored.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD [--threads regions] [--out FOLDER]

SETUP.toml is the twin run's. The two games don't save equally far around what somebody explored, so they may point to different places.
What has to be the same: that place lies outside the explored land, and the structure really is there. Ends with 0 when both do so.
Fresh eyes found this one. Horizon's own /locate still names a place in the explored land.
"""
import argparse
import json
import sys
import tempfile
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / 'tools/twin'))
import players  # noqa: E402
import servers  # noqa: E402
from bot import string  # noqa: E402

COMPASS = 'explorerscompass:explorerscompass'
FROM, TO = -64, 191  # 256 chunks, the most that one command loads. With these salts each structure has a place of its own in there
LAYERS = {'layers': [{'block': 'minecraft:bedrock', 'height': 1}, {'block': 'minecraft:stone', 'height': 3}], 'biome': 'minecraft:plains'}
SPACING = {'near': 12, 'often': 5}


def pack():
    files = {'pack.mcmeta': {'pack': {'description': 'twin', 'min_format': 1, 'max_format': 9999}}}
    for number, (name, spacing) in enumerate(SPACING.items()):
        files[f'data/twin/worldgen/structure/{name}.json'] = {
            'type': 'minecraft:buried_treasure', 'biomes': 'minecraft:plains', 'spawn_overrides': {}, 'step': 'underground_structures'}
        files[f'data/twin/worldgen/structure_set/{name}.json'] = {
            'placement': {'type': 'minecraft:random_spread', 'spacing': spacing, 'separation': 2, 'salt': 200 + number},
            'structures': [{'structure': f'twin:{name}', 'weight': 1}]}
    return {path: json.dumps(said) for path, said in files.items()}


def until(ask, seconds):
    """What `ask` says as soon as it says something."""
    end = time.time() + seconds
    while time.time() < end:
        if said := ask():
            return said
        time.sleep(.2)
    return None


def found(server, bot, name, what):
    server.run(f'item replace entity {name} weapon.mainhand with {COMPASS}')
    time.sleep(.5)
    bot.send('custom_payload', string('explorerscompass:search') + string(what) + b'\0')

    def place():
        held = (server.data(server.run(f'data get entity {name} SelectedItem'), servers.ENTITY) or [{}])[0].get('components', {})
        if held.get('explorerscompass:compass_state') == 2:
            return held['explorerscompass:found_x'], held['explorerscompass:found_z']
    return until(place, 30)


def chest(server, x, z):
    """Whether the treasure is there, once that chunk is made."""
    server.run(f'forceload add {x} {z}')
    loaded = until(lambda: 'Test passed' in server.run(f'execute if loaded {x} 0 {z}'), 30)
    return loaded and any('Test passed' in server.run(f'execute if block {x + 9} {y} {z + 9} minecraft:chest') for y in range(-64, -56))


def play(game, folder):
    """What isn't right, as lines of text."""
    kind, setup = game
    wrong = []
    with kind(folder, setup) as server:
        server.run(f'forceload add {FROM} {FROM} {TO} {TO}')
        corners = [(x, z) for x in (FROM, TO) for z in (FROM, TO)]
        if not until(lambda: all('Test passed' in server.run(f'execute if loaded {x} 0 {z}') for x, z in corners), 60):
            raise SystemExit('the land was never made')
        server.run('save-all flush')
        time.sleep(1)
        server.stop()
        server.setup['packs'] = {'later': pack()}
        server.write_packs()
        server.launch()
        crowd = players.Players(server, tomllib.loads((REPO / 'tools/twin/scripts/explorerscompass/twin.toml').read_text())['channels'])
        crowd.join(0, 'Anna', [8.5, 100.0, 6.5], 'creative')
        bot, name = crowd.bots[0, 'Anna'], crowd.name(0, 'Anna')
        crowd.settle([bot])
        for what in SPACING:
            place = found(server, bot, name, f'twin:{what}')
            print(f'{kind.__name__}: twin:{what} at {place}', flush=True)
            if not place:
                wrong.append(f'{kind.__name__}: nothing found for twin:{what}')
            elif all(FROM <= at <= TO for at in place):
                wrong.append(f'{kind.__name__}: twin:{what} at {place}, in land that was made before there was such a structure')
            elif not chest(server, *place):
                wrong.append(f'{kind.__name__}: twin:{what} at {place}, and nothing is there')
    return wrong


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument('--setup', type=Path, required=True)
    args.add_argument('--engine', required=True)
    args.add_argument('--threads', default='off')
    args.add_argument('--out', type=Path, help='where the servers go, or a folder that nobody asked for')
    args = args.parse_args()
    setup, out = tomllib.loads(args.setup.read_text()), args.out or Path(tempfile.mkdtemp())
    world = {'properties': {'level-type': 'minecraft:flat', 'generate-structures': 'true', 'allow-flight': 'true', 'generator-settings': json.dumps(LAYERS)}}
    games = {'java': (servers.JavaServer, setup['java'] | world),
             'ours': (servers.HorizonServer, setup['horizon'] | world | {'engine_path': args.engine, 'threads': args.threads})}
    with ThreadPoolExecutor() as pool:
        wrong = [line for lines in pool.map(lambda name: play(games[name], out / name), games) for line in lines]
    print('\n'.join(wrong) or 'Both compasses only point to what is really there')
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main())
