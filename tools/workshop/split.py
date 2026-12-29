#!/usr/bin/env python3
"""Divides a full run into groups for several computers that take about equally long, so that no slow one holds up the rest.

    tools/workshop/split.py MOD... COMPUTERS FOLDER    # writes FOLDER/<number>.json for each, for checks.py --pieces, and tells the plan

It takes fewer than COMPUTERS when more wouldn't make it quicker. FOLDER/all.json has every group with its mod and a name.

    tools/workshop/split.py MOD --learn RUN...      # takes the times from the logs of finished runs: the folders with report.json

The pieces come from checks.py: a whole check, one world of a check that plays (each has a server of its own), or one
mistake made on purpose, or one size of a scene of the speed check. A world that would hold up the rest is cut in parts by
itself, see ../twin/cut.py, so nobody has to split a new test by hand. Nothing is left out and nothing is there twice; join.py looks at that again when all are done.
The times were measured, and are in tools/workshop/times/. A piece that was never measured counts as the longest of its kind,
until it has been.
"""
import argparse
import collections
import functools
import itertools
import json
import os
import re
import sys
from pathlib import Path

import checks
import cut
import join
import twin

TIMES = Path(__file__).resolve().parent / 'times'
UNKNOWN = 1200  # seconds, for a kind that was never measured at all
# Seconds a check takes for a world with nearly nothing in it, on GitHub's computers. Every part of a world costs that again
READY = {'twin': 15, 'parallel': 20, 'regions': 6, 'world': 15, 'update': 4}
# Games that a check needs besides the mod's own. One computer builds each and hands it to the others, see games.py: what that costs one of those
BUILT = {'regions': ('the game with pauses', 5), 'update': ('the game of the version before', 5)}
LATER = {'regions': 70, 'update': 70}  # seconds after its own game is ready that a computer has it and those servers can start
READ_AGAIN = 20  # what a speed scene takes longer when it looks slow by chance: 75 seconds, but only 2 of 11 did
# How the seconds of the pieces make up the time of a computer, from what 48 computers took on December 29, 2026
BEFORE = 135  # building the game with the mod before anything plays, and writing down the answers at the end
BUILDS_ANYWAY = 55  # of that, the launcher's build with what's kept. Its check builds it from nothing, and the rest waits
FROM_NOTHING = 60  # what else such a computer builds first, because it gets nothing ready-made
ALONE_FIRST = 15  # what a computer with a speed scene does before it: waiting until all is quiet
SERVER = 0.85  # what a second of a server costs, because pieces fill each other's gaps
PROGRAM = 0.4  # and one of a program that runs beside the servers
GUESSED = 4  # so many servers usually play side by side
CLOCK = {'stopped': False, 'running': True, 'reopened': 'reopen'}  # as recorded.py calls them


def kind(piece):
    return piece.partition('/')[0]


def together(pieces):
    """The pieces in bundles that one computer has to get whole. The original plays the same for some of the checks, so beside
    each other they need it once, and apart each of them would play it again."""
    out = {}
    for piece in pieces:
        key, _, world = piece.partition('/')
        clock = checks.CLOCKS.get(key)
        out.setdefault((clock, world) if clock and world else piece, []).append(piece)
    return list(out.values())


def times(mod):
    """{piece: seconds}, and the longest of each kind of every mod."""
    all_of_them = {p.stem: json.loads(p.read_text()) for p in TIMES.glob('*.json')}
    longest = {}
    for piece, took in itertools.chain.from_iterable(t.items() for t in all_of_them.values()):
        longest[kind(piece)] = max(took, longest.get(kind(piece), 0))
    return all_of_them.get(mod, {}), longest


def slowest_server(mod):
    """{world of a check: how long the slowest of its servers plays, and the slowest one with our mod}."""
    file = TIMES / 'alone' / f'{mod}.json'
    return json.loads(file.read_text()) if file.exists() else {}


def without_original(mod, folder):
    """Says for a piece, also for one part of a world, whether the games without our mod don't have to play there, because `folder` has
    what they said, see ../twin/recorded.py. They answered for one cut of a world, and for another cut they play again."""
    if not folder or not Path(folder).is_dir():
        return lambda piece: False
    tool, there = twin.tool_version(), {True: set(), False: set(), 'reopen': set()}
    for about in map(json.loads, (p.read_text() for p in Path(folder).glob('*/about.json'))):
        if about['tool'] == tool and about['one'] == 'java-1':
            there[about['running']].add(frozenset(about['cases']))

    @functools.cache
    def recorded(piece):
        whole, part, of = cut.read(piece)
        key, _, place = whole.partition('/')
        stem, _, world = place.partition(':')
        script = next((s for s in mod.scripts_there() if s.stem == stem), None) if key in checks.CLOCKS else None
        clock = CLOCK[checks.CLOCKS[key]] if script else None
        cases = checks.situations(script, key).get(world, ()) if script else ()
        if not cases:
            return False
        here = cut.cut(cases, part, of, clock is True)
        needed, most = {c['name'] for c in here if not c['left out']}, {c['name'] for c in here}
        return any(needed <= said <= most for said in there[clock])
    return recorded


