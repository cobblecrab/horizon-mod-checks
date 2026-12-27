#!/usr/bin/env python3
"""Every single answer of a run, to compare a run on several computers with a whole one.

    tools/public/answers.py gather RUN_FOLDER ANSWERS.json          # RUN_FOLDER is where checks.py put its logs of one mod
    tools/public/answers.py compare WHOLE.json PART.json...         # ends with 1 when an answer differs or is missing

An answer is the status of a check, and below that what it said about each situation, each mistake on purpose and each fact.
How long something took and how fast it was are left out: they are never twice the same.
"""
import json
import sys
from pathlib import Path


def gather(run):
    said = {}
    for check in json.loads((run / 'report.json').read_text())['checks']:
        if check['note'] != 'not asked for':
            said[f'check {check["check"]}'] = check['status']
    for file in sorted(run.glob('*/result.json')):
        said |= {f'{file.parent.name}: {case["name"]}': case['verdict'] for case in json.loads(file.read_text())}
    for file in sorted(run.glob('*/breaks.json')):
        for one in json.loads(file.read_text()):
            # With several threads a mistake shows by chance, so how often isn't the same twice
            said[f'mistake: {one["name"]}'] = 'could not be tried' if one['error'] else 'noticed' if one['noticed'] else 'not noticed'
    if (run / 'facts/facts.json').exists():
        facts = json.loads((run / 'facts/facts.json').read_text())
        said |= {'facts: compared': facts['compared'], 'facts: different': sorted(facts['different'])}
    return said


def compare(whole, parts):
    """[(answer, in the whole run, in the parts)] that aren't the same. What several parts did has to be the same in all of
    them, but of a whole check only the worst answer counts, because a part only has some of its pieces."""
    wrong, bad = [], ('FAIL', 'NOT TESTED', 'NOT PROVEN', 'PASS', 'SKIPPED')
    for name in sorted({*whole, *(n for part in parts for n in part)}):
        there = [part[name] for part in parts if name in part]
        if name.startswith('check ') and there:
            there = [min(there, key=bad.index)]
        if not there or name not in whole or any(answer != whole[name] for answer in there):
            wrong.append((name, whole.get(name, 'no answer'), there or 'no answer'))
    return wrong


def main():
    if len(sys.argv) == 4 and sys.argv[1] == 'gather':
        Path(sys.argv[3]).write_text(json.dumps(gather(Path(sys.argv[2])), indent=1))
        return 0
    if len(sys.argv) < 4 or sys.argv[1] != 'compare':
        print(__doc__)
        return 2
    whole, *parts = (json.loads(Path(name).read_text()) for name in sys.argv[2:])
    wrong = compare(whole, parts)
    for name, one, other in wrong:
        print(f'{name}\n    whole run: {one}\n    in parts:  {other}')
    print(f'{len(whole)} answers in the whole run, {len(wrong)} not the same in the parts')
    return bool(wrong)


if __name__ == '__main__':
    sys.exit(main())
