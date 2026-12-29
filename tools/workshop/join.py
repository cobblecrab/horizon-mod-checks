#!/usr/bin/env python3
"""Joins the parts of one full run that were played on several computers.

    tools/workshop/join.py REPORT.json...            # prints the report, and ends like checks.py does
    tools/workshop/join.py --save REPORT.json...     # and saves it for the map, on the computer that has the project's files

Each part is the report.json of one `checks.py MOD --pieces ...`, see split.py. It is strict: every piece of a full run has to
be there exactly once, or its check is NOT TESTED, so a computer that broke off can't make a run look good. When several
parts did the same check, the worst answer counts. And parts that saw other files, another Horizon build or another mod are
refused.
"""
import argparse
import collections
import json
import os
import sys
from pathlib import Path

import checks
import cut
from checks import CHECKS, FAIL, NOT_PROVEN, NOT_TESTED, PASS, SKIPPED

WORST = (FAIL, NOT_TESTED, NOT_PROVEN, PASS, SKIPPED)
LEFT_OUT = 'not asked for'


class Mixed(ValueError):
    pass


def counted(pieces):
    """({piece: how often it was done}, [what is missing of those that were cut]). One that was cut was done as often as its rarest part."""
    found, cuts = collections.Counter(), {}
    for piece in pieces:
        whole, part, of = cut.read(piece)
        if of == 1:
            found[whole] += 1
        else:
            cuts.setdefault(whole, {}).setdefault(of, collections.Counter())[part] += 1
    gone = []
    for whole, ways in cuts.items():
        for of, parts in ways.items():
            gone += [cut.named(whole, n, of) for n in range(1, of + 1) if not parts[n]]
            # Doubled parts, or parts of two ways of cutting, count as done more than once
            found[whole] += max(parts.values()) if all(parts[n] for n in range(1, of + 1)) else 0
    return found, gone


def joined(key, title, rows, expected, situations=None):
    """One check's answer from all computers. `expected` is every piece of it: each has to be there exactly once. A computer
    can also have played it only as the base for something else; that adds no piece, but when it failed there it counts."""
    if not rows:
        return {'check': key, 'name': title, 'status': NOT_TESTED, 'note': 'no computer gave an answer', 'details': [], 'took': 0}
    worst = min(rows, key=lambda r: WORST.index(r['status']))
    if all('pieces' not in r for r in rows):  # whole checks, such as one that was done again here
        return worst
    done, parts_gone = counted(piece for r in rows for piece in r.get('pieces', expected))
    if strange := set(done) - set(expected):
        raise Mixed(f'nobody knows these pieces: {", ".join(sorted(strange))}')
    main = [r for r in rows if r.get('pieces', expected)]
    said = {**worst, 'took': max(r['took'] for r in rows), 'details': list(dict.fromkeys(d for r in rows for d in r['details'])),
            'note': '; '.join(dict.fromkeys(r['note'] for r in main if r['note']))}
    if any('different' in r for r in rows):
        every = [one for r in rows for one in r.get('different', ())]
        said['different'] = [one for i, one in enumerate(every) if one not in every[:i]]
    whys = [r.get('explained') for r in rows if r['status'] == NOT_PROVEN]
    said.pop('explained', None)
    missing, twice = [p for p in expected if not done[p]], [p for p in expected if done[p] > 1]
    told = [f'{len(expected) - len(missing) - len(twice)} of {len(expected)} pieces done exactly once'] if len(expected) > 1 or missing or twice else []
    said['note'] = '. '.join([*told, *([said['note']] if said['note'] else [])])
    said['details'] += [f'no answer: {p}' for p in missing] + [f'done {done[p]} times: {p}' for p in twice] + [f'no answer: {p}' for p in parts_gone]
    if situations and (silent := sorted(situations - {one for r in main for one in r.get('situations', ())})):
        said['details'] += [f'no answer about {len(silent)} of {len(situations)} situations: {", ".join(silent)}'[:600]]
        missing = missing or silent
    missing = missing or parts_gone
    said.pop('situations', None)
    if (missing or twice) and said['status'] != FAIL:
        said['status'] = NOT_TESTED
    skipped = [r for r in main if r['status'] == SKIPPED]
    if skipped and len(skipped) != len(main) and said['status'] not in (FAIL, NOT_TESTED):
        said['status'] = NOT_TESTED  # what passed elsewhere says nothing about these
        said['details'] += [f'skipped on one computer and not on another: {", ".join(r.get("pieces", expected))}. {r["note"]}' for r in skipped]
    if said['status'] == NOT_PROVEN and all(whys):
        said['explained'] = [why for part in whys for why in part]
    return said