def only_ours(mod):
    """{piece: seconds} of the worlds in which only our mod plays."""
    file = TIMES / 'ours' / f'{mod}.json'
    return json.loads(file.read_text()) if file.exists() else {}


def length(piece, whole):
    """How long one part of something takes that takes `whole` seconds: getting the servers ready isn't cut."""
    of = cut.read(piece)[2]
    ready = min(whole, READY.get(kind(piece), 0))
    return ready + (whole - ready) / of


def pack(bundles, limit, took, base, most, alone=lambda piece: 0):
    """The pieces in groups that take `limit` seconds at most, as few as it finds. A bundle is what one computer gets whole.
    Too long a bundle is cut in as few parts as fit. What is still too long then gets a computer for itself, so it doesn't decide how
    much the others get. `alone(piece)` is how long the slowest server of it plays: nothing beside it makes that shorter."""
    def cost(group):
        """`base(piece)` is what has to be played beside a piece, to compare with. It costs a group its time once."""
        every = group | {need for p in group for need in base(p)}
        parts = collections.Counter(cut.read(p)[0] for p in every)  # one server plays all parts of a world that are here
        # The speed check waits until nothing else plays, and everything waits for the launcher's build and for the check of the source, so those times always come on top
        quiet = {p for p in every if kind(p) in ('speed', 'launcher', 'source')}
        beside = sum(took(p) * (SERVER if kind(p) in checks.CLOCKS else PROGRAM) for p in every - quiet)
        # A check plays its scripts one after the other, and the worlds of a script side by side
        turns = collections.defaultdict(lambda: collections.defaultdict(int))
        for p in every - quiet:
            if long := alone(p) * parts[cut.read(p)[0]]:
                check, script = (kind(p), p.partition('/')[2].partition(':')[0]) if kind(p) in checks.CLOCKS else (p, '')
                turns[check][script] = max(turns[check][script], long)
        kinds = set(map(kind, every))
        return BEFORE + FROM_NOTHING * ('launcher' in kinds) + ALONE_FIRST * ('speed' in kinds) + sum(map(took, quiet)) + max(beside, *(LATER.get(check, 0) + sum(scripts.values()) for check, scripts in turns.items()), 0)

    ready = []
    for some in bundles:
        for of in range(1, min(most(p) for p in some) + 1):
            parts = [frozenset(cut.named(p, n, of) for p in some) for n in range(1, of + 1)]
            if all(cost(p) <= limit for p in parts):
                break
        ready += parts
    groups = []
    for some in sorted(ready, key=lambda some: (-cost(some), sorted(some))):
        # Where it adds the least, so what needs the same base comes together. Then the fullest, so that the rest stays free
        fits = [(cost(group | some) - cost(group), -cost(group), n) for n, group in enumerate(groups) if cost(group | some) <= limit]
        if fits:
            groups[min(fits)[2]] |= some
        else:
            groups.append(some)
    return [(cost(group), sorted(group)) for group in groups]


def split(pieces, count, took, base=lambda piece: (), most=lambda piece: 1, alone=lambda piece: 0):
    """The pieces in at most `count` groups that are done as early as possible, as [(seconds, [piece])], the longest first."""
    bundles = together(pieces)
    low, high, best = 0, BEFORE + sum(max(took(p), alone(p)) + sum(map(took, base(p))) for p in pieces) + 1, None
    while high - low > max(5, low / 100):
        limit = (low + high) / 2
        groups = pack(bundles, limit, took, base, most, alone)
        if len(groups) <= count:
            best, high = groups, limit
        else:
            low = limit
    best = best or pack(bundles, high, took, base, most, alone)
    return sorted(best, key=lambda g: (-g[0], g[1]))


def shorter(group, most):
    """Whether more computers could make this group shorter: not when it's one bundle that is cut as small as can be."""
    return len(together(group)) > 1 or any(cut.read(p)[2] < most(p) for p in group)


