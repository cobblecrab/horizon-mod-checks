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
import sys
from pathlib import Path

import checks
import cut
import join

TIMES = Path(__file__).resolve().parent / 'times'
UNKNOWN = 1200  # seconds, for a kind that was never measured at all
# Seconds a check takes for a world with nearly nothing in it, on GitHub's computers. Every part of a world costs that again
READY = {'twin': 30, 'parallel': 50, 'regions': 30, 'world': 50, 'update': 35}
FROM_NOTHING = 150  # the computer that plays the launcher's check gets nothing ready-made, see ../public/checks.yml
# How many servers a check has going at once, see twin.py: the seconds of its worlds count for less than they are
AT_ONCE = {'twin': 6, 'world': 6, 'update': 6, 'parallel': 3, 'regions': 3}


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


def length(piece, whole):
    """How long one part of something takes that takes `whole` seconds: getting the servers ready isn't cut."""
    of = cut.read(piece)[2]
    ready = min(whole, READY.get(kind(piece), 0))
    return ready + (whole - ready) / of


def pack(bundles, limit, took, base, most):
    """The pieces in groups that take `limit` seconds at most, as few as it finds, or None when one is too long and can't be
    cut. A bundle is what one computer gets whole. Too long a bundle is cut in as few parts as fit."""
    def cost(group):
        """`base(piece)` is what has to be played beside a piece, to compare with. It costs a group its time once."""
        return sum(map(took, group | {need for p in group for need in base(p)}))

    ready = []
    for some in bundles:
        for of in range(1, min(most(p) for p in some) + 1):
            parts = [frozenset(cut.named(p, n, of) for p in some) for n in range(1, of + 1)]
            if cost(parts[0]) <= limit:
                ready += parts
                break
        else:
            return None
    groups = []
    for some in sorted(ready, key=lambda some: (-cost(some), sorted(some))):
        # Where it adds the least, so what needs the same base comes together. Then the fullest, so that the rest stays free
        fits = [(cost(group | some) - cost(group), -cost(group), n) for n, group in enumerate(groups) if cost(group | some) <= limit]
        if fits:
            groups[min(fits)[2]] |= some
        else:
            groups.append(some)
    return [(cost(group), sorted(group)) for group in groups]


def split(pieces, count, took, base=lambda piece: (), most=lambda piece: 1):
    """The pieces in at most `count` groups that are done as early as possible, as [(seconds, [piece])], the longest first."""
    bundles = together(pieces)
    low, high, best = 0, sum(took(p) + sum(map(took, base(p))) for p in pieces) + 1, None
    while high - low > max(5, low / 100):
        limit = (low + high) / 2
        groups = pack(bundles, limit, took, base, most)
        if groups is not None and len(groups) <= count:
            best, high = groups, limit
        else:
            low = limit
    best = best or pack(bundles, high, took, base, most)
    return sorted(best, key=lambda g: (-g[0], g[1]))


def plan(mod, count, without=()):
    """(the groups, the pieces that only have a guess)."""
    known, longest = times(mod.id)
    every = checks.every_piece(mod)
    if unknown := set(without) - {*every, *map(kind, every)}:
        raise SystemExit(f'nothing to leave out is called {", ".join(sorted(unknown))}')
    pieces = [p for p in every if not {p, kind(p)} & set(without)]
    mistakes = {f'mistakes/{r["name"]}': r for r in mod.own_mistakes()}
    # Mistakes with several threads take much longer, so a new one of those isn't judged by the others
    slowest = {on: max((t for p, t in known.items() if p in mistakes and mistakes[p].get('threads', False) == on), default=longest.get('mistakes', UNKNOWN)) for on in (True, False)}

    @functools.cache
    def took(piece):
        whole = cut.read(piece)[0]
        if whole == 'mistakes':  # only looks up the old proofs
            return 1
        if whole == 'launcher':
            return known.get(whole, longest.get(whole, UNKNOWN)) + FROM_NOTHING
        return length(piece, known.get(whole, slowest[mistakes[whole].get('threads', False)] if whole in mistakes else longest.get(kind(whole), UNKNOWN)))

    @functools.cache
    def base(piece):
        """The worlds that have to be played whole beside a planted mistake, and Horizon's check of the source beside what needs it."""
        if piece in ('tests', 'lint', 'package'):
            return tuple(need for need in checks.NEEDED[piece] if need in every)
        if piece not in mistakes:
            return ()
        key, script = 'regions' if mistakes[piece].get('threads') else 'twin', next(s for s in mod.scripts_there() if s.stem == 'twin')
        needed = mod.base_worlds(mistakes[piece], script)
        return tuple(p for p in every if kind(p) == key and (needed is None or p.partition(f'{key}/twin:')[2] in needed))
    groups = split(pieces, count, took, base, functools.cache(lambda piece: checks.most_parts(mod, piece)))
    given, gone = join.counted(p for _, group in groups for p in group)
    if gone or given != collections.Counter(pieces):
        raise SystemExit('the groups are not the whole run')
    return groups, [p for p in pieces if p not in known]


