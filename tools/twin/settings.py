"""Which settings of the original does nobody play? A setting that no test ever changes could do nothing at all, or do another one's work.

A setting is played when a script of the mod has a world with another value than its first one, or when a program in own.toml says that it
changes it: `settings = ["radius"]`, or `["generate*"]` for all with such a name. Settings that the original's code names with a variable are
called after the file and that variable, such as `GeOreConfig.java: name`. What can't be played has its reason in own.toml:

    [[setting]]
    name = "wheelType"
    why = "only the player's own window reads it: looked at there (B12)"
"""
import re
import tomllib
from fnmatch import fnmatchcase
from pathlib import Path

from everything import SETTING, code_only


def of_source(roots):
    """{setting: its first value, as the original's code says it}."""
    found = {}
    for file in sorted(file for root in roots for file in Path(root).rglob('*.java')):
        text = code_only(file.read_text(errors='replace'))
        for one in re.finditer(SETTING, text):
            first = re.match(r'"?\s*,\s*([^,)]+)', text[one.end(1):])
            first = first[1].strip() if first else ''
            found.setdefault(one[1], first.strip('"') if '"' in first else re.sub(r'(?<=[\d.])[dDfFlL]$', '', first))
        for one in re.finditer(r'\.\s*define(?:InRange|InList|Enum|List|ListAllowEmpty)?\(\s*([A-Za-z_]\w*)\s*,', text):
            found.setdefault(f'{file.name}: {one[1]}', '')  # many in a row, named by a variable
    return found


def same(one, other):
    try:
        return float(one) == float(other)
    except ValueError:
        return one.strip('"') == other.strip('"')


def unplayed(folder, roots):
    """[(setting, why nobody can say that it works)] for a mod's folder of scripts."""
    own = tomllib.loads((folder / 'own.toml').read_text()) if (folder / 'own.toml').exists() else {}
    changed = [name for test in own.get('test', ()) for name in test.get('settings', ())]
    reasons = {row['name'] for row in own.get('setting', ()) if row.get('why', '').strip()}
    texts = '\n'.join(file.read_text() for file in sorted(folder.glob('*.toml')) if file.name not in ('own.toml', 'original.toml'))
    texts = texts.replace('\\n', '\n')  # a whole settings file on one line of a script
    out = []
    for name, first in of_source(roots).items():
        if name in reasons or any(fnmatchcase(name, wanted) for wanted in changed):
            continue
        values = re.findall(rf'(?<![\w.]){re.escape(name)}\\?"?\s*[=:]\s*(\\?"[^"\\]*|[\w.+-]+)', texts)
        if all(same(value.replace('\\', ''), first) for value in values):
            out.append((name, f'every world has it at {first}' if values else 'no test names it'))
    return out