def known_about(mod, without=(), recorded=None):
    """(the pieces of a mod, those with a time, and what `split` asks about them: what one takes, what it's compared with, in how many
    parts it can be cut, and how long its slowest server plays)."""
    known, longest = times(mod.id)
    said, ours = without_original(mod, recorded), only_ours(mod.id)
    slow = slowest_server(mod.id)
    every = checks.every_piece(mod)
    if unknown := set(without) - {*every, *map(kind, every)}:
        raise SystemExit(f'nothing to leave out is called {", ".join(sorted(unknown))}')
    pieces = [p for p in every if not {p, kind(p)} & set(without)]
    mistakes = {f'mistakes/{r["name"]}': r for r in mod.own_mistakes()}
    # Mistakes with several threads take much longer, so a new one of those isn't judged by the others
    slowest = {on: max((t for p, t in known.items() if p in mistakes and mistakes[p].get('threads', False) == on), default=longest.get('mistakes', UNKNOWN)) for on in (True, False)}

    built = dict(BUILT.values())

    @functools.cache
    def took(piece):
        whole = cut.read(piece)[0]
        if whole == 'mistakes':  # only looks up the old proofs
            return 1
        if whole == 'own':  # the mod has no program of its own
            return 0
        if whole in built:
            return built[whole]
        if whole == 'launcher':
            return max(0, known.get(whole, longest.get(whole, UNKNOWN)) - BUILDS_ANYWAY)  # measured where nothing ready-made was there
        if whole in known and kind(whole) == 'speed':
            return known[whole] + READ_AGAIN
        if whole in ours and said(piece):
            return length(piece, ours[whole])
        return length(piece, known.get(whole, slowest[mistakes[whole].get('threads', False)] if whole in mistakes else longest.get(kind(whole), UNKNOWN)))

    @functools.cache
    def base(piece):
        """The worlds that have to be played whole beside a planted mistake, and Horizon's check of the source beside what needs it."""
        if piece in ('tests', 'lint', 'package'):
            return tuple(need for need in checks.NEEDED[piece] if need in every)
        if kind(piece) in BUILT:
            return (BUILT[kind(piece)][0],)
        if piece not in mistakes:
            return ()
        key, script = 'regions' if mistakes[piece].get('threads') else 'twin', next(s for s in mod.scripts_there() if s.stem == 'twin')
        needed = mod.base_worlds(mistakes[piece], script)
        return tuple(p for p in every if kind(p) == key and (needed is None or p.partition(f'{key}/twin:')[2] in needed)) + (BUILT['regions'][0],) * (key == 'regions')
    @functools.cache
    def alone(piece):
        whole = cut.read(piece)[0]
        if whole in slow:
            return length(piece, slow[whole][said(piece)])
        return 0 if kind(whole) in checks.CLOCKS or whole in built else took(piece)
    most = functools.cache(lambda piece: checks.most_parts(mod, cut.read(piece)[0]))
    return pieces, known, (took, base, most, alone)


def plan(mod, count, without=(), recorded=None, about=None):
    """(the groups, the pieces that only have a guess, how long the longest takes that more computers could make shorter)."""
    pieces, known, asked = about or known_about(mod, without, recorded)
    most = asked[2]
    groups = split(pieces, count, *asked)
    given, gone = join.counted(p for _, group in groups for p in group)
    if gone or given != collections.Counter(pieces):
        raise SystemExit('the groups are not the whole run')
    return groups, [p for p in pieces if p not in known], max((seconds for seconds, group in groups if shorter(group, most)), default=0)


def pile(mods, count, without=(), recorded=None):
    """The groups of several mods in one pile, as [(seconds, mod, [piece])], for `count` computers together. Each computer builds one mod."""
    if len(mods) > count:
        raise SystemExit(f'{len(mods)} mods need as many computers')
    asked = {mod.id: known_about(mod, without, recorded) for mod in mods}

    @functools.cache
    def planned(name, many):
        return plan(next(m for m in mods if m.id == name), many, without, recorded, asked[name])
    # About how many each needs, so that not every number from 1 on is tried
    low, high, most = 0, 10 ** 6, {mod.id: 1 for mod in mods}
    while high - low > max(5, low / 100):
        limit = (low + high) / 2
        need = {name: len(pack(together(pieces), limit, *questions)) for name, (pieces, _, questions) in asked.items()}
        if sum(need.values()) <= count:
            most, high = need, limit
        else:
            low = limit
    plans = {name: planned(name, many) for name, many in most.items()}
    for _ in range(count - sum(most.values())):  # the next computer always helps the mod that would be done last
        last = max(plans, key=lambda name: plans[name][2])
        if not plans[last][2]:
            break
        most[last] += 1
        plans[last] = planned(last, most[last])
    slowest = max(longest for _, _, longest in plans.values())
    for name, many in most.items():  # a computer that makes nothing quicker isn't taken
        while many > 1 and planned(name, many - 1)[2] <= slowest:
            many -= 1
            plans[name] = planned(name, many)
    guessed = [f'{name}: {p}' for name, (_, some, _) in plans.items() for p in some]
    return sorted(((seconds, name, group) for name, (groups, _, _) in plans.items() for seconds, group in groups), key=lambda g: (-g[0], g[1], g[2])), guessed


