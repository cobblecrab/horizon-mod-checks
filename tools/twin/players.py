"""The players of a script: joins them, does what the script says they do, and reads them.

`players = ["Anna"]` in a case makes a player for it. A step that starts with `!Anna` is something
Anna does with her own mouse and keys, and `player`, `menu` and `heard` watch her.
"""
import json
import re
import time
from pathlib import Path

import compare
from bot import Bot, BotError
from servers import ENTITY

# What is kept of a player's data. The rest differs between Minecraft versions, or by the clock.
KEPT = ('Inventory', 'equipment', 'EnderItems', 'Health', 'XpLevel', 'XpTotal', 'Dimension', 'Pos', 'playerGameType')
MODES = ('survival', 'creative', 'adventure', 'spectator')
ACTIONS = {'use', 'use_on', 'hold', 'click', 'button', 'rename', 'close', 'drop', 'say', 'walk', 'respawn',
           'join', 'leave'}
REGION_ECHO = re.compile(r'\[\["chat\.type\.admin", \{[^}]*\}, \[\[\["Player", ')


def parse(step, labels):
    """`!Anna click 37 0 shift` as (Anna, click, [37, 0, shift])."""
    name, _, rest = step[1:].partition(' ')
    action, _, rest = rest.partition(' ')
    if name not in labels or action not in ACTIONS:
        raise ValueError(f'no player or no action: {step!r}')
    return name, action, [rest] if action in ('say', 'rename') else rest.split()


class Players:
    """Everybody one script has on one server."""

    def __init__(self, server, channels=()):
        self.server, self.channels, self.bots, self.reports = server, channels, {}, None

    @staticmethod
    def name(slot, label):
        return f'{label}_{slot}' if slot >= 0 else f'{label}_r{-slot}'

    def know_names(self):
        """Reads once how this Minecraft version numbers what it sends."""
        if self.reports:
            return
        folder = Path(self.server.setup['reports'])
        names = json.loads((folder / 'registries.json').read_text())
        self.packets = json.loads((folder / 'packets.json').read_text())
        self.reports = {
            kind: {v['protocol_id']: k for k, v in names[f'minecraft:{kind}']['entries'].items()}
            for kind in ('item', 'menu', 'data_component_type')}

    def join(self, slot, label, middle, mode='survival'):
        self.know_names()
        setup, name = self.server.setup, self.name(slot, label)
        brand = 'horizon' if self.server.engine == 'Horizon' else 'neoforge' if setup['mods'] else 'vanilla'
        bot = Bot(self.server.port, name, self.packets, setup['protocol'], brand,
                  self.channels if brand == 'neoforge' else (), self.reports)
        self.bots[slot, label] = bot
        bot.join()
        if middle:
            # Horizon's console sometimes doesn't reach a player who is just being given to a region.
            for _ in range(60):
                self.server.run(f'gamemode {mode} {name}')
                found = self.server.data(self.server.run(f'data get entity {name}'), ENTITY)
                if found and found[0].get('playerGameType') == MODES.index(mode):
                    break
                time.sleep(0.05)
            else:
                raise BotError(f'{name} never got to {mode} mode')
            for _ in range(60):
                if 'No entity was found' not in self.server.run(
                        f'tp {name} {middle[0]} {middle[1]} {middle[2]} 0 0'):
                    break
                time.sleep(0.05)
            bot.wait(lambda: max(abs(a - b) for a, b in zip(bot.position, middle)) < 0.1, 'way to its place')
        self.settle([bot])

    def everyone_quiet(self):
        """Forgets what was said so far, such as who joined."""
        for bot in self.bots.values():
            bot.heard.clear()

    def settle(self, bots):
        """Waits until the server did what these players sent, and told them what came of it."""
        for _ in range(2):
            for bot in bots:
                if bot.open:
                    bot.ask()
            for bot in bots:
                if bot.open:
                    try:
                        bot.wait_answered()
                    except BotError as error:
                        bot.log.append(str(error))
            time.sleep(0.06)

    def act(self, slot, step, labels, middle):
        label, action, args = parse(step, labels)
        if action == 'join':
            return self.join(slot, label, None)
        bot = self.bots[slot, label]
        if not bot.open:
            return None  # thrown out: the readings show it from then on
        try:
            if action == 'use_on':
                at = [int(m + float(a)) if m >= 0 else int(m + float(a) - 0.999) for m, a in zip(middle, args)]
                bot.use_on(*at, *map(int, args[3:]))
            elif action == 'click':
                bot.click(int(args[0]), *map(int, args[1:2]), *args[2:])
            elif action == 'drop':
                bot.drop(args == ['all'])
            elif action == 'say':
                bot.command(args[0])
            elif action == 'walk':
                bot.walk(*map(float, args))
            elif action == 'use' and args:
                bot.use(1)
            elif action == 'close':
                bot.close_menu()
            else:
                getattr(bot, action)(*(args if action == 'rename' else map(int, args)))
        except (BotError, OSError) as error:
            bot.log.append(str(error))
        if action != 'leave':
            self.settle([bot])
        return None

    def held(self, answer):
        """What a player has on them, from what the console says of them."""
        found = self.server.data(answer, ENTITY)
        return [found[0].get(key) for key in ('Inventory', 'equipment', 'EnderItems')] if found else []

    def in_menus(self, slot):
        """What lies in the menus these players have open and on their pointers. The last 36 slots are their own pockets."""
        out = []
        for (own, _), bot in self.bots.items():
            if own == slot and bot.menu:
                rest = [bot.slots.get(n) for n in range(max(0, len(bot.slots) - 36))]
                out += [{'id': one[0], 'count': one[1]} for one in [*rest, bot.carried] if isinstance(one, list)]
        return out

    def kept(self, slot, label, answer):
        """What is compared of what the console says of a player."""
        found = self.server.data(answer, ENTITY)
        if not found:
            return {'gone': self.bots[slot, label].error or 'left'}
        return {key: found[0].get(key, compare.MISSING) for key in KEPT}

    def read(self, slot, kind, label):
        """What this player sees or heard."""
        bot = self.bots[slot, label]
        if kind == 'menu':
            return bot.seen_menu()
        others = [other.name for (s, _), other in self.bots.items() if s != slot]
        own = re.compile(rf'\b({"|".join(map(re.escape, others))})\b') if others else None
        # With regions on, Horizon tells operators what the console did in a region, as if a "Player"
        # had done it, also when they shouldn't be told. That is Horizon itself: `tp` and `setblock` do it too.
        return [said for said in list(bot.heard)
                if not (own and own.search(json.dumps(said))) and not REGION_ECHO.match(json.dumps(said))]

    def leave(self, slots):
        for (slot, _), bot in self.bots.items():
            if slot in slots:
                bot.leave()


def check(case):
    """Finds a mistyped player before any server starts."""
    labels = case.get('players', [])
    for label in labels:
        if not re.fullmatch(r'[A-Za-z]{1,12}', label):
            raise ValueError(f'{label!r} cannot be a player')
    for step in [*case.get('do', []), *(s for step in case.get('step', []) for s in step['do'])]:
        if step.startswith('!') and not re.match(r'!(wait|files) ', step):
            parse(step, labels)
    for watch in case['watch']:
        kind, _, label = watch.partition(' ')
        if kind in ('player', 'menu', 'heard') and label not in labels:
            raise ValueError(f'nobody called {label!r}')
