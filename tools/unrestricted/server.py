#!/usr/bin/env python3
"""Who a server with Unrestricted lets in, its settings files and its log: the same in Java and in ours?

    server.py --setup SETUP.toml --engine HORIZON_ENGINE_WITH_THE_MOD --out FOLDER [--scene NAME ...]

In the twin run nobody has the mod in Java. Here Anna has a plain game and Ben has the mod, and says so as the real game does. Compared are the
lines in each one's chat window, the texts of those who aren't let in, the settings files and the server's log. Ends with 0 when all of it is
the same, with 1 when not, and with 2 when a scene didn't show what it's there for.
"""
import argparse
import re
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'twin'))
import servers  # noqa: E402
from bot import CONFIGURATION, TO_CLIENT, TO_SERVER, Bot, BotError, string, styled  # noqa: E402
from players import Players  # noqa: E402

SETTINGS = 'config/unrestricted-server.toml'
OWN = 'world/serverconfig/unrestricted-server.toml'
MINE = [(CONFIGURATION, 'unrestricted:server_settings', '1', TO_CLIENT),
        (CONFIGURATION, 'unrestricted:account_report', '1', TO_SERVER)]
PAUSE = 0.3
READ_AGAIN = 6  # seconds until both games have read a changed settings file


class Player(Bot):
    refused = None

    def _configuration_custom_payload(self, packet):
        at = packet.at
        if packet.string() == 'unrestricted:server_settings':
            self.send('custom_payload', string('unrestricted:account_report') + b'\0\0\0\1\1')  # no account
            return
        packet.at = at
        super()._configuration_custom_payload(packet)

    def _any_disconnect(self, packet):
        self.refused = styled(packet.nbt())
        raise BotError('thrown out')


def join(server, people, name, has_it):
    people.know_names()
    brand = 'vanilla' if not has_it else 'horizon' if server.engine == 'Horizon' else 'neoforge'
    player = Player(server.port, name, people.packets, server.setup['protocol'], brand, MINE if brand == 'neoforge' else (), people.reports)
    try:
        player.join()
    except BotError:
        pass
    time.sleep(0.5)
    return player


def talking(server, people, with_mod):
    anna, ben = join(server, people, 'Anna', False), join(server, people, 'Ben', with_mod)
    server.run('op Anna'), time.sleep(PAUSE)
    for act in (lambda: anna.talk('hello from Anna'), lambda: anna.talk('signed by Anna', True), anna.tell_key, lambda: anna.talk('signed after a key', True),
                lambda: ben.talk('hello from Ben %s é'), lambda: anna.signed_command('msg Ben psst', 'message'), lambda: anna.signed_command('me waves', 'action'),
                lambda: anna.signed_command('say all of you', 'message'), lambda: server.run('say from the console')):
        try:
            act()
        except OSError:  # Java without the mod threw this player out
            pass
        time.sleep(PAUSE)
    return {'Anna': [*anna.chat, anna.refused], 'Ben': [*ben.chat, ben.refused]}


def set_to(server, **changes):
    text = (server.folder / SETTINGS).read_text()
    for key, value in changes.items():
        text, times = re.subn(rf'(?m)^{key} = .*$', lambda _, line=f'{key} = {value}': line, text)
        if times != 1:
            raise servers.ServerError(f'{key} is {times} times in the settings file')
    server.write_files({SETTINGS: text})
    time.sleep(READ_AGAIN)


def required(server, people, _):
    """`requireUnrestrictedClient` on, off while playing, and on again with another text."""
    ben, anna = join(server, people, 'Ben', True), join(server, people, 'Anna', False)
    here = server.run('list').strip()
    set_to(server, requireUnrestrictedClient='false')
    again = join(server, people, 'Anna', False)
    set_to(server, requireUnrestrictedClient='true', requireUnrestrictedClientMessage='"Get the mod: §cnow %s é"')
    server.run('kick Anna'), time.sleep(0.5)
    last, late = join(server, people, 'Anna', False), join(server, people, 'Cleo', True)
    people_ = {'Ben': ben, 'Anna': anna, 'Anna when it is off': again, 'Anna with another text': last, 'Cleo': late}
    return {name: [one.refused, *one.chat] for name, one in people_.items()} | {'who is there': here}