def seen(parts):
    """The fingerprints of the whole run: each check's from the parts that did it. The public project hasn't got the files of
    a check it doesn't do, so what a part says about a check it left out doesn't matter."""
    marks = {'mod': parts[0]['marks']['mod'], 'checks': {}}
    for part in parts:
        if part['marks']['mod'] != marks['mod']:
            raise Mixed('the parts are not of the same run: they saw other files of the mod')
        for row in part['checks']:
            if row['note'] != LEFT_OUT:
                key, mark = row['check'], part['marks']['checks'].get(row['check'])
                if marks['checks'].setdefault(key, mark) != mark:
                    raise Mixed(f'the parts are not of the same run: "{key}" was not the same check everywhere')
    return marks


def join(parts, expected, situations=None):
    """One list of results with every check there is, from the reports of the parts and every piece of a full run. `situations` are
    all that each check has to have an answer about."""
    if not parts:
        raise Mixed('no parts')
    for what in ('mod', 'version', 'build'):
        if any(part[what] != parts[0][what] for part in parts):
            raise Mixed(f'the parts are not of the same run: they differ in "{what}"')
    seen(parts)
    packed = {r['note'] for part in parts for r in part['checks'] if r['check'] == 'package' and r['status'] == PASS}
    if len(packed) > 1:  # each computer packs it itself
        raise Mixed(f'the computers did not play the same package: {", ".join(sorted(packed))}')
    return [joined(key, title, [r for part in parts for r in part['checks'] if r['check'] == key and r['note'] != LEFT_OUT],
                   [p for p in expected if p.partition('/')[0] == key], (situations or {}).get(key)) for key, (title, *_) in CHECKS.items()]


def relied(parts, keys):
    """The planted mistakes that a part didn't play because of an old proof. Every one has to fit the files here."""
    found = {}
    for row in (r for part in parts for r in part['checks'] if r['check'] == 'mistakes'):
        for name, key in row.get('relied', {}).items():
            if keys.get(name) != key:
                raise Mixed(f'the proof of the planted mistake "{name}" is about other files than these')
            found[name] = key
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('report', nargs='*', type=Path)
    parser.add_argument('--save', action='store_true')
    args = parser.parse_args()
    try:
        parts = [json.loads(path.read_text()) for path in args.report]
        env = os.environ | checks.workshop()
        mod = checks.Mod(parts[0]['mod'], env, Path())
        results = join(parts, checks.every_piece(mod, relied(parts, mod.keys)), checks.every_situation(mod))
    except (OSError, ValueError, KeyError, IndexError) as error:
        print(f'NOT TESTED: the parts can\'t be joined: {error}')
        return 2
    one = parts[0]
    print(checks.report(f'{one["title"]}, from {len(parts)} computers', results, one['build'], Path('the part of each check')))
    if args.save:
        here = checks.saved.here(one['mod'])
        if seen(parts) != here:
            print('NOT SAVED for the map: the mod or the checks here are not the ones that were played')
            return 2
        checks.keep_proofs(one['mod'], env, [r for part in parts for r in part['checks']])
        print(f'Saved for the map: {checks.saved.save(one["mod"], one["version"], one["build"], here, results, CHECKS)}')
    return checks.code(results)


if __name__ == '__main__':
    sys.exit(main())
