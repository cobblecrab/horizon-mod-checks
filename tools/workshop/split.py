#!/usr/bin/env python3
"""Divides a full run into groups for several computers that take about equally long, so that no slow one holds up the rest.

    tools/workshop/split.py MOD COMPUTERS FOLDER    # writes FOLDER/<number>.json for each, for checks.py --pieces, and tells the plan

It takes fewer than COMPUTERS when more wouldn't make it quicker. FOLDER/all.json has every group with a name.

    tools/workshop/split.py MOD --learn RUN...      # takes the times from the logs of finished runs: the folders with report.json

The pieces come from checks.py: a whole check, one world of a check that plays (each has a server of its own), or one
mistake made on purpose, or one size of a scene of the speed check. Nothing is left out and nothing is there twice; join.py looks at that again when all are done.
The times were measured, and are in tools/workshop/times/. A piece that was never measured counts as the longest of its kind,
until it has been.
"""
import argparse
import collections
import itertools
import json
import os
import sys
from pathlib import Path

import checks

TIMES = Path(__file__).resolve().parent / 'times'
UNKNOWN = 1200  # seconds, for a kind that was never measured at all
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


def split(pieces, count, took, base):
    """The pieces in `count` groups, as [(seconds, [piece])]. `took(piece)` is how long one takes. `base(piece)` is the check
    that has to be played whole beside it, or None: that costs a group its time once, and then holds that check's pieces too."""
    whole = {need: sum(took(p) for p in pieces if kind(p) == need) for need in sorted({base(p) for p in pieces} - {None})}  # sorted, so that it is the same every time
    order = sorted(together(pieces), key=lambda some: sum(map(took, some)), reverse=True)
    needing = {need: sum(base(p) == need for p in pieces) for need in whole}

    def cost(group):
        needs = {base(p) for p in group} - {None}
        return sum(whole[n] for n in needs) + sum(took(p) for p in group if kind(p) not in needs)

    best = None
    # A base is dear, so it can be better to give all that need it to a few computers: try every number of them
    for limits in itertools.product(*(range(1, min(count, n) + 1) for n in needing.values())):
        allowed = dict(zip(needing, limits))
        groups, first = [[] for _ in range(count)], {}
        start = 0
        for need, many in allowed.items():  # each kind gets computers of its own as long as there are enough
            first[need] = [(start + n) % count for n in range(many)]
            start += many
        for some in sorted(order, key=lambda some: base(some[0]) is None):
            places = first[base(some[0])] if base(some[0]) else range(count)
            to = min(places, key=lambda n: (cost([*groups[n], *some]), len(groups[n])))
            groups[to] += some
        slowest = max(map(cost, groups))
        if best is None or slowest < best[0]:
            best = slowest, groups
    return sorted(((cost(g), g) for g in best[1] if g), key=lambda g: g[0], reverse=True)


def plan(mod, count, without=()):
    """(the groups, the pieces that only have a guess)."""
    known, longest = times(mod.id)
    every = checks.every_piece(mod)
    if unknown := set(without) - {*every, *map(kind, every)}:
        raise SystemExit(f'nothing to leave out is called {", ".join(sorted(unknown))}')
    pieces = [p for p in every if not {p, kind(p)} & set(without)]
    threads = {f'mistakes/{r["name"]}': r.get('threads', False) for r in mod.own_mistakes()}
    # Mistakes with several threads take much longer, so a new one of those isn't judged by the others
    slowest = {on: max((t for p, t in known.items() if threads.get(p) == on), default=longest.get('mistakes', UNKNOWN)) for on in (True, False)}

    def took(piece):
        if piece == 'mistakes':  # only looks up the old proofs
            return 1
        return known.get(piece, slowest[threads[piece]] if piece in threads else longest.get(kind(piece), UNKNOWN))
    def divided(among):
        return split(pieces, among, took, lambda p: ('regions' if threads[p] else 'twin') if p in threads else None)
    groups = divided(count)
    # Getting a computer ready takes minutes too, so take no more of them than make it quicker
    groups = next((fewer for among in range(1, len(groups)) if (fewer := divided(among))[0][0] <= groups[0][0]), groups)
    given = [p for _, group in groups for p in group]
    if sorted(given) != sorted(pieces):
        raise SystemExit('the groups are not the whole run')
    return groups, [p for p in pieces if p not in known]


