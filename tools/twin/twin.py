#!/usr/bin/env python3
"""The twin run: the Java original and our port play one script, one tick at a time.

    twin.py run SCRIPT.toml --setup SETUP.toml --out FOLDER [--only NAME] [--java-runs 2]

    twin.py breaks SCRIPT.toml BREAKS.toml --setup SETUP.toml --reference FOLDER --out FOLDER

Every script is played by: Java with the mod (twice or more), Java without it, Horizon with the
port, and Horizon without it. README.md says what each run is for and how to read the answer.
"""
import argparse
import hashlib
import itertools
import json
import threading
import re
import shutil
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import breaks
import compare
import players
import servers
import snbt
from serverlog import crashes, new_complaints, ways_of_ending
from rcon import RconError
from servers import BLOCK, DONE, ENTITY, THREADS, HorizonServer, JavaServer, ServerError, end_together

FIRE = {'lit_time_remaining': 400, 'cooking_time_spent': 200}  # what goes on in an oven while nobody counts the ticks, and by how many it may be off
SPACING = 64  # blocks between two cases, so they never touch
FAR = 2048  # and with the clock running, so that Horizon gives each case's ground a thread of its own
JOIN, SPLIT = 320, 520  # how far apart two players' regions are sure to join, and to split
BESIDE = 112  # further than anything a case does, and most of its ground is loaded anyway
FLIGHT = 5  # blocks a move; the games send back a player who gets further than 10 in one tick
PORT_RUNS = 3  # how often a port plays everything with the clock running. `breaks` tells whether that is enough
PLAYS = PORT_RUNS  # how often every situation that can notice a mistake with several threads plays it: as often as the check plays the pauses
BATCH = 8  # cases played at once with the clock running: each has two players or more
LASTS = 160  # ticks a script is stretched to at least, so that regions join and split twice under it
PATIENCE = 60  # seconds a world waits for that on a slow computer, where new land keeps the regions from it
REOPEN = 'reopen'  # the way of playing in which the world is saved and reopened halfway through every case
WAKING = 100  # ticks from saving a world to going on with the script, however long the reopened world ran by itself
AFTER = 45  # ticks a reopened world gets after its last case: things at rest only look around every 40
SETTLED = 1.5  # seconds a running world gets once nobody flies any more, before it is read
FLOOR = -61  # the top of a flat world's grass; things stand at y = -60
CANARY = 'twin_canary'
SCORES = 'twindone'  # the scoreboard that says which lists of commands got to their end, with regions on
DIMENSIONS = 'minecraft:overworld', 'minecraft:the_nether', 'minecraft:the_end'
JAVA_MORE = 4  # further plays of the original for a situation where chance decides, to know more of what chance can do
# How far apart two games may be with the clock running, where Java too is a bit different each time
CLOSE = {'x': 6, 'y': 2, 'z': 6, 'age': 400, 'pickup delay': 400}
FOREVER = {'Age': -32768, 'PickupDelay': 32767}
ALONE = 'reload', 'stop', 'tick ', '!', 'op ', 'deop ', 'kick ', 'ban', 'pardon', 'whitelist ', 'save-'  # these can't be in a list that the game does at once
ONLY_ASKS = 'data get ', 'execute if ', 'execute unless ', 'scoreboard players get ', 'time query '
REFUSED = 'Unknown or incomplete', 'Incorrect argument', 'Expected ', '<--[HERE]', 'not loaded'
WATCHES = ('entities', 'block', 'command', 'player', 'menu', 'heard', 'items')


class ScriptError(ValueError):
    pass


def load_script(path):
    script = tomllib.loads(Path(path).read_text())
    worlds = {w['name']: w for w in script.get('world', [])}
    names = set()
    for case in script.get('case', []):
        if case['name'] in names:
            raise ScriptError(f'two cases are called {case["name"]!r}')
        names.add(case['name'])
        if case.get('world') not in worlds:
            raise ScriptError(f'{case["name"]}: no world called {case.get("world")!r}')
        for grid in case.get('grid', []):
            # one command at every point of a box, such as all of a village
            case.setdefault('watch', []).extend(
                'command ' + grid['command'].format(x=x, y=y, z=z)
                for x, y, z in itertools.product(grid['x'], grid['y'], grid['z']))
        if not case.get('watch'):
            raise ScriptError(f'{case["name"]}: nothing to watch')
        if 'expect' not in case and not case.get('expect_text'):
            raise ScriptError(f'{case["name"]}: say what the original should do (expect)')
        for watch in case['watch']:
            if watch.partition(' ')[0] not in WATCHES or ' ' not in watch:
                raise ScriptError(f'{case["name"]}: cannot watch {watch!r}')
        if case['ticks'] not in case.get('read', [case['ticks']]):
            raise ScriptError(f'{case["name"]}: the last tick has to be read')
        if len({step['at'] for step in case.get('step', [])}) != len(case.get('step', [])):
            raise ScriptError(f'{case["name"]}: two steps at the same tick, so one would be lost')
        for step in case.get('step', []):
            if not 0 < step['at'] < case['ticks']:
                raise ScriptError(f'{case["name"]}: a step is outside the case\'s ticks')
        if case.get('ticks', 0) < 1:
            raise ScriptError(f'{case["name"]}: ticks must be 1 or more')
        if set(case.get('not_with', {})) - {'parallel', 'regions', REOPEN}:
            raise ScriptError(f'{case["name"]}: not_with takes parallel, regions or reopen')
        if not isinstance(case.get('cannot_tell', 'x'), str) or not case.get('cannot_tell', 'x'):
            raise ScriptError(f'{case["name"]}: cannot_tell takes a reason')
        for key in ('may_fail', 'nothing_left', 'can_not_read'):
            if not isinstance(case.get(key, 'x'), str) or not case.get(key, 'x').strip():
                raise ScriptError(f'{case["name"]}: {key} takes a reason')
        if 'stop_loses' in case and (set(case['stop_loses']) != {'items', 'why'} or not case['stop_loses']['items'] or not case['stop_loses']['why'].strip()):
            raise ScriptError(f'{case["name"]}: stop_loses takes the items that there are in all, and why')
        if any(set(one) != {'says', 'why'} or not one['says'].strip() or not one['why'].strip() for one in case.get('never', [])):
            raise ScriptError(f'{case["name"]}: never takes a part of the question and why the answer is never yes')
        if 'order_may_differ' in case and set(case['order_may_differ']) != {'row', 'why'}:
            raise ScriptError(f'{case["name"]}: order_may_differ takes the row of PORT.md it is in, and why')
        for one in case.get('on_purpose', []):
            if set(one) != {'watch', 'port', 'row', 'why'} or one['watch'] not in case['watch']:
                raise ScriptError(f'{case["name"]}: on_purpose takes one of its own watches, what the port gives, the row of PORT.md it is in, and why')
        case.setdefault('plain', script.get('plain', True))
        try:
            players.check(case)
        except ValueError as error:
            raise ScriptError(f'{case["name"]}: {error}') from error
    if not names:
        raise ScriptError('no cases')
    # Every case keeps its own ground, also when only some are played: what a command finds can depend on it, such as
    # whether another region holds the world's middle. The first case of a world stands in the middle.
    taken = {}
    for case in sorted(script['case'], key=lambda c: bool(c.get('alone'))):
        case['slot'] = taken[case['world']] = taken.get(case['world'], -1) + 1
    script['worlds'] = worlds
    return script


def label_uuid(slot, number):
    return f'[I;{0x7717},{slot},0,{number}]'


def masked(value, patterns):
    """Text without what `patterns` match, such as the time of day, however deep it is."""
    if isinstance(value, dict):
        return {k: masked(v, patterns) for k, v in value.items()}
    if isinstance(value, list):
        return [masked(v, patterns) for v in value]
    if isinstance(value, str):
        for pattern in patterns:
            value = re.sub(pattern, '', value)
    return value


def fill(command, slot, labels, people=(), spacing=SPACING):
    """Puts each thing's fixed UUID where the script says `@@name@@`, a player's name for a player,
    and a plain number where it says `@@x+4@@`: that far from the case's own spot, for data that
    can't hold a `~`."""
    parts = command.split('@@')
    for i in range(1, len(parts), 2):
        place = re.fullmatch(r'([xyz])([+-]\d+)', parts[i])
        if place:
            parts[i] = str({'x': slot * spacing + 8, 'y': FLOOR + 1, 'z': 8}[place[1]] + int(place[2]))
            continue
        if parts[i] in people:
            parts[i] = players.Players.name(slot, parts[i])
            continue
        labels.setdefault(parts[i], len(labels) + 1)
        parts[i] = label_uuid(slot, labels[parts[i]])
    return ''.join(parts)


def label_all(case):
    """A number for every name in a script's situation. The lists are written before the game starts, so it can't be the order
    in which they are met."""
    labels, people = {}, case.get('players', ())
    for command in [*case.get('before', []), *case.get('do', []), *(c for s in case.get('step', []) for c in s['do']), *case['watch']]:
        for name in command.split('@@')[1::2]:
            if name not in people and not re.fullmatch(r'[xyz][+-]\d+', name):
                labels.setdefault(name, len(labels) + 1)
    return labels


def lists(case):
    """Everything a situation does: {name of the list: its commands}."""
    return {'before': case.get('before', []), 'do': case.get('do', []), **{f'tick{step["at"]}': step['do'] for step in case.get('step', [])}}


