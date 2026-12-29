import sys, json, tomllib
from pathlib import Path
sys.path.insert(0, 'tools/workshop')
import checks, split
name, many = sys.argv[1], int(sys.argv[2])
import os
mod = checks.Mod(name, os.environ | {'HZ': '/nowhere', 'TAG': ''}, Path())
took = {**split.times(name)[0]}
pieces = sorted((p for p in checks.every_piece(mod) if p.startswith('regions')), key=lambda p: -took.get(p, 300))
groups = [[] for _ in range(min(many, len(pieces)))]
for p in pieces:
    min(groups, key=lambda g: sum(took.get(q, 300) for q in g)).append(p)
groups += [[f'mistakes/{b["name"]}'] for _ in range(3) for b in mod.planted() if b.get('threads')]
print(json.dumps([{'number': f'{n:02}', 'about': g[0][:60].replace(',', ''), 'pieces': g} for n, g in enumerate(groups, 1)]))