def about(seconds, group):
    """A name for a group that says what takes its time."""
    many = collections.Counter(map(kind, group))
    return f'{seconds / 60:.0f} min, ' + ', '.join(f'{key} {n}' if n > 1 else key for key, n in many.most_common(3)) + (' and more' if len(many) > 3 else '')


def learned(mod, run):
    """{piece: seconds} from the logs of one run."""
    found = {r['check']: r['took'] for r in json.loads((run / 'report.json').read_text())['checks']
             if r['note'] != 'not asked for'}
    for key, at_once in AT_ONCE.items():
        played = {}
        for script in mod.scripts_there():
            for world in checks.worlds(script, key):
                seconds = [int(p.read_text()) for p in (run / f'{script.stem}-{key}').glob(f'*/{world}/took')]
                if seconds:
                    played[f'{key}/{script.stem}:{world}'] = max(1, *seconds, sum(seconds) / at_once)
        # A world that had to be played twice, or a game that was made first, is only in the time of the whole check
        more = found[key] / sum(played.values()) if played and key in found else 1
        found |= {piece: took * more for piece, took in played.items()}
    if 'speed' in found and (run / 'speed/speed.json').exists():  # with the time for what every size needs, such as the game with the idle mod
        rows = json.loads((run / 'speed/speed.json').read_text())
        rest = max(0, found['speed'] - sum(r.get('took', 0) for r in rows))
        found |= {f'speed/{r["scene"]} x{r["copies"]}': r['took'] + rest for r in rows if 'took' in r}
    for file in run.glob('mistakes-*/breaks.json'):
        found |= {f'mistakes/{b["name"]}': b['took'] for b in json.loads(file.read_text()) if 'took' in b}
    return {p: round(t) for p, t in found.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('mod')
    parser.add_argument('computers', type=int, nargs='?')
    parser.add_argument('folder', type=Path, nargs='?')
    parser.add_argument('--learn', type=Path, nargs='+', metavar='RUN')
    parser.add_argument('--without', action='append', default=[], metavar='PIECE', help='a piece, or a whole check, that is left out; join.py says NOT TESTED until it is there')
    args = parser.parse_args()
    mod = checks.Mod(args.mod, os.environ | checks.workshop(), Path())
    if args.learn:
        there = set(checks.every_piece(mod))
        now = {**times(mod.id)[0], **{p: t for run in args.learn for p, t in learned(mod, run).items()}}
        TIMES.mkdir(exist_ok=True)
        (TIMES / f'{mod.id}.json').write_text(json.dumps({p: now[p] for p in sorted(now) if p in there}, indent=1) + '\n')
        print(f'{sum(p in now for p in there)} of {len(there)} pieces have a time')
        return 0
    if not args.folder or args.computers < 1:
        parser.error('how many computers, and which folder?')
    groups, guessed = plan(mod, args.computers, args.without)
    args.folder.mkdir(parents=True)
    named = [{'number': f'{n:02}', 'about': about(seconds, group), 'pieces': group} for n, (seconds, group) in enumerate(groups, 1)]
    (args.folder / 'all.json').write_text(json.dumps(named))
    for number, (seconds, group) in enumerate(groups, 1):
        (args.folder / f'{number:02}.json').write_text(json.dumps(group, indent=1))
        print(f'{number:02}: about {seconds / 60:.0f} min, {len(group)} pieces: {", ".join(group)}'[:400])
    print(f'{sum(len(g) for _, g in groups)} pieces, each once.' + (f' Left out: {", ".join(args.without)}.' if args.without else '') + (f' No time yet, so a guess: {", ".join(guessed)}'[:600] if guessed else ''))
    return 0


if __name__ == '__main__':
    sys.exit(main())