def sends(command):
    """Sends things to another dimension. Horizon only does that when the console itself asks for exactly this."""
    return re.match(r'execute in \S+ run tp @e', command) is not None


def alone(command):
    return command.startswith(ALONE) or sends(command)


def parts(commands):
    """A list in pieces: [(number of the first command, [commands])]. Neighbours that the game can do at once stay together."""
    out = []
    for n, command in enumerate(commands):
        if out and not alone(command) and not alone(out[-1][1][-1]):
            out[-1][1].append(command)
        else:
            out.append((n, [command]))
    return out


def noting(slot, name, number, command):
    """The command, so that the game itself writes down whether it worked."""
    return f'execute store success storage {DONE} s{slot}.{name}_{number} byte 1 run {command}'


def command_lists(cases, spacing, regions=False):
    """A data pack with a function for every piece of a list. One command takes Horizon a tick, and so does a whole function."""
    files = {'pack.mcmeta': json.dumps({'pack': {'description': 'the lists of the twin run', 'min_format': [88, 0], 'max_format': [9999, 0]}})}
    for case in cases:
        slot, labels = case['slot'], label_all(case)
        for name, commands in lists(case).items():
            for first, some in parts(commands):
                if regions and not alone(some[0]):  # what a region stores is lost, but not a score that it sets
                    lines = [fill(c, slot, labels, case.get('players', ()), spacing) for c in some]
                    files[f'data/twinlist/function/s{slot}/{name}_{first}_regions.mcfunction'] = '\n'.join(
                        [*lines, f'scoreboard players set s{slot}_{name}_{first} {SCORES} 1', ''])
                if len(some) > 1:
                    lines = [noting(slot, name, first + i, fill(c, slot, labels, case.get('players', ()), spacing)) for i, c in enumerate(some)]
                    files[f'data/twinlist/function/s{slot}/{name}_{first}.mcfunction'] = '\n'.join([*lines, noting(slot, name, f'{first}_end', 'time query gametime'), ''])
    return files


def in_words(value):
    """An item's own data as part of a name in a reading, where dots and brackets mean something else."""
    return json.dumps(value, sort_keys=True).translate(str.maketrans('[].*?', '()_+!'))


def count_items(stacks, total):
    """Adds up stacks as {item: how many}, with what is inside boxes, bundles and the like. Those with a name, enchantments
    or other data of their own also count under all of that."""
    if isinstance(stacks, list):
        for one in stacks:
            count_items(one, total)
    elif isinstance(stacks, dict):
        if isinstance(stacks.get('id'), str) and 'count' in stacks:
            total[stacks['id']] = total.get(stacks['id'], 0) + stacks['count']
            if stacks.get('components'):
                whole = f'{stacks["id"]} with {in_words(stacks["components"])}'
                total[whole] = total.get(whole, 0) + stacks['count']
        for key, value in stacks.items():
            if isinstance(value, (dict, list)) and key != 'minecraft:custom_data':
                count_items(value, total)
    return total


def about(value, how):
    return {'about': round(value, 2), 'within': CLOSE[how]}


def at_rest(entities, middle):
    """What is left of some things when the clock ran: all that isn't chance in Java too. `around` can be, see judge()."""
    items = [e for e in entities if isinstance(e.get('Item'), dict)]

    def many(chosen, by=None):
        out = {}
        for e in chosen:
            out[key] = out.get(key := by(e) if by else 'all', 0) + e.get('Item', {}).get('count', 1)
        return out
    out = {'all': count_items(entities, {}) or len(entities),
           'stacks': sorted((e.get('Item', {}).get('count', 1) for e in entities), reverse=True),
           'in': many(entities, lambda e: e['in'].removeprefix('minecraft:'))}
    if items:
        out |= {'never despawn': many(e for e in items if e.get('Age') == FOREVER['Age']), 'nobody can pick up': many(e for e in items if e.get('PickupDelay') == FOREVER['PickupDelay']),
                'only for': many((e for e in items if 'Owner' in e), lambda e: in_words(e['Owner']))}
    if entities:
        out['around'] = {f'{end} {axis}': about(pick(e['Pos'][i] for e in entities) - middle[i], axis)
                         for i, axis in enumerate('xyz') for end, pick in (('least', min), ('most', max))}
        for name, key in (('age', 'Age'), ('pickup delay', 'PickupDelay')):
            if numbers := [e[key] for e in items if e.get(key, FOREVER[key]) != FOREVER[key]]:
                out['around'] |= {f'least {name}': about(min(numbers), name), f'most {name}': about(max(numbers), name)}
    return out