def pile(mods, count, without=()):
    """The groups of several mods in one pile, as [(seconds, mod, [piece])], for `count` computers together. Each computer builds one mod."""
    most, guessed = {mod.id: 1 for mod in mods}, []
    if len(mods) > count:
        raise SystemExit(f'{len(mods)} mods need as many computers')
    plans = {}

    @functools.cache
    def planned(name, many):
        return plan(next(m for m in mods if m.id == name), many, without)
    plans = {mod.id: planned(mod.id, 1) for mod in mods}
    for _ in range(count - len(mods)):  # the next computer always helps the mod that would be done last
        last = max(plans, key=lambda name: plans[name][0][0][0])
        most[last] += 1
        plans[last] = planned(last, most[last])
    slowest = max(groups[0][0] for groups, _ in plans.values())
    for name in plans:  # a computer that makes nothing quicker isn't taken
        for many in range(1, most[name]):
            if planned(name, many)[0][0][0] <= slowest:
                plans[name] = planned(name, many)
                break
    guessed = [f'{name}: {p}' for name, (_, some) in plans.items() for p in some]
    return sorted(((seconds, name, group) for name, (groups, _) in plans.items() for seconds, group in groups), key=lambda g: (-g[0], g[1], g[2])), guessed


def about(seconds, group):
    """A name for a group that says what takes its time."""
    many = collections.Counter(map(kind, group))
    return f'{seconds / 60:.0f} min, ' + ', '.join(f'{key} {n}' if n > 1 else key for key, n in many.most_common(3)) + (' and more' if len(many) > 3 else '')


def learned(mod, run):
    """{piece: seconds} from the logs of one run."""
    rows = [r for r in json.loads((run / 'report.json').read_text())['checks'] if r['note'] != 'not asked for']
    found, done, parts = {r['check']: r['took'] for r in rows}, {r['check']: r.get('pieces', ()) for r in rows}, {}
    for key, at_once in AT_ONCE.items():
        played = {}
        for script in mod.scripts_there():
            for world in checks.worlds(script, key):
                seconds = [int(p.read_text()) for p in (run / f'{script.stem}-{key}').glob(f'*/{world}/took')]
                if seconds:
                    piece = f'{key}/{script.stem}:{world}'
                    # A computer that had one part of it says how long the whole would take
                    of = next((of for whole, _, of in map(cut.read, done.get(key, ())) if whole == piece), 1)
                    took = max(1, *seconds, sum(seconds) / at_once)
                    ready = min(took, READY[key])
                    played[piece], parts[piece] = took, lambda t, of=of, ready=ready: ready + (t - ready) * of if t > ready else t
        # A world that had to be played twice, or a game that was made first, is only in the time of the whole check
        more = found[key] / sum(played.values()) if played and key in found else 1
        found |= {piece: parts[piece](took * more) for piece, took in played.items()}
    if 'speed' in found and (run / 'speed/speed.json').exists():  # with the time for what every size needs, such as the game with the idle mod
        rows = json.loads((run / 'speed/speed.json').read_text())
        rest = max(0, found['speed'] - sum(r.get('took', 0) for r in rows))
        found |= {f'speed/{r["scene"]} x{r["copies"]}': r['took'] + rest for r in rows if 'took' in r}
    for file in run.glob('mistakes-*/breaks.json'):
        found |= {f'mistakes/{b["name"]}': b['took'] for b in json.loads(file.read_text()) if 'took' in b}
    return {p: round(t) for p, t in found.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('what', nargs='+', metavar='MOD... COMPUTERS FOLDER')
    parser.add_argument('--learn', type=Path, nargs='+', metavar='RUN')
    parser.add_argument('--without', action='append', default=[], metavar='PIECE', help='a piece, or a whole check, that is left out; join.py says NOT TESTED until it is there')
    args = parser.parse_args()
    env = os.environ | checks.workshop()
    if args.learn:
        mod = checks.Mod(args.what[0], env, Path())
        there = set(checks.every_piece(mod))
        now = {**times(mod.id)[0], **{p: t for run in args.learn for p, t in learned(mod, run).items()}}
        TIMES.mkdir(exist_ok=True)
        (TIMES / f'{mod.id}.json').write_text(json.dumps({p: now[p] for p in sorted(now) if p in there}, indent=1) + '\n')
        print(f'{sum(p in now for p in there)} of {len(there)} pieces have a time')
        return 0
    if len(args.what) < 3 or not args.what[-2].isdigit() or int(args.what[-2]) < 1:
        parser.error('which mods, how many computers, and which folder?')
    *names, computers, folder = args.what
    mods, folder = [checks.Mod(name, env, Path()) for name in dict.fromkeys(names)], Path(folder)
    groups, guessed = pile(mods, int(computers), args.without)
    folder.mkdir(parents=True)
    named = [{'number': f'{n:02}', 'mod': mod, 'about': about(seconds, group), 'pieces': group} for n, (seconds, mod, group) in enumerate(groups, 1)]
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