def own_copy(server, people, _):
    anna = join(server, people, 'Anna', False)
    anna.talk('hello'), time.sleep(PAUSE)
    return {'Anna': [*anna.chat], 'own copy': without_left_out((server.folder / OWN).read_text())}


# What happens, the files at the start, and what has to be in what Java says, or the scene shows nothing
SCENES = {
    'chat and the log': (talking, {}, 'signed after a key'),
    'the log with chat as lines of the game': (talking, {SETTINGS: 'convertToGameMessage = true\n'}, 'chat.type.text'),
    'the mod is required': (required, {SETTINGS: 'requireUnrestrictedClient = true\n'}, 'Get the mod: '),
    'own copy': (own_copy, {SETTINGS: 'convertToGameMessage = false\n', OWN: 'convertToGameMessage = true\nextra = 5\nrequireUnrestrictedClient = 7\n'}, 'chat.type.text'),
}
TOLD = re.compile(r'Not Secure|<Anna|<Ben|\[Server|\[Rcon|\[Anna|\* Anna|lost connection|rofile|ignature')


def without_left_out(text):
    """A settings file without the three settings about Microsoft's limits (PORT.md, B17)."""
    return re.sub(r'(#.*\n)+allow.*\n', '', text)


def play(server, scene, with_mod):
    with server:
        time.sleep(1)
        got = scene(server, Players(server), with_mod)
        file = server.folder / SETTINGS
        got['settings'] = without_left_out(file.read_text()) if file.exists() else ''
        lines = [re.sub(r'^\S*\[?[^\]]*\] \[[^\]]*\](?: \[[^\]]*\])?:? ', '', line) for line in server.log_text().splitlines()]
        got['log'] = [line for line in lines if 'Environment[' not in line and TOLD.search(line)]
        return got


def differences(java, ours):
    out = []
    for part, there in java.items():
        there, here = (rows.splitlines() if isinstance(rows, str) else rows for rows in (there, ours[part]))
        for at in range(max(len(there), len(here))):
            a, b = (rows[at] if at < len(rows) else 'nothing' for rows in (there, here))
            if a != b:
                out.append(f'{part}, line {at + 1}\n    Java {str(a):.400}\n    ours {str(b):.400}')
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--setup', type=Path, required=True)
    parser.add_argument('--engine', required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--scene', action='append', default=[], choices=SCENES)
    args = parser.parse_args()
    setup, out = tomllib.loads(args.setup.read_text()), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)

    def java(name, with_mod=True):
        scene, files, _ = SCENES[name]
        more = {'files': files} if with_mod else {'mods': []}
        return play(servers.JavaServer(out / name.replace(' ', '-') / ('java' if with_mod else 'java-alone'), setup['java'] | more), scene, with_mod)

    def ours(name):
        scene, files, _ = SCENES[name]
        return play(servers.HorizonServer(out / name.replace(' ', '-') / 'ours', setup['horizon'] | {'files': files, 'engine_path': args.engine, 'threads': 'off'}), scene, True)

    names, different, silent = args.scene or list(SCENES), 0, []
    with ThreadPoolExecutor(2) as pool:
        jobs = [(name, pool.submit(java, name), pool.submit(ours, name)) for name in names]
        alone = pool.submit(java, names[0], False) if names[0] == 'chat and the log' else None
        for name, there, here in jobs:
            there, here = there.result(), here.result()
            wrong = differences(there, here)
            different += bool(wrong)
            print(f'{"DIFFERENT" if wrong else "the same "} {name}: {", ".join(f"{part} {len(rows)}" for part, rows in there.items())}')
            print(''.join(f'  {line}\n' for line in wrong), end='')
            if SCENES[name][2] not in str(there):
                silent.append(name)
        if alone and not differences(there := jobs[0][1].result(), alone.result() | {'settings': there['settings']}):
            silent.append('chat and the log: Java says the same without the mod')
    for name in silent:
        print(f'SHOWS NOTHING {name}')
    return 1 if different else 2 if silent else 0


if __name__ == '__main__':
    servers.end_together()
    try:
        sys.exit(main())
    finally:
        servers.kill_all()