def handing(groups):
    """Who builds which game for the others: [(what this group gives, [what it gets])]. Everybody gives one game at most, the group
    with the least to do first, but one that builds a lot for its own pieces only when there is no other, and builds it itself where nobody else needs it."""
    out = [(None, []) for _ in groups]
    for mod in dict.fromkeys(mod for _, mod, _ in groups):
        for key in BUILT:
            need = [n for n, (_, name, group) in enumerate(groups) if name == mod and key in map(kind, group)]
            free = [n for n in need if not out[n][0]]
            if len(need) > 1 and free:
                giver = min(free, key=lambda n: (len({'launcher', 'source', 'lint', 'tests'} & set(groups[n][2])), groups[n][0]))
                out[giver] = key, out[giver][1]
                for n in need:
                    if n != giver:
                        out[n][1].append(key)
    return out


def about(seconds, group):
    """A name for a group that says what takes its time."""
    many = collections.Counter(map(kind, group))
    return f'{seconds / 60:.0f} min, ' + ', '.join(f'{key} {n}' if n > 1 else key for key, n in many.most_common(3)) + (' and more' if len(many) > 3 else '')


def shares(run):
    """{server's folder: the seconds of this computer it cost}. While several servers play side by side they share the seconds, so all
    of them together are the time in which anything played at all. One that plays alone at the end counts for half: with more
    to do on that computer, something else would have played beside it. What an earlier run said never played here, so that is a guess."""
    there = {file.parent: int(file.read_text()) for file in run.glob('*/*/*/took')}
    began = {place: ((place / 'took').stat().st_mtime - took, (place / 'took').stat().st_mtime) for place, took in there.items() if not (place / 'recorded').exists()}
    out, moments = dict.fromkeys(began, 0.0), sorted({t for times in began.values() for t in times})
    for since, until in itertools.pairwise(moments):
        playing = [place for place, (begin, end) in began.items() if begin <= since and end >= until]
        for place in playing:
            out[place] += (until - since) / max(2, len(playing))
    return out | {place: took / GUESSED for place, took in there.items() if place not in began}


