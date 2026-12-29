#!/usr/bin/env python3
"""Do the settings of Get It Together, Drops! do what they do in Java, over all they can be, and changed while the world runs?

    settings.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER

Both games get 26 values one after the other through the ordinary settings file, which each reads again by itself. After each, three pairs
of drops fall: one just within the radius, one just outside, and one pair above each other. What is left of them has to be the same.
A value that comes out different is tried once more with more time, because a busy computer reads the file later.
"""
import argparse
import re
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'twin'))
import servers  # noqa: E402

CONFIG = 'config/getittogetherdrops-server.toml'
VALUES = [(radius, high) for radius in (0.5, 1.5, 3, 8, 16, 31, 33, 64, 99, 101, 200, 350, 500) for high in ('true', 'false')]
TICKS = 45  # a drop looks around every 40


def left(server, *at):
    """How many drops there are after a while when one falls at each of these places."""
    server.run('kill @e[type=item]')
    for x, y in at:
        server.run(f'summon item {x + 0.5} {y} 0.5 {{Item:{{id:"minecraft:dirt",count:1}},Motion:[0.0d,0.0d,0.0d],NoGravity:1b}}')
    until = server.game_time() + TICKS
    server.run(f'tick sprint {TICKS}')
    while server.game_time() < until:
        pass
    return len(re.findall('has the following entity data', server.run('execute as @e[type=item] run data get entity @s Pos')))


def answer(server, value, wait):
    radius, high = value
    file = server.folder / CONFIG
    text = re.sub(r'checkY = \w+', f'checkY = {high}', re.sub(r'radius = [\d.]+', f'radius = {float(radius)}', file.read_text()))
    server.write_files({CONFIG: text})
    time.sleep(wait)
    return left(server, (0, -59), (radius + 0.2, -59)), left(server, (0, -59), (radius + 0.4, -59)), left(server, (0, -59), (0.3, -59 + min(radius, 60) + 0.15))


def ready(server):
    server.run('gamerule spawn_mobs false')
    for x in range(-16, 560, 240):
        server.run(f'forceload add {x} -16 {min(x + 239, 560)} 16')
    end = time.time() + 120
    while any('passed' not in server.run(f'execute if loaded {x} -60 0').lower() for x in (-10, 200, 400, 540)) or not (server.folder / CONFIG).exists():
        if time.time() > end:
            raise servers.ServerError('the ground or the settings file never came')
        time.sleep(0.1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--engine', required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    setup = tomllib.loads(args.setup.read_text())
    args.out.mkdir(parents=True, exist_ok=True)
    out = args.out.resolve()
    with servers.JavaServer(out / 'java', setup['java']) as java, \
            servers.HorizonServer(out / 'ours', setup['horizon'] | {'engine_path': args.engine, 'threads': 'off'}) as ours, ThreadPoolExecutor(2) as pool:
        list(pool.map(ready, (java, ours)))
        there, here = pool.map(lambda one: {value: answer(one, value, 2) for value in VALUES}, (java, ours))
        for value in VALUES:
            if there[value] != here[value]:
                there[value], here[value] = pool.map(lambda one, value=value: answer(one, value, 8), (java, ours))
    wrong = [value for value in VALUES if there[value] != here[value]]
    print(f'{len(VALUES)} values, and Java gave {len(set(there.values()))} different answers')
    for radius, high in wrong:
        print(f'DIFFERENT radius = {radius}, checkY = {high}: {there[radius, high]} drops left in Java and {here[radius, high]} here')
    print('different' if wrong else 'the same as Java')
    return bool(wrong) or (2 if len(set(there.values())) < 2 else 0)


if __name__ == '__main__':
    try:
        sys.exit(main())
    finally:
        servers.kill_all()