class Player:
    """Plays the cases of one world on one running server."""

    def __init__(self, server, world, with_mod, running=False):
        self.server, self.world, self.with_mod = server, world, with_mod
        self.running, self.reopens = running is True, running == REOPEN
        self.spacing = FAR if self.running else SPACING
        self.never_ended = set()

    def at(self, slot, command):
        x = slot * self.spacing + 8
        return f'execute positioned {x} {FLOOR + 1} 8 run {command}'

    def ready(self, script, cases):
        """Loads every case's ground and does what the cases want done before the clock stops."""
        self.script, self.strays = script, set()
        self.players = players.Players(self.server, script.get('channels', []))
        run = self.server.run
        if self.server.regions:
            run(f'scoreboard objectives add {SCORES} dummy')
        for rule in ('doMobSpawning false', 'spawn_mobs false', 'doWeatherCycle false',
                     'advance_weather false', 'randomTickSpeed 0', 'random_tick_speed 0',
                     'show_advancement_messages false'):
            run('gamerule ' + rule)  # the names changed between versions; the unknown ones do nothing
        for case in cases:
            x = case['slot'] * self.spacing
            run(f'forceload add {x - 16} -16 {x + 31} 31')
        deadline = time.time() + 120
        for slot in (case['slot'] for case in cases):
            while True:
                run(self.at(slot, f'summon marker ~ ~ ~ {{Tags:["{CANARY}"]}}'))
                found = run(self.at(slot, f'execute if entity @e[tag={CANARY},distance=..2]'))
                run(f'kill @e[tag={CANARY}]')
                if 'passed' in found.lower():
                    break
                if time.time() > deadline:
                    raise ServerError(f'the ground of case {slot} never loaded')
                time.sleep(0.1)
        for case in cases:
            self.do(case, 'before')
        time.sleep(1)
        if self.running:
            return
        # A frozen server still tells every player something each tick, and throws out one who can't
        # keep up with it.
        self.rate = 100 if any(case.get('players') for case in cases) else 1000
        self.server.freeze(self.rate)
        time.sleep(0.5)

    def check_ticking(self, slots):
        """An item in every case must age by one each tick, or nothing the cases show means anything."""
        for slot in slots:
            self.server.run(self.at(
                slot, 'summon item ~ ~20 ~12 {Item:{id:"minecraft:barrier",count:1},NoGravity:1b,'
                      f'Tags:["{CANARY}"],Motion:[0.0d,0.0d,0.0d]}}'))
        for _ in range(60):
            before = self._canary_ages(len(slots))
            self.server.step()
            self.server.step()
            if self._canary_ages(len(slots)) == [age + 2 for age in before]:
                break
        else:
            raise ServerError('things in some case do not tick')
        self.server.run(f'kill @e[tag={CANARY}]')
        self.server.step()

    def align_ids(self, slot):
        """Makes the next thing's number the same, counted in fours, in every game.

        An item at rest only moves on one tick in four, and the game picks which from the number it
        gives each thing. Startup uses up a different count of numbers in each game, so without
        this, two games that do the same would look different."""
        for _ in range(12):
            self.server.run(self.at(slot, 'summon item ~ ~ ~12 {Item:{id:"minecraft:barrier",count:1},'
                                          f'Tags:["{CANARY}"],Motion:[0.0d,0.0d,0.0d]}}'))
            moved = []
            for age in range(1, 9):
                self.server.step()
                item = self.server.data(self.server.run(
                    f'execute as @e[tag={CANARY}] run data get entity @s'), ENTITY)[0]
                if age > 4 and item['Motion'][1] == 0:
                    moved.append(age % 4)
            self.server.run(f'kill @e[tag={CANARY}]')
            self.server.step()
            if len(moved) != 1:
                raise ServerError(f'a resting test item moved on ticks {moved} of four')
            if moved[0] == 1:
                return
            for _ in range((moved[0] - 2) % 4):  # the next test item then gets 1
                self.server.run(self.at(slot, f'summon marker ~ ~ ~ {{Tags:["{CANARY}"]}}'))
            self.server.run(f'kill @e[tag={CANARY}]')
        raise ServerError('the numbers of new things could not be lined up')

    def _canary_ages(self, count):
        found = self.server.data(self.server.run(
            f'execute as @e[tag={CANARY}] run data get entity @s'), ENTITY)
        if len(found) != count:
            raise ServerError(f'{len(found)} test items where {count} should be')
        return [e['Age'] for e in sorted(found, key=lambda e: e['Pos'])]

    def do(self, case, name):
        """One of a situation's lists. The game does all of it in one tick, but for what players do."""
        slot, people, labels = case['slot'], case.get('players', ()), label_all(case)
        for first, commands in parts(lists(case).get(name, ())):
            if self.server.regions and not alone(commands[0]):
                if 'nknown function' not in self.server.run(self.at(slot, f'function twinlist:s{slot}/{name}_{first}_regions')):
                    if not self.reaches_end(f's{slot}_{name}_{first}'):
                        self.never_ended |= {(slot, name, first + i) for i in range(len(commands))}
                    continue
            elif len(commands) > 1:
                function = f'twinlist:s{slot}/{name}_{first}'
                if 'nknown function' not in self.server.run(self.at(slot, f'function {function}')):
                    continue
            # A command the game can't read spoils the whole function. One by one, it says which
            for number, command in enumerate(commands, first):
                self.do_one(slot, name, number, command, labels, people)

    def reaches_end(self, mark):
        """With regions on, the console goes on while the region still does the list. Its last line sets a score."""
        until = time.time() + 30
        while f'{mark} has 1 ' not in self.server.run(f'scoreboard players get {mark} {SCORES}'):
            if time.time() > until:
                return False
        return True

    def do_one(self, slot, name, number, command, labels, people):
        if command.startswith('!wait '):
            time.sleep(float(command.split()[1]))
        elif command.startswith('!files '):
            files = self.files(self.script['files'][command.split(None, 1)[1]])
            if self.with_mod:
                self.server.write_files(files)
        elif command.startswith('!'):
            self.players.act(slot, command, people, self.middle(slot))
        else:
            told = fill(command, slot, labels, people, self.spacing)
            if sends(command):
                answer = self.server.run(self.at(slot, told))
                if 'Teleported ' in answer:
                    self.server.run(f'data modify storage {DONE} s{slot}.{name}_{number} set value 1b')
                else:
                    self.never_ended.add((slot, name, number))
            else:
                answer = self.server.run(self.at(slot, noting(slot, name, number, told)))
            if any(bad in answer for bad in REFUSED):
                raise ScriptError(f'{self.server.engine} refused {command!r}: {answer}')

    def ended(self, case):
        """As `worked`, with regions on. There nobody can say whether a command worked, only whether its list got to its end."""
        return {f'{name} {number + 1}: {in_words(command)}': 'never ran' for name, commands in lists(case).items()
                for number, command in enumerate(commands) if (case['slot'], name, number) in self.never_ended}

    @staticmethod
    def worked(case, answer):
        """The commands of a situation that didn't work or never ran, as the game wrote it down: {command: which of the two}."""
        found, out = servers.STORAGE.search(answer), {}
        noted = snbt.parse(answer, found.end())[0] if found else {}
        for name, commands in lists(case).items():
            for number, command in enumerate(commands):
                state = noted.get(f'{name}_{number}')
                if state == 0 and command.startswith('gamerule '):  # Horizon says so when the rule was set to that already, Java doesn't
                    continue
                if not command.startswith('!') and state != 1:
                    out[f'{name} {number + 1}: {in_words(command)}'] = 'never ran' if state is None else 'did not work'
        return out

    def middle(self, slot):
        return slot * self.spacing + 8.5, float(FLOOR + 1), 8.5

    def place(self, play, label):
        """Where the script puts a player: `"~10"` counts from the case's own ground."""
        middle = self.middle(play['slot'])
        where = play['case'].get('where', {}).get(label, middle)
        return tuple(m + float(at[1:] or 0) if isinstance(at, str) else at for m, at in zip(middle, where))

    def files(self, by_engine):
        return by_engine.get(self.server.engine.lower(), {})

    def things(self, kinds, everywhere):
        """The questions for everything of these types: {(type, dimension): question}. Without a distance, Java looks in all
        dimensions each time, and nobody could tell where a thing is."""
        dimensions = DIMENSIONS if everywhere else self.world.get('dimensions', DIMENSIONS[:1])
        # And with regions on, Horizon looks in the overworld too, whatever it is asked
        return {(kind, dimension): f'execute in {dimension} as @e[type={kind},distance=0..] at @s if dimension {dimension} run data get entity @s'
                for kind in kinds for dimension in dimensions}

    def found(self, questions, said):
        """{type: [its things, each with the dimension it is `in`]}"""
        out = {}
        for (kind, dimension), question in questions.items():
            out.setdefault(kind, []).extend({**entity, 'in': dimension} for entity in self.server.data(said[question], ENTITY))
        return out

    @staticmethod
    def kinds(batch):
        """The types of things a batch watches. For all items, everything that can hold one counts."""
        out = {rest: rest for play in batch for kind, rest in play['watch'] if kind == 'entities'}
        return dict.fromkeys([*out, *('!player' for play in batch if ('items', 'all') in play['watch'])])

    def forget_the_others(self, batch):
        """Remembers what lies far from everything before a batch begins, such as what an earlier one left behind."""
        questions = self.things(self.kinds(batch), True)
        found = self.found(questions, self.server.ask(questions.values()))
        slots = {play['slot'] for play in batch}
        self.strays = {tuple(e['UUID']) for some in found.values() for e in some if self.slot_of(e) not in slots}

    def slot_of(self, entity):
        uuid = entity.get('UUID', [0])  # a named thing keeps its case wherever it travels
        return uuid[1] if uuid[0] == 0x7717 else round((entity['Pos'][0] - 8) / self.spacing)

    def share_out(self, batch, found):
        """Gives each thing to the situation whose ground it is on: {(slot, type): [things]}. One that is far from all of
        them went somewhere it shouldn't, or the script sent it: the nearest that looks for its type gets it."""
        near, own = {}, {play['slot'] for play in batch}
        for kind, some in found.items():
            looking = [play['slot'] for play in batch if kind in self.kinds([play])]
            for entity in some:
                slot = self.slot_of(entity)
                if slot not in own:
                    if entity['UUID'][0] == 0x7717 or tuple(entity['UUID']) in self.strays:
                        continue
                    slot = min(looking, key=lambda s: abs(s - slot))
                near.setdefault((slot, kind), []).append(entity)
        return near

    @staticmethod
    def put_down(case):
        """The places where a situation puts a block that could hold items."""
        commands = [c for some in lists(case).values() for c in some]
        return list(dict.fromkeys(found[1] for c in commands if (found := re.search(r'\bsetblock (~\S* ~\S* ~\S*) ', c))))

    def questions(self, play, last):
        """What the console is asked for one situation: {(kind, rest): question}"""
        slot, case, out = play['slot'], play['case'], {}
        for kind, rest in play['watch']:
            if kind == 'block':
                out[kind, rest] = self.at(slot, f'data get block {rest}')
            elif kind == 'command':
                rest_filled = fill(rest, slot, play['labels'], case.get('players', ()), self.spacing)
                out[kind, rest] = rest_filled[1:] if rest_filled.startswith('/') else self.at(slot, rest_filled)
            elif kind == 'player':
                out['person', rest] = f'data get entity {self.players.name(slot, rest)}'
            elif kind == 'items':
                out |= {('person', label): f'data get entity {self.players.name(slot, label)}' for label in case.get('players', [])}
                if last:
                    out |= {('holds', place): self.at(slot, f'data get block {place}') for place in self.put_down(case)}
        if last:
            out['worked', ''] = f'data get storage {DONE} s{slot}'
        return out

    def read_all(self, batch, last=()):
        """What every case of the batch watches, now. All is asked at once, because each question alone takes Horizon a tick.
        `last` are those that are read for the last time: for them we also look in the other dimensions."""
        if self.players.bots:
            self.players.settle(list(self.players.bots.values()))
        things = self.things(self.kinds(batch), False) | self.things(self.kinds(last), True)
        own = {play['slot']: self.questions(play, play in last) for play in batch}
        together = [play for play in batch if only_ask(play['watch'])]
        said = self.server.ask([*things.values(), *(q for play in together for q in own[play['slot']].values())])
        answers = {play['slot']: {what: said[question] if play in together else self.server.run(question)
                                  for what, question in own[play['slot']].items()} for play in batch}
        near = self.share_out(batch, self.found(things, said))
        for play in batch:
            slot, out, heard = play['slot'], {}, answers[play['slot']]
            for kind, rest in play['watch']:
                if kind == 'entities' and (self.running or self.reopens):
                    out[rest] = at_rest(near.get((slot, rest), []), self.middle(slot))
                elif kind == 'entities':
                    out[rest] = self.named(slot, near.get((slot, rest), []), play['labels'])
                elif kind == 'block':
                    found = self.server.data(heard[kind, rest], BLOCK)
                    out[f'block {rest}'] = found[0] if found else compare.MISSING
                elif kind == 'items':
                    held = [self.players.held(heard['person', label]) for label in play['case'].get('players', [])]
                    placed = [self.server.data(answer, BLOCK) for (what, _), answer in heard.items() if what == 'holds']
                    out['items all'] = count_items([near.get((slot, '!player'), []), *held, *placed], {})
                    # On its way there each game closes a menu at another moment, and `menu` shows that
                    if play in last and (opened := count_items(self.players.in_menus(slot), {})):
                        out['items in an open menu'] = opened
                elif kind == 'player':
                    out[f'{kind} {rest}'] = self.players.kept(slot, rest, heard['person', rest])
                elif kind != 'command':
                    out[f'{kind} {rest}'] = self.players.read(slot, kind, rest)
                else:
                    rest_filled = fill(rest, slot, play['labels'], play['case'].get('players', ()), self.spacing)
                    out[f'command {rest_filled}'] = heard[kind, rest].rstrip('\n')  # Java ends some answers with one
                    # Fuel goes on burning while a server stops and starts, and as long as a running clock isn't read
                    if (self.running or self.reopens) and (timer := rest.rpartition(' ')[2]) in FIRE and (left := re.search(r': (\d+)$', out[f'command {rest_filled}'])):
                        out[f'command {rest_filled}'] = {'about': int(left[1]), 'within': FIRE[timer]}
            if play in last and (not_well := self.ended(play['case']) if self.server.regions else self.worked(play['case'], heard['worked', ''])):
                out['commands that did nothing'] = not_well
            play['readings'].append(masked(out, [m['pattern'] for m in self.script.get('mask', [])]))

    @staticmethod
    def named(slot, entities, labels):
        """Entities by the name the script gave them, so the same one is compared in both games.
        Ones the game made itself are numbered in order of position."""
        names = {(0x7717, slot, 0, n): name for name, n in labels.items()}
        out, others = {}, []
        for entity in entities:
            name = names.get(tuple(entity.pop('UUID', ())))
            if name in out:  # there twice
                out[f'{name} again'] = entity
            elif name:
                out[name] = entity
            else:
                others.append(entity)
        others.sort(key=lambda e: json.dumps(e.get('Pos')))
        for i, entity in enumerate(others):
            out[f'unnamed{i + 1}'] = entity
        return out

    def play(self, script, cases):
        """Plays cases side by side, each on its own ground, and reads all of them every tick."""
        self.script = script
        batch = [{'case': case, 'slot': case['slot'], 'labels': label_all(case), 'readings': [],
                  'watch': [tuple(w.split(' ', 1)) for w in case['watch']],
                  'later': {step['at'] for step in case.get('step', [])}}
                 for case in cases]
        self.forget_the_others(batch)
        for play in batch:
            for label in play['case'].get('players', []):
                where = self.place(play, label)
                self.players.join(play['slot'], label, where, play['case'].get('mode', 'survival'))
        if self.running:
            return self.play_running(batch)
        if any(kind == 'entities' for play in batch for kind, _ in play['watch']):
            self.check_ticking([play['slot'] for play in batch])
            self.align_ids(batch[0]['slot'])
        self.players.everyone_quiet()
        if self.reopens:
            return self.play_reopening(batch)
        for play in batch:
            self.do(play['case'], 'do')
        self.read_all(batch)
        for tick in range(1, max(case['ticks'] for case in cases) + 1):
            self.server.step()
            for play in batch:
                if tick in play['later']:
                    self.do(play['case'], f'tick{tick}')
            self.read_all([play for play in batch if tick <= play['case']['ticks'] and tick in play['case'].get('read', [tick])],
                          [play for play in batch if tick == play['case']['ticks']])
        for play in batch:
            self.server.run(self.at(play['slot'], 'kill @e[type=!player,distance=..31]'))
        self.players.leave({play['slot'] for play in batch})
        return {play['case']['name']: {'readings': play['readings']} for play in batch}


    def play_reopening(self, batch):
        """Plays the batch, but saves, stops and starts the server when every case is halfway, and reads it
        once, at the end. When each thing is saved and read back isn't the same in both games, so the end is
        judged as with a running clock."""
        half = max(play['case']['ticks'] // 2 for play in batch)
        for play in batch:
            play['begin'] = half - play['case']['ticks'] // 2
        for tick in range(max(play['begin'] + play['case']['ticks'] for play in batch) + AFTER):
            if tick:
                self.server.step()
            for play in batch:
                self.do(play['case'], 'do' if tick == play['begin'] else f'tick{tick - play["begin"]}')
            if tick == half:
                self.reopen()
        self.read_all(batch, batch)
        self.all_there()
        self.players.leave({play['slot'] for play in batch})
        return {play['case']['name']: {'readings': play['readings']} for play in batch}

    def all_there(self):
        gone = [f'{bot.name} ({bot.error})' for bot in self.players.bots.values() if bot.error]
        if gone:
            raise ServerError(f'the server threw out {", ".join(gone)}')

    def reopen(self):
        """The server stops while everybody is still there, with whatever menu they have open, starts again, and they come back.

        The world runs for a moment before it can be frozen again, a little longer one time than another. It is
        then played on to a fixed moment, or a furnace would be a few ticks further in one game."""
        self.all_there()  # one who was thrown out before would quietly not come back
        before = self.server.game_time()
        here = [who for who, bot in self.players.bots.items() if bot.open]
        self.server.stop()
        self.players.leave({slot for slot, _ in here})
        self.server.launch()
        self.server.freeze(self.rate)
        self.server.now = None
        ran = self.server.game_time() - before
        if not 0 <= ran <= WAKING:
            raise ServerError(f'the world ran {ran} ticks before it could be stopped again, more than {WAKING}')
        for _ in range(WAKING - ran):
            self.server.step()
        for slot, label in here:
            self.players.join(slot, label, None)
        self.players.everyone_quiet()

    def play_running(self, batch):
        """Plays the batch with the clock running, and reads it once, at the end.

        A frozen Horizon does all its work on one thread, so only a running one shows what a port
        does on several. Horizon makes regions around players, so someone watches every case that has
        none, and someone else flies towards every case and away again the whole time: near enough
        and the two regions join, far enough and they split, under everything the script does."""
        def join_others(play):
            here = self.middle(play['slot'])
            if not play['case'].get('players'):
                self.players.join(play['slot'], 'Watcher', here, 'spectator')
            x, y, z = self.place(play, next(iter(play['case'].get('where', {})), None))
            # numbered so that what is said about a rover is never taken for its case's own
            # The original never flies, so its rover only stands beside the case's own ground: new land takes it long to make
            self.players.join(-1 - play['slot'], 'Rover', (x + (SPLIT if self.server.engine == 'Horizon' else BESIDE), y + 40, z), 'spectator')
            return [self.players.bots[-1 - play['slot'], 'Rover'], x, -FLIGHT]

        self.players.know_names()
        with ThreadPoolExecutor(4) as pool:
            rovers = list(pool.map(join_others, batch))
        over = threading.Event()
        failed = []

        def roam():
            try:
                while not over.wait(0.05):
                    for rover in rovers:
                        bot, x, way = rover
                        away = bot.position[0] - x
                        rover[2] = -FLIGHT if away >= SPLIT else FLIGHT if away <= JOIN else way
                        bot.stand(rover[2])
            except Exception as error:  # told by the main thread, or the run would look sound
                failed.append(error)

        def until_regions(enough):
            """Waits until regions of this world split and joined often enough, but not for ever: then the run says that
            it proves nothing. The commands are done in no time, so on a slow computer all could be over before the first."""
            end = time.time() + PATIENCE
            while self.server.regions and not failed and not enough(*moved(self.server.log_text())) and time.time() < end:
                time.sleep(0.2)

        roaming = threading.Thread(target=roam, daemon=True)
        if self.server.engine == 'Horizon':  # Java has nothing to join, and would only make land all the time
            roaming.start()
        try:
            time.sleep(1.5)  # the first regions form
            self.players.everyone_quiet()
            until_regions(lambda split, joined: split or joined)
            for play in batch:
                self.do(play['case'], 'do')
            begin, last = self.server.game_time(), max(play['case']['ticks'] for play in batch)
            stretch = max(1, LASTS / last)
            for tick in sorted({at for play in batch for at in play['later']} | {last}):
                while self.server.game_time() < begin + tick * stretch:
                    time.sleep(0.02)
                for play in batch:
                    self.do(play['case'], f'tick{tick}')
            until_regions(lambda split, joined: split and joined)
        finally:
            over.set()
            if roaming.ident:
                roaming.join()
        if failed:
            raise ServerError(f'the rovers stopped: {failed[0]}')
        time.sleep(SETTLED)
        # The console asks every region in turn, and something handed over meanwhile can be missed or
        # met twice, so only what two readings in a row agree on is taken.
        def calm(play):
            return not compare.differences(*map(without_age, play['readings'][-2:]))
        on_the_way = {play['slot']: [bot.menus + bot.heard + sorted(bot.seen) for (slot, _), bot in self.players.bots.items() if slot == play['slot']] for play in batch}
        self.read_all(batch, batch)
        for _ in range(10):
            time.sleep(0.5)
            self.read_all(batch, batch)
            if all(map(calm, batch)):
                break
        restless = {play['slot'] for play in batch if not calm(play)}
        for play in batch:
            play['readings'] = play['readings'][-1:]
        self.all_there()
        for play in batch:
            self.server.run(self.at(play['slot'], 'kill @e[type=!player,distance=..99]'))
        self.players.leave({slot for slot, _ in self.players.bots})
        self.players.bots.clear()
        return {play['case']['name']: {'readings': play['readings'], 'on the way': on_the_way[play['slot']], **({'restless': True} if play['slot'] in restless else {}),
                                       **({'regions': True} if self.server.regions else {})} for play in batch}


def without_age(reading):
    """A reading without the ages of things, which go on while everything is at rest."""
    return {what: {**found, 'around': {k: v for k, v in found['around'].items() if not k.endswith(('age', 'delay'))}}
            if isinstance(found, dict) and 'around' in found else found for what, found in reading.items()}


def summary(reading):
    """One reading as {thing: number of entities, and their stack sizes}, for `expect`."""
    out = {}
    for what, found in reading.items():
        if what == 'commands that did nothing':
            continue
        if isinstance(found, dict) and 'stacks' in found:
            out[what] = found['stacks']
        elif isinstance(found, dict) and all(isinstance(v, dict) for v in found.values()):
            out[what] = sorted((v.get('Item', {}).get('count', 1) for v in found.values()), reverse=True)
        else:
            out[what] = found
    return out


def moved(log):
    """How often regions split, and how often they joined."""
    return log.count(' split off region '), log.count(' merged into region ')


def play_world(script, cases, name, make_server, with_mod, folder):
    """The cases of one world, on a server of its own."""
    out, world = {}, script['worlds'][name]
    chosen, begin = [c for c in cases if c['world'] == name], time.time()
    world = {**world, 'packs': {**world.get('packs', {}), 'twinlist': command_lists(chosen, FAR if script.get('running') is True else SPACING, script.get('running') is True)}}
    with make_server(world, with_mod, folder / name) as server:
        player = Player(server, world, with_mod, script.get('running', False))
        together = [c for c in chosen if not c.get('alone')]
        alone = [[c] for c in chosen if c.get('alone')]
        player.ready(script, together + [c for group in alone for c in group])
        groups = [together]
        if player.running:
            groups = [together[i:i + BATCH] for i in range(0, len(together), BATCH)]
        for group in filter(None, [*groups, *alone]):
            out |= player.play(script, group)
    (folder / name / 'took').write_text(f'{time.time() - begin:.0f}')  # seconds, see tools/workshop/split.py
    for made in ('world', '.horizon-cache'):  # hundreds of played worlds would fill the disk; what was read is in `out`
        shutil.rmtree(folder / name / made, ignore_errors=True)
    return out


def play_sets(script, cases, sets, at_once=6, go_on=False, few=()):
    """Plays the cases once for each of `sets`: name -> (make_server, with_mod, folder). The worlds
    of all sets share one queue, because a server mostly waits for its next command. With `go_on`, a world
    that stops with an error only costs its own cases, which then have an `error`. Java's worlds get a
    second try, with nothing beside them: a busy computer makes Java throw its players out. The sets in `few` only play
    the situations where chance decides."""
    if script.get('running') is True:
        at_once = min(at_once, 3)  # these servers never wait

    def play(able, world, how):
        try:
            return play_world(script, able, world, *how)
        except (RuntimeError, ValueError, OSError) as error:  # ours are all one of these
            if not go_on:
                raise
            place = how[2] / world
            died = [*crashes(place.parent), *ways_of_ending(place)] if place.exists() else []
            return {c['name']: {'error': str(error)[-1500:], **({'died': died[0][:300]} if died else {})} for c in able if c['world'] == world}

    with ThreadPoolExecutor(at_once) as pool:
        jobs = []
        for one, how in sets.items():
            # a case that needs the mod's own items can't be played without it
            able = [c for c in cases if (how[1] or c['plain']) and (one not in few or 'cannot_tell' in c)]
            used = [world for world in script['worlds'] if any(c['world'] == world for c in able)]
            jobs += [(one, pool.submit(play, able, world, how)) for world in used]
            if not used and one == 'port_plain':  # its log still says what Horizon always complains about
                jobs.append((one, pool.submit(play_world, script, [], next(iter(script['worlds'])), *how)))
        out = {one: {} for one in sets}
        for one, job in jobs:
            out[one] |= job.result()
    for one, (make, with_mod, folder) in sets.items():
        failed = [c for c in cases if 'error' in out[one].get(c['name'], {})] if one.startswith('java') else []
        for world in dict.fromkeys(c['world'] for c in failed):
            out[one] |= play(failed, world, (make, with_mod, folder / 'second try'))
    return out


def broke_down(place):
    """What the servers of one set died of, by their logs and by the way they ended."""
    return [*crashes(place), *(way for world in sorted(place.glob('*')) if world.is_dir() for way in ways_of_ending(world))]


def play_all(script, cases, make_server, with_mod, folder, at_once=3):
    """Every case on one engine."""
    return play_sets(script, cases, {'only': (make_server, with_mod, folder)}, at_once)['only']


NOT_PLAYED = {'first': None, 'paths': [], 'at_first': [], 'at_end': []}  # without the mod
NOTHING_DONE = 'commands that did nothing'


def nothing_there(reading):
    """Whether a reading shows nothing at all, so that two of them are the same whatever a mod does."""
    def empty(what, found):
        if isinstance(found, dict) and 'stacks' in found:
            return not found['stacks']
        return what != NOTHING_DONE and (found in ({}, [], None, '', compare.MISSING) or isinstance(found, dict) and set(found) == {'gone'})
    return all(empty(what, found) for what, found in reading.items() if what != NOTHING_DONE)


def all_answered_no(readings):
    """Whether a situation asks yes or no questions, and the answer is always no. Then nothing of it ever happened."""
    said = [text for reading in readings for what, text in reading.items() if what.startswith('command ') and isinstance(text, str)
            and text.startswith(('Test passed', 'Test failed'))]
    return bool(said) and all(text.startswith('Test failed') for text in said)


def only_ask(watch):
    """Whether what a situation watches changes nothing, so that all of it can be asked at once and in any order. A mod's own command
    could do anything. What a block would drop goes in the same chest each time, so there only the answer counts."""
    looks = any(kind in ('items', 'block') for kind, _ in watch)
    last = [rest.removeprefix('/').rpartition(' run ')[2] for kind, rest in watch if kind == 'command']
    return all(one.startswith(ONLY_ASKS) or one.startswith('execute ') and re.search(r' (if|unless) \w', one) or one.startswith('loot replace ') and not looks for one in last)


def always_no(readings, mod):
    """Kinds of yes or no question that a situation asks and that are never answered with yes, at no place and no tick. With 98 lamps
    of which none ever is lit, the lamps test nothing, whatever the other questions say. The mod's own names count as one."""
    kinds = {}
    for reading in readings:
        for what, text in reading.items():
            if what.startswith('command ') and isinstance(text, str) and text.startswith(('Test passed', 'Test failed')):
                kind = re.sub(r'(?<=[ _])(~?-?\d+(\.\d+)?|~)(?=[ _\]]|$)', '#', what.partition(' ')[2])
                kind = re.sub(rf'\b{re.escape(mod)}:[\w/.]+', f'{mod}:*', kind) if mod else kind
                kinds[kind] = kinds.get(kind, False) or text.startswith('Test passed')
    return [kind for kind, yes in kinds.items() if not yes]


def kept_on_stop(items, java, port):
    """The verdict on what lay in an open menu when the server stopped. Java closes the menu only when it gets to it in time, so by
    chance everything in it is gone, with the game's own crafting table too. Horizon never loses it, so ours has to have all."""
    def counted(reading):
        return reading.get('items all', {})
    if any(n > items.get(what, 0) for one in java for what, n in counted(one).items()):
        return {'verdict': 'script wrong', 'why': 'the original has more left than stop_loses says there is'}
    if counted(port) != items:
        return {'verdict': 'different', 'why': f'when the server stopped, {items} should be left, and ours has {counted(port)}'}
    return {'verdict': 'same', 'why': 'nothing was lost when the server stopped'}


def refused(readings):
    """The first question of a situation that the game couldn't even read. Two games that both can't look the same."""
    return next(((what, text) for reading in readings for what, text in reading.items() if what.startswith('command ') and isinstance(text, str)
                 and any(bad in text for bad in REFUSED)), None)


def in_all(reading):
    """How many of each item there are at the end, and everything else about them that is no chance."""
    out = {}
    for what, found in reading.items():
        if isinstance(found, dict) and 'stacks' in found:
            out[what] = {k: v for k, v in found.items() if k not in ('stacks', 'around')}
        elif isinstance(found, dict) and found and all(isinstance(v, dict) and 'in' in v for v in found.values()):
            out[what] = {k: v for k, v in at_rest(list(found.values()), (0, 0, 0)).items() if k not in ('stacks', 'around')}
        elif what == 'items all' or found == {}:
            out[what] = found
    return out


def judge(case, runs, ignore, tolerance, running=False, decided=None, mod=None):
    """One case's verdict from all its runs. Anything uncertain is never called the same. A difference that the script calls
    wanted only passes when its row is in `decided`, {row of PORT.md: the owner's decision}.

    With the clock `running`, the stacks things end up in can be chance even in Java. Then only they
    are left out, and what there is in all still has to be the same."""
    whole = [run for side in runs.values() for run in (side if isinstance(side, list) else [side]) if run and 'error' in run]
    if whole:
        fell = next((r for r in (runs['port'] if isinstance(runs['port'], list) else [runs['port']]) if r and 'died' in r), None)
        fine = not any('error' in r for r in [*runs['java'], runs.get('port_plain')] if r)
        if fell and fine:  # only ours, so it's no trouble of this computer
            return {'name': case['name'], 'verdict': 'different', 'why': f'our server broke down: {fell["died"]}', 'java_end': None, 'port_end': None}
        return {'name': case['name'], 'verdict': 'not played', 'why': f'its world stopped: {whole[0]["error"]}', 'java_end': None, 'port_end': None}
    if isinstance(runs['port'], list):  # many tries: the worst counts
        tries = [judge(case, runs | {'port': port}, ignore, tolerance, running, decided, mod) for port in runs['port']]
        worst = min(tries, key=lambda t: ('different', 'script wrong', 'cannot tell', 'same end', 'same').index(t['verdict']))
        bad = sum(t['verdict'] == worst['verdict'] for t in tries)
        return worst | {'why': f'{worst["why"]}, in {bad} of {len(tries)} tries'}
    java, port = [r['readings'] for r in runs['java'] if r], runs['port']['readings']
    # A difference made on purpose has to be exactly the one that is written down
    wanted = [{**d, 'java': next((java[0][i][d['watch']] for i, now in enumerate(port[:len(java[0])])
                                  if now.get(d['watch']) == d['port'] != java[0][i].get(d['watch'])), None)} for d in case.get('on_purpose', [])]
    wanted, decided = [d for d in wanted if d['java'] is not None], decided or {}
    undecided = [d['row'] for d in wanted if d['row'] not in decided]
    port = [now | {d['watch']: java[0][i][d['watch']] for d in wanted if d['row'] in decided and now.get(d['watch']) == d['port']}
            if i < len(java[0]) else now for i, now in enumerate(port)]
    drop = [i['path'] for i in ignore] + [i['path'] for i in case.get('ignore', [])]
    if 'regions' in runs['port']:  # there nobody can say whether a command worked, only whether it ran
        port, *java = [[{what: found for what, found in now.items() if what != NOTHING_DONE or 'never ran' in found.values()} for now in one] for one in (port, *java)]

    def against(a, b):
        return compare.compare(a, b, drop, tolerance)

    out = {'name': case['name'], 'wanted': [d for d in wanted if d['row'] in decided], 'java_end': summary(java[0][-1]), 'port_end': summary(port[-1])}
    said = json.dumps(java[0])
    # A running clock goes on past the script's last tick, so what is there by then can be more than expected,
    # and what was said before the world was reopened is gone.
    if running is True:  # it is read once at the end, but the robots kept what they saw and heard on the way
        said += json.dumps(runs['java'][0].get('on the way', []))
    if (not running and out['java_end'] != case.get('expect', out['java_end'])) or running != REOPEN and not all(
            text in said for text in case.get('expect_text', [])):
        return out | {'verdict': 'script wrong', 'why': 'the original did not do what the script expects'}
    if (question := refused(java[0])) and not any(text in question[1] for text in case.get('expect_text', [])):
        return out | {'verdict': 'script wrong', 'why': f'the original can\'t read "{question[0]}": {question[1][:120]}'}
    never = [] if running else [kind for kind in always_no(java[0], mod) if not any(one['says'] in kind for one in case.get('never', [])) and 'nothing_left' not in case]
    if never and all_answered_no(java[0]):  # with the clock running only the end is read, and the frozen play shows that it happens
        return out | {'verdict': 'script wrong', 'why': 'every question is answered with no in the original too, so nothing of it ever happened. If that is right, say why in nothing_left'}
    if running and nothing_there(java[0][-1]) and 'nothing_left' not in case:
        return out | {'verdict': 'script wrong', 'why': 'nothing is there at the end in the original, so any mistake looks the same. If that is right, say why in nothing_left'}
    if (idle := java[0][-1].get(NOTHING_DONE)) and not (running or 'may_fail' in case):
        return out | {'verdict': 'script wrong', 'why': f'{len(idle)} commands do nothing in the original, such as "{next(iter(idle))}". If that is right, say why in may_fail'}
    if running == REOPEN and 'stop_loses' in case:
        return out | kept_on_stop(case['stop_loses']['items'], [one[-1] for one in java], port[-1])
    if never:
        return out | {'verdict': 'script wrong', 'why': f'the original never says yes to "{never[0]}"{f" and {len(never) - 1} more kinds" if never[1:] else ""}, so it tests nothing. If that is right, say why in never'}
    repeats = [against(java[0], other) for other in java[1:]]
    if running:
        chance = {path for r in repeats for path, _ in r['paths'] if '.stacks[' in path or '.around' in path}
        drop += [path.partition('[')[0] + '*' for path in chance]
        out['by_chance'] = sorted({path.partition('[')[0] for path in chance})
        drop += ['*.stacks*'] if 'stacks_by_chance' in case else []
        repeats = [against(java[0], other) for other in java[1:]]
    lost = [c for c, how in port[-1].get(NOTHING_DONE, {}).items() if how == 'never ran' and java[0][-1].get(NOTHING_DONE, {}).get(c) != how]
    if running and lost:
        return out | {'verdict': 'cannot tell', 'why': f'nobody knows whether Horizon ever ran {lost[0]!r}'}
    if 'can_not_read' not in case and '"not read"' in json.dumps(java[0][-1]) + json.dumps(port[-1]):
        return out | {'verdict': 'cannot tell', 'why': 'an item in a menu has data that our robot player can\'t read, so neither it nor what comes after it was compared. If that is known, say why in can_not_read'}
    if any(r.get('restless') for r in [*runs['java'], runs['port']] if r):
        return out | {'verdict': 'cannot tell', 'why': 'things still changed when it was read for the last time'}
    unsteady = next((r for r in repeats if r['first'] is not None), None)
    if unsteady:
        if 'cannot_tell' in case and any(against(one, port)['first'] is None for one in java):
            return out | {'verdict': 'same', 'why': 'Java does it in several ways, and this is one of them'}
        # What ours ends with can be another of the ways. How many there are, and all else that is never chance, can't
        if not any(against([in_all(one[-1])], [in_all(port[-1])])['first'] is None for one in java):
            return out | {'verdict': 'different', 'compare': against(java[0], port),
                          'why': f'Java differs from itself, but in none of its {len(java)} plays the same is left at the end as in ours'}
        what, one, other = (unsteady['at_first'] or [('?', '?', '?')])[0]
        return out | {'verdict': 'cannot tell', 'why': f'Java differs from itself. {what}: once {str(one)[:300]!r}, once {str(other)[:300]!r}', 'compare': unsteady, 'chance': True}
    result = against(java[0], port)
    plain = against(runs['java_plain']['readings'], runs['port_plain']['readings']) if case.get('plain', True) else NOT_PLAYED
    out |= {'compare': result, 'plain': plain}
    if result['first'] is None:
        return out | {'verdict': 'same', 'why': 'same on every tick'}
    if plain['first'] is not None and {p for p, _ in result['paths']} <= {p for p, _ in plain['paths']}:
        counted = against([in_all(java[0][-1])], [in_all(port[-1])])['first'] is None
        return out | {'verdict': 'cannot tell' if counted else 'different', 'chance': counted,
                      'why': 'the two games already differ here without the mod' + ('' if counted else ', but not in what is left at the end')}
    if not result['at_end'] and 'order_may_differ' in case:
        order = case['order_may_differ']
        if order['row'] in decided:
            return out | {'verdict': 'same end', 'why': order['why']}
        undecided.append(order['row'])
    if not result['at_end'] and case.get('cannot_tell'):  # two plays of Java can be alike by luck
        return out | {'verdict': 'cannot tell', 'why': 'on the way there it is chance in Java too, and it ends the same', 'chance': True}
    return out | {'verdict': 'different', 'why': 'the port does something else' + (
        f'. The script calls it wanted, but no decision allows it: PORT.md {", ".join(sorted(set(undecided)))}' if undecided else '')}


def unexpected(lines, setup):
    """The lines without those the mod's log.toml expects, and the expected ones that never came. An expected line has a
    reason and a highest number: with more of them than that, all of them count."""
    if 'log' not in setup:
        return lines, []
    left, missing = list(lines), []
    for one in tomllib.loads(Path(setup['log']).read_text())['line']:
        if not (one['why'].strip() and one['most'] > 0):
            raise ScriptError(f'{one["says"]}: an expected line needs a reason and how many there are at most')
        found = [line for line in left if re.search(one['says'], line)]
        if not found:
            missing.append(one['says'])
        elif len(found) <= one['most']:
            left = [line for line in left if line not in found]
    return left, missing


def describe(found, limit=4):
    lines = [f'    {path}: Java {a!r}, port {b!r}' for path, a, b in found[:limit]]
    return lines + ([f'    and {len(found) - limit} more'] if len(found) > limit else [])


def report(results):
    lines = []
    for r in results:
        lines.append(f'{r["verdict"].upper():13} {r["name"]}')
        if r['verdict'] == 'same':
            continue
        ends = f' End: Java {r["java_end"]}, port {r["port_end"]}'
        lines.append(f'    {r["why"]}.' + (ends if len(ends) < 300 else ''))
        if 'known' in r:
            lines.append(f'    Expected: {r["known"]}')
        c = r.get('compare')
        if c and c['first'] is not None:
            lines.append(f'    first difference at tick {c["first"]}:')
            lines += describe(c['at_first'])
    plain = [r['name'] for r in results if r.get('plain', {}).get('first') is not None]
    if plain:
        names = ', '.join(plain) if len(plain) < 6 else f'{len(plain)} situations'
        lines.append(f'Without the mod the two games differ in: {names}')
    count = {v: sum(r['verdict'] == v for r in results) for v in dict.fromkeys(r['verdict'] for r in results)}
    lines.append(', '.join(f'{n} {v}' for v, n in count.items()) + f' of {len(results)} cases')
    return '\n'.join(lines)


def maker(setup, engine):
    def make(world, with_mod, folder):
        own = setup[engine]
        settings = {**own, 'properties': world.get('properties', {}), 'files': world.get('files', {}).get(engine, {}) if with_mod else {},
                    'packs': {k: v for k, v in world.get('packs', {}).items() if with_mod or k == 'twinlist'}}
        if engine == 'java':
            settings['mods'] = own['mods'] if with_mod else []
            return JavaServer(folder, settings)
        settings['threads'] = own.get('threads', 'off')
        settings['engine_path'] = own.get('with_mods', own['plain']) if with_mod else own['plain']
        settings['mods'] = own.get('mods', []) if with_mod else []
        return HorizonServer(folder, settings)
    return make


def same_play(old, new):
    """Whether what was recorded still says what these cases would do. A case can be left out or
    judged differently without playing it again."""
    judged = ('not_with', 'stacks_by_chance', 'ignore', 'expect', 'expect_text', 'order_may_differ', 'cannot_tell',
              'on_purpose')

    def as_played(played):
        return {c['name']: {k: v for k, v in c.items() if k not in judged} for c in played.get('cases', [])}
    before, now = as_played(json.loads(json.dumps(old))), as_played(json.loads(json.dumps(new)))
    return all(before.get(name) == case for name, case in now.items()) and all(
        json.loads(json.dumps(new[k])) == old.get(k) for k in new if k not in ('cases', 'threads'))


def tool_version():
    """Changes with anything that decides what a server is told and how it is read."""
    here = Path(__file__).parent
    names = ('twin.py', 'players.py', 'bot.py', 'rcon.py', 'servers.py', 'snbt.py')
    return hashlib.sha256(b''.join((here / name).read_bytes() for name in names)).hexdigest()


def listed(script, results, left_out, expected, decided):
    """Everything in which the port isn't like Java or isn't compared with it, for the list of all differences."""
    cases, out = {c['name']: c for c in script['case']}, []

    def add(where, what='', java='', ours='', decision=None, why='', **more):
        out.append({'where': where, 'what': str(what)[:200], 'java': str(java)[:200], 'ours': str(ours)[:200], 'decision': decision, 'why': why, **more})
    for r in results:
        case, found = cases[r['name']], r.get('compare') or {'paths': [], 'at_first': []}
        for d in r.get('wanted', ()):
            add(r['name'], d['watch'], d['java'], d['port'], decided[d['row']], d['why'])
        if r['verdict'] == 'different':
            for path, java, ours in found['at_first'][:5]:
                add(r['name'], path, java, ours, None, r['why'])
        elif r['verdict'] == 'same end':
            for path, java, ours in found['at_first'][:1]:
                add(r['name'], path, java, ours, decided[case['order_may_differ']['row']], r['why'])
        elif r['verdict'] == 'cannot tell':
            add(r['name'], 'what is left at the end', r['java_end'], r['port_end'], why=r.get('known') or r['why'], compared=False)
        for what in r.get('by_chance', ()):
            if 'stacks_by_chance' not in case:
                add(r['name'], what, why='Java differs from itself in it, with the clock running', compared=False)
        if script['running'] and 'stacks_by_chance' in case:
            add(r['name'], 'the stacks things end up in, with the clock running', why=str(case['stacks_by_chance']), compared=False)
        for one in case.get('ignore', ()):
            add(r['name'], one['path'], why=one.get('why', ''), compared=False)
    for name, why in left_out.items():
        add(name, 'the whole situation in this way of playing', why=why, compared=False)
    for one in script.get('ignore', ()):
        add('every situation', one['path'], why=one.get('why', ''), compared=False)
    for one in expected:
        add("the server's log", one['says'], why=one['why'], compared=False)
    return out


def conclude(results, left_out, lines, quiet):
    """A whole run in one word. `fail`: something is different. `unsure`: something couldn't be
    compared and nobody wrote down why. Never `pass` while either is true, or when nothing was played."""
    known = [r for r in results if r['verdict'] == 'cannot tell' and r.get('known')]
    count = {v: sum(r['verdict'] == v for r in results) for v in dict.fromkeys(r['verdict'] for r in results)}
    good = count.get('same', 0) + count.get('same end', 0)
    if lines or count.get('different'):
        word = 'fail'
    elif quiet or not good or good + len(known) != len(results):
        word = 'unsure'
    else:
        word = 'pass'
    return {'conclusion': word, 'cases': len(results), 'same': good, 'count': count,
            'different': [r['name'] for r in results if r['verdict'] == 'different'],
            'unsure': [f'{r["name"]}: {r["why"]}' for r in results
                       if r['verdict'] not in ('same', 'same end', 'different') and r not in known],
            'known': {r['name']: r['known'] for r in known}, 'left_out': left_out, 'log': lines, 'proves_nothing': quiet}


def run(script, setup, out, only=(), java_runs=2, reuse=None, port_runs=1, decided=None, paused=None):
    """Plays both games and judges every case. `paused` is a second build of the port, with pauses at what regions share: the port
    as it is then plays once, and that one `port_runs` times."""
    cases = [c for c in script['case'] if not only or c['name'] in only]
    if not cases:
        raise ScriptError('no case has that name')
    java, horizon = maker(setup, 'java'), maker(setup, 'horizon')
    sets = {f'java-{i + 1}': (java, True, out / f'java-{i + 1}') for i in range(java_runs)}
    # Where chance decides, two plays say too little about what Java can do
    more = [c for c in cases if 'cannot_tell' in c and not script.get('running')]
    sets |= {f'java-{java_runs + i + 1}': (java, True, out / f'java-{java_runs + i + 1}') for i in range(JAVA_MORE if more else 0)}
    sets |= {'java_plain': (java, False, out / 'java-plain'), 'port_plain': (horizon, False, out / 'port-plain')}
    slowed = maker({**setup, 'horizon': {**setup['horizon'], 'with_mods': str(paused)}}, 'horizon') if paused else horizon
    port_runs += bool(paused)
    ports = {f'port-{i + 1}' if i else 'port': (slowed if i else horizon, True, out / (f'port-{i + 1}' if i else 'port'))
             for i in range(port_runs)}
    sets |= ports
    # What the recorded sides depend on: the script, the original and the plain Horizon build.
    played = {'cases': cases, 'worlds': script['worlds'], 'files': script.get('files', {}),
              'mask': script.get('mask', []), 'running': script.get('running', False),
              'java': setup['java'], 'plain': setup['horizon']['plain'],
              'threads': setup['horizon'].get('threads', 'off'), 'tool': tool_version()}
    if reuse:
        old = json.loads((reuse / 'runs.json').read_text())
        if not same_play(old.get('played', {}), played):
            raise ScriptError(f'{reuse} was played with another script or another setup; run without --reuse')
        # Java is the same however Horizon shares its work, plain Horizon isn't.
        again = {} if old['played'].get('threads') == played['threads'] else {'port_plain': sets['port_plain']}
        runs = {**old, **play_sets(script, cases, ports | again, go_on=True), 'played': played}
    else:
        runs = play_sets(script, cases, sets, go_on=True, few=[name for name in sets if re.fullmatch(r'java-\d+', name)][java_runs:])
        runs['java'] = [runs.pop(name) for name in sets if re.fullmatch(r'java-\d+', name)]
        runs['played'] = played
    if port_runs > 1:
        runs['port'] = [runs.pop(name) for name in ports]
    if any('error' in case for side in ('java', 'java_plain', 'port_plain')
           for one in (runs[side] if side == 'java' else [runs[side]]) for case in one.values()):
        runs['played'] = {}  # so that nobody reuses it
    runs = json.loads(json.dumps(runs))  # the same whether just played or read back with --reuse
    (out / 'runs.json').write_text(json.dumps(runs))
    results = [judge(case, {k: [r.get(case['name']) for r in v] if isinstance(v, list) else v.get(case['name'])
                            for k, v in runs.items() if k != 'played'},
                     script.get('ignore', []), script.get('tolerance', 0.0), script.get('running', False), decided, script.get('mod')) for case in cases]
    # The reason in the script is about chance and what the games do by themselves, so it excuses nothing else
    return [r | ({'known': c['cannot_tell']} if 'cannot_tell' in c and r.get('chance') else {}) for r, c in zip(results, cases)]


def caught(script, case, runs, broken):
    """Whether one case notices a broken build, compared with a sound run of the same game."""
    drop = [i['path'] for i in script.get('ignore', [])] + [i['path'] for i in case.get('ignore', [])]
    result = compare.compare(runs['readings'], broken['readings'], drop, script.get('tolerance', 0.0))
    return bool(result['at_end'] if 'order_may_differ' in case else result['paths']), result


def again_and_again(cases, plays):
    """The same cases with a number behind their names, round after round, until there are `plays`. The first ones stand
    where they always do, the others on new ground after them."""
    rounds, free = -(-plays // len(cases)), max(case['slot'] for case in cases) + 1
    return [{**case, 'name': f'{case["name"]} #{n + 1}', 'slot': free + (n - 1) * len(cases) + i if n else case['slot']}
            for n in range(rounds) for i, case in enumerate(cases)]


def run_breaks(script, plan, setup, reference, out, only=(), every_world=False, at_once=5):
    """Plays the script on builds broken on purpose and says which breaks nobody noticed.

    A break of the original is compared with the sound original, a break of the port with the sound
    port. A break is done with at the first world that notices it, unless `every_world`, so only one
    that nobody notices costs a full run. A case marked `order_may_differ` only counts what is still different at the end, because
    that is all it would report in a real run.

    With several threads a mistake shows by chance. So it gets the pauses of shared.py, as in the check. The situations that can
    notice it (`by`, or all of the worlds in `try`) are played PLAYS times each, and what counts is how often it showed. After that comes the whole
    script once, if it never did. A mistake that still doesn't show isn't proven to be harmless or impossible."""
    sound = json.loads((reference / 'runs.json').read_text())
    building = threading.Lock()  # one build already uses every core
    running = script.get('running', False)

    def notices(case, broken):
        name = case['name'].rpartition(' #')[0] or case['name'] if running else case['name']
        if not running:
            return caught(script, case, (sound['java'][0] if broken['side'] == 'java' else sound['port'])[case['name']],
                          broken[case['name']])[0]
        runs = {'java': [r[name] for r in sound['java'] if name in r], 'port': broken[case['name']],
                'java_plain': sound['java_plain'].get(name), 'port_plain': sound['port_plain'].get(name)}
        return judge(case, runs, script.get('ignore', []), script.get('tolerance', 0.0), True)['verdict'] == 'different'

    def attempt(number, item):
        begin = time.time()
        engine, folder = item['side'], out / f'{number:02}'
        entry = {'name': item['name'], 'side': engine, 'noticed': [], 'error': None, 'plays': 0}

        def play_broken(cases, place):
            """The names of the cases that notice it."""
            try:
                broken = play_all(script, cases, maker(built, engine), True, place)
                found = [c['name'] for c in cases if notices(c, {**broken, 'side': engine})]
            except (ServerError, RconError, OSError) as error:  # such as players thrown out because their region died, or all of it
                died = broke_down(place)
                if not running or not died and 'threw out' not in str(error):
                    raise
                found = [f'{cases[0]["world"]}: {line[:200]}' for line in died[:1] or [str(error)]]
            if running:
                found += [f'log: {line[:200]}' for line in unexpected(new_complaints(place, reference / 'port-plain', reference / 'java-1'), setup)[0]]
            return found

        try:
            with building:
                begin = time.time()  # not while it waits for the others
                built = breaks.build(item, setup, folder / 'build')
            likely = item.get('try', [])  # only the order: a break nobody notices still plays them all
            if running:
                able = [c for c in script['case'] if (c['name'] in item['by'] if 'by' in item else c['world'] in likely)]
                if not able:
                    raise ScriptError('no situation of that name or world is played with regions')
                entry['noticed'] = play_broken(again_and_again(able, PLAYS * len(able)), folder / 'again')
                entry['plays'], entry['situations'] = PLAYS * len(able), len(able)
            for world in sorted(script['worlds'], key=lambda name: name not in likely):
                cases = [c for c in script['case'] if c['world'] == world]
                if cases and (every_world or not entry['noticed']):
                    entry['noticed'] += play_broken(cases, folder / 'once')
        except (ServerError, ScriptError, RconError, OSError, breaks.BuildError) as error:
            entry['error'] = str(error)[-1500:]
        shutil.rmtree(folder / 'build', ignore_errors=True)  # a built game is over a gigabyte
        state = 'ERROR' if entry['error'] else 'caught' if entry['noticed'] else 'NOT PROVEN' if running else 'MISSED'
        often = f' of {entry["plays"]} plays' if running else ' cases'
        print(f'{state:10} {item["name"]} ({engine}): {len(entry["noticed"])}{often}', flush=True)
        entry['took'] = round(time.time() - begin)
        return entry

    chosen = [(i + 1, b) for i, b in enumerate(plan['break'])
              if (b['name'] in only if only else b.get('threads', False) == running)]
    with ThreadPoolExecutor(at_once) as pool:
        results = list(pool.map(lambda b: attempt(*b), chosen))
    ran = [r for r in results if not r['error']]
    print(f'{sum(bool(r["noticed"]) for r in ran)} of {len(ran)} breaks caught, '
          f'{len(results) - len(ran)} could not be tried')
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='action', required=True)
    play = sub.add_parser('run')
    play.add_argument('script', type=Path)
    play.add_argument('--setup', type=Path, required=True)
    play.add_argument('--out', type=Path, required=True)
    play.add_argument('--only', action='append', default=[])
    play.add_argument('--world', action='append', default=[], help='only the situations of this world')
    play.add_argument('--java-runs', type=int, default=2)
    play.add_argument('--threads', choices=THREADS, default='off', help="how Horizon's servers share the work")
    play.add_argument('--reuse', type=Path, help='an earlier --out folder: play only the port again')
    play.add_argument('--running', action='store_true',
                      help='leave the clock running, with players far apart (--threads regions always does)')
    play.add_argument('--reopen', action='store_true',
                      help='save, stop and start both servers halfway through every case, and compare the end')
    play.add_argument('--port-runs', type=int, help='how often the port plays: 1, or 3 with the clock running')
    play.add_argument('--paused', type=Path, help='a game with the port and pauses at what regions share, see shared.py: it plays as often as --port-runs, and the port as it is once')
    play.add_argument('--decided', action='append', default=[], metavar='ROW=CODE',
                      help='a row of PORT.md that the owner allows to differ, and the decision that says so')
    test = sub.add_parser('breaks')
    test.add_argument('script', type=Path)
    test.add_argument('plan', type=Path)
    test.add_argument('--setup', type=Path, required=True)
    test.add_argument('--reference', type=Path, required=True, help='the --out folder of a sound run')
    test.add_argument('--out', type=Path, required=True)
    test.add_argument('--only', action='append', default=[])
    test.add_argument('--threads', choices=('off', 'regions'), default='off',
                      help='regions: the breaks marked `threads = true`, with pauses at what regions share; --reference was played that way too')
    test.add_argument('--every-world', action='store_true', help='count all cases that notice a break')
    args = parser.parse_args()
    if args.action == 'breaks':
        out = args.out.resolve()
        out.mkdir(parents=True)
        script, setup = load_script(args.script), tomllib.loads(args.setup.read_text())
        script['running'], setup['horizon']['threads'] = args.threads == 'regions', args.threads
        script['case'] = [c for c in script['case'] if args.threads not in c.get('not_with', {})]
        results = run_breaks(script, tomllib.loads(args.plan.read_text()), setup, args.reference, out, args.only,
                             args.every_world, **({'at_once': 2} if script['running'] else {}))
        (out / 'breaks.json').write_text(json.dumps(results, indent=1))
        return 1 if any(not r['noticed'] and not r['error'] for r in results) else 2 if any(r['error'] for r in results) else 0
    if args.java_runs < 2:
        parser.error('Java has to be compared with itself: --java-runs 2 or more')
    out = args.out.resolve()
    out.mkdir(parents=True)
    setup = tomllib.loads(args.setup.read_text())
    setup['horizon']['threads'] = args.threads
    if not {'with_mods', 'mods'} & set(setup['horizon']):
        setup['horizon']['with_mods'] = breaks.export(setup['horizon'], out / 'build')
    script = load_script(args.script)
    # Horizon has regions only while its clock runs
    how = REOPEN if args.reopen else args.threads
    left_out = {c['name']: c['not_with'][how] for c in script['case'] if how in c.get('not_with', {})}
    if unknown := set(args.world) - set(script['worlds']):
        parser.error(f'no such world: {", ".join(sorted(unknown))}')
    left_out = {c['name']: left_out[c['name']] for c in script['case'] if c['name'] in left_out and (not args.world or c['world'] in args.world)}
    script['case'] = [c for c in script['case'] if c['name'] not in left_out and (not args.world or c['world'] in args.world)]
    script['running'] = REOPEN if args.reopen else args.running or args.threads == 'regions'
    if args.reopen and (args.running or args.threads != 'off'):
        parser.error('--reopen plays with the clock stopped, on one thread')
    decided = dict(one.split('=', 1) for one in args.decided)
    results = run(script, setup, out, args.only, args.java_runs, args.reuse,
                  args.port_runs or (PORT_RUNS if script['running'] is True else 1), decided, args.paused and args.paused.resolve())
    (out / 'result.json').write_text(json.dumps(results, indent=1))
    print(report(results))
    for name, why in left_out.items():
        print(f'NOT PLAYED    {name}: {why}')
    plain, java = (out if (out / side).exists() else args.reuse.resolve() for side in ('port-plain', 'java-1'))
    lines = sorted({line for port in out.glob('port*') if port.name != 'port-plain'
                    for line in new_complaints(port, plain / 'port-plain', java / 'java-1')})
    lines = unexpected(lines, setup)[0]
    quiet = []
    if args.threads == 'regions':
        for log in sorted(out.glob('port*/*/twin-server.log')):
            split, joined = moved(log.read_text(errors='replace'))
            print(f'{log.parent.relative_to(out)}: regions split {split} times and joined {joined} times')
            if not (split and joined) and not log.is_relative_to(out / 'port-plain'):
                quiet.append(str(log.parent.relative_to(out)))
        if quiet:
            print(f'PROVES NOTHING about threads: no regions split and joined in {", ".join(quiet)}')
    print('\n'.join(['The log complains only with the port:', *(f'    {line}' for line in lines)] if lines
                    else ['Nothing new in the log with the port']))
    expected = tomllib.loads(Path(setup['log']).read_text())['line'] if 'log' in setup else []
    whole = conclude(results, left_out, lines, quiet) | {'listed': listed(script, results, left_out, expected, decided)}
    (out / 'summary.json').write_text(json.dumps(whole, indent=1))
    return {'pass': 0, 'fail': 1, 'unsure': 2}[whole['conclusion']]


if __name__ == '__main__':
    end_together()
    sys.exit(main())