def learned(mod, run, ours=False, alone=False):
    """{piece: seconds} from the logs of one run. With `ours` only the worlds, and only what our mod's own servers took. With `alone`
    what the slowest server of each world took."""
    rows = [r for r in json.loads((run / 'report.json').read_text())['checks'] if r['note'] != 'not asked for']
    found, done = {r['check']: r['took'] for r in rows}, {r['check']: r.get('pieces', ()) for r in rows}
    cost = {file.parent: int(file.read_text()) for file in run.glob('*/*/*/took')} if alone else shares(run)
    for key in READY:
        for script in mod.scripts_there():
            for world in checks.worlds(script, key):
                sides = [(p.parts[-3], cost[p.parent]) for way in (key, *(['old-only'] if key == 'update' else []))
                         for p in (run / f'{script.stem}-{way}').glob(f'*/{world}/took')]
                if ours:
                    sides = [(side, seconds) for side, seconds in sides if re.fullmatch(r'port(-\d+)?', side)]
                piece = f'{key}/{script.stem}:{world}'
                # A server without the mod starts in the first world even when nothing is played there
                if sides and (not done.get(key) or piece in {cut.read(p)[0] for p in done[key]}):
                    # A computer that had one part of it says how long the whole would take
                    parts = [of for whole, _, of in map(cut.read, done.get(key, ())) if whole == piece]
                    of = parts[0] / len(parts) if parts else 1
                    took = max(1, (max if alone else sum)(seconds for _, seconds in sides))
                    ready = min(took, READY[key])
                    found[piece] = ready + (took - ready) * of
    if ours or alone:
        return {p: round(t) for p, t in found.items() if ':' in p}
    if 'speed' in found and (run / 'speed/speed.json').exists():  # with the time for what every size needs, such as the game with the idle mod
        # What looked slow by chance is played again, and nobody plans with that. What stays slow will be played again next time too
        rows = json.loads((run / 'speed/speed.json').read_text())
        rest = max(0, found['speed'] - sum(r.get('took', 0) for r in rows))
        found |= {f'speed/{r["scene"]} x{r["copies"]}': r['took'] - (0 if r.get('verdict') == 'slower' else r.get('again', 0)) + rest for r in rows if 'took' in r}
    if (run / 'hour/hour.json').exists():
        found |= {f'hour/{row["scene"]}': row['all'] for row in json.loads((run / 'hour/hour.json').read_text())}
    found |= {f'own/{said["name"]}': said['took'] for said in (json.loads(file.read_text()) for file in run.glob('own-*.json'))}
    for file in run.glob('mistakes-*/breaks.json'):
        found |= {f'mistakes/{b["name"]}': b['took'] for b in json.loads(file.read_text()) if 'took' in b}
    return {p: round(t) for p, t in found.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('what', nargs='+', metavar='MOD... COMPUTERS FOLDER')
    parser.add_argument('--learn', type=Path, nargs='+', metavar='RUN')
    parser.add_argument('--without', action='append', default=[], metavar='PIECE', help='a piece, or a whole check, that is left out; join.py says NOT TESTED until it is there')
    parser.add_argument('--recorded', type=Path, help='the folder with what the games without our mod said in earlier runs, so those worlds take less')
    args = parser.parse_args()
    env = os.environ | checks.workshop()
    if args.learn:
        mod = checks.Mod(args.what[0], env, Path())
        there = set(checks.every_piece(mod))
        slow = slowest_server(mod.id)
        for run in args.learn:
            ours = learned(mod, run, ours=True, alone=True)
            slow |= {p: [t, ours.get(p, t)] for p, t in learned(mod, run, alone=True).items()}
        (TIMES / 'alone').mkdir(parents=True, exist_ok=True)
        (TIMES / 'alone' / f'{mod.id}.json').write_text(json.dumps({p: slow[p] for p in sorted(slow) if p in there}) + '\n')
        now = {**times(mod.id)[0], **{p: t for run in args.learn for p, t in learned(mod, run).items()}}
        (TIMES / 'ours').mkdir(parents=True, exist_ok=True)
        file = TIMES / 'ours' / f'{mod.id}.json'
        ours = {**(json.loads(file.read_text()) if file.exists() else {}), **{p: t for run in args.learn for p, t in learned(mod, run, ours=True).items()}}
        file.write_text(json.dumps({p: ours[p] for p in sorted(ours) if p in there}, indent=1) + '\n')
        (TIMES / f'{mod.id}.json').write_text(json.dumps({p: now[p] for p in sorted(now) if p in there}, indent=1) + '\n')
        print(f'{sum(p in now for p in there)} of {len(there)} pieces have a time')
        return 0
    if len(args.what) < 3 or not args.what[-2].isdigit() or int(args.what[-2]) < 1:
        parser.error('which mods, how many computers, and which folder?')
    *names, computers, folder = args.what
    mods, folder = [checks.Mod(name, env, Path()) for name in dict.fromkeys(names)], Path(folder)
    groups, guessed = pile(mods, int(computers), args.without, args.recorded)
    folder.mkdir(parents=True)
    named = [{'number': f'{n:02}', 'mod': mod, 'about': about(seconds, group), 'pieces': group, 'gives': gives or '', 'gets': ' '.join(gets)}
             for n, ((seconds, mod, group), (gives, gets)) in enumerate(zip(groups, handing(groups)), 1)]
    (folder / 'all.json').write_text(json.dumps(named))
    for number, (seconds, mod, group) in enumerate(groups, 1):
        (folder / f'{number:02}.json').write_text(json.dumps(group, indent=1))
        print(f'{number:02}: about {seconds / 60:.0f} min, {mod}, {len(group)} pieces: {", ".join(group)}'[:400])
    cuts = {(mod, cut.read(p)[0]) for _, mod, g in groups for p in g if cut.read(p)[2] > 1}
    print(f'{len(groups)} computers, the longest about {groups[0][0] / 60:.0f} min. Every piece once, {len(cuts)} of them cut in parts.'
          + (f' Left out: {", ".join(args.without)}.' if args.without else '') + (f' No time yet, so a guess: {", ".join(guessed)}'[:600] if guessed else ''))
    return 0


if __name__ == '__main__':
    sys.exit(main())
