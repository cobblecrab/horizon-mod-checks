"""Only for this try: 1 = the launcher's check from nothing, which keeps the parts, and a start beside it. 2 = only a start."""
import json
import sys
groups = [['launcher'], ['starts']] if sys.argv[1] == '1' else [['starts']]
print(json.dumps([{'number': f'{n:02}', 'about': g[0], 'pieces': g} for n, g in enumerate(groups, 1)]))
