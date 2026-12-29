#!/usr/bin/env python3
"""Runs every automatic check of a mod, without Claude, and ends with a short report.

    tools/workshop/checks.py wits                 # everything
    tools/workshop/checks.py --all                # every mod in mods/, such as after a Horizon update
    tools/workshop/checks.py wits --quick         # only what needs no game, about 2 minutes
    tools/workshop/checks.py wits --only regions  # one check, and what it can't do without. --list names them
    tools/workshop/checks.py wits --after-fixes   # what failed, and all that the changes since then could touch
    tools/workshop/checks.py wits --after-fixes --list    # only say which ones those are, and why

Only a run of everything on the final version makes a mod done: --after-fixes guesses what a change can't touch.

It sets the computer up by itself the first time. One line per check, more only for what didn't pass. The full logs stay
in the folder the report names. docs/checks.md says what each check is for, and which ones only a Claude or a person does.

    PASS          it ran, and found nothing wrong
    FAIL          it ran, and found something
    NOT PROVEN    a mistake made on purpose never showed, however often it was tried. Never a pass, but it doesn't hold the mod
                  up when its `never_seen` in breaks.toml says why
    NOT TESTED    it should have run and couldn't, so nothing is known. Never a pass
    SKIPPED       it doesn't apply to this mod, which the mod's files show or say with a reason, or was left out on purpose. A check that
                  only couldn't look, such as for a version that nobody handed over, is NOT TESTED

The program ends with 0 when every check we have passed or is NOT PROVEN with a written reason, 1 when one failed, and 2 when nothing failed but something
wasn't tested or proven. It accepts Minecraft's EULA for private servers that only this computer can reach, so only run it when their owner did.
"""
import argparse
import datetime
import fcntl
import functools
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time
import tomllib
import traceback
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / 'tools/map'), str(REPO / 'tools/twin')]
import cut  # noqa: E402
import keep  # noqa: E402
import results as saved  # noqa: E402
import touches  # noqa: E402

TWIN = REPO / 'tools/twin'
BUILDS = Path(os.environ.get('BUILDS', '/mnt/project-files/builds'))
GUESSES = saved.SAVED / 'wrong-guesses'
PROOFS = Path(os.environ.get('PROOFS', saved.SAVED / 'proofs'))
PASS, FAIL, NOT_PROVEN, NOT_TESTED, SKIPPED = 'PASS', 'FAIL', 'NOT PROVEN', 'NOT TESTED', 'SKIPPED'
HOUR = 3600
# What Horizon rightly says when a world was saved with another version of a mod
NEWER = re.compile(r'changed mods may cause|when the world was saved, now|, saved with .*, now ')
# The twin run's options for each way of playing
WAYS = {'twin': (), 'parallel': ('--threads', 'parallel', '--running'), 'regions': ('--threads', 'regions'),
        'world': ('--reopen',), 'update': ('--reopen',)}
# How the clock goes in each way of playing. The original doesn't know regions, so with the same clock it plays the same
CLOCKS = {'twin': 'stopped', 'parallel': 'running', 'regions': 'running', 'world': 'reopened', 'update': 'reopened', 'old-only': 'reopened'}


class Outcome(Exception):
    """How a check ended, with what to tell about it."""

    def __init__(self, status, note='', details=()):
        super().__init__(note)
        self.status, self.note, self.details = status, note, list(details)


def workshop():
    """The variables of env.sh, which says where everything is and which Horizon build we use."""
    said = subprocess.run(['bash', '-c', 'source "$0" && env -0', str(REPO / 'tools/workshop/env.sh')],
                          capture_output=True, check=True).stdout.decode()
    return dict(pair.split('=', 1) for pair in said.split('\0') if '=' in pair)


def digest(*paths):
    """Changes with the name or contents of any of these files, and any file in these folders."""
    total = hashlib.sha256()
    for path in paths:
        for file in sorted(p for p in path.rglob('*') if p.is_file()) if path.is_dir() else [path]:
            if '__pycache__' not in file.parts:
                total.update(f'{file.relative_to(path.parent)}\0'.encode() + file.read_bytes())
    return total.hexdigest()


def tail(text, lines=25):
    kept = [line[:300] for line in text.splitlines() if line.strip() and not re.match(r' *(Compiling|Checking|Downloaded) ', line)]
    return kept[-lines:]


DROPPED = "is a source Horizon's releases list doesn't pin"  # what the launcher says of a Horizon that its site no longer offers


def handed_over(mod, version):
    """The file of a version that was handed over, whatever it is called, or None."""
    files = sorted((BUILDS / mod / version).glob('*.hmod'))
    if len(files) > 1:
        raise Outcome(FAIL, f'{BUILDS / mod / version} has {len(files)} builds, and nobody can tell which one was handed over')
    return files[0] if files else None


def order(version):
    """Sorts our versions, the oldest first. Until December 27, 2026 they had the original's number with "horizon" behind
    it, such as 1.4.3-horizon.2. Those are older than every version of our own numbering, such as 0.4."""
    numbers = [int(n) for n in re.findall(r'\d+', version)]
    while numbers and not numbers[-1]:  # Horizon reads 0.4 and 0.4.0 as the same
        numbers.pop()
    return 'horizon' not in version, numbers


def few(lines, most=3):
    """Lines of a log, but of those that only differ in a number or a file no more than `most`."""
    alike = {}
    for line in lines:
        alike.setdefault(re.sub(r'[\w.:-]*[/_][\w./:-]*|\d+', '~', line), []).append(line)
    return [said for same in alike.values() for said in [*same[:most], *([f'    and {len(same) - most} more like it'] if len(same) > most else [])]]


def seen_at_all(result, runs=3):
    """How likely the normal check notices a mistake that shows by chance: it plays its situations three times."""
    return 1 - (1 - min(1, len(result['noticed']) / result['plays'])) ** (runs * result['situations'])


class Mod:
    """One mod being checked. Each check is a method that raises an Outcome; ending normally is not a
    pass, so that a check that forgot to look can't become one."""

    def __init__(self, name, env, out):
        self.folder, self.env, self.out = REPO / 'mods' / name, env, out
        self.id = name
        self.manifest = tomllib.loads((self.folder / 'horizon-mod.toml').read_text())
        about = self.manifest.get('mod', self.manifest)
        self.title, self.version = about.get('name', name), about.get('version', '?')
        self.native = 'native' in self.manifest
        self.code = (self.folder / 'Cargo.toml').exists()
        self.package = self.folder / 'target/horizon-mod' / f'{name}.hmod'
        self.hz = Path(env['HZ'])
        self.scripts = TWIN / 'scripts' / name
        self.done = {}  # check: status
        self.log = None
        self.proved, self.relied = {}, {}  # the proofs of planted mistakes that this run made, and the old ones it counts on
        self.explained = []  # why nobody ever saw some planted mistakes, only when every one of those has a reason
        self.situations = None  # those that the check that runs now has an answer about, or None when it plays none
        self.different = None  # what the check that runs now found different from Java, or None when it didn't look
        self.fetching = None  # the program that gets the games ready meanwhile
        self.pieces = None  # what of a run this computer does, see every_piece(). None is all of it

    @functools.cached_property
    def decided(self):
        """{row of PORT.md: the decision that lets it differ from Java}. Nothing else lets a difference pass."""
        there = saved.lying(touches.DECISIONS, touches.ALLOWED)
        return touches.decided(self.id, there, lambda path: (REPO / path).read_text())

    def allowing(self):
        return [part for row, code in sorted(self.decided.items()) for part in ('--decided', f'{row}={code}')]

    def planted(self):
        """Every mistake made on purpose."""
        plan = self.scripts / 'breaks.toml'
        return tomllib.loads(plan.read_text())['break'] if plan.exists() else []

    @functools.cached_property
    def keys(self):
        """{mistake: the fingerprint of all that its proof depends on}, see touches.py."""
        writer = self.writer()
        return touches.planted(self.id, self.planted(), saved.lying(f'mods/{self.id}', 'tools'), lambda path: (REPO / path).read_text(),
                               self.env['TAG'], self.written(writer) if writer else '')

    @functools.cached_property
    def proven(self):
        """{mistake: its proof} for those that an earlier run tried while everything they depend on was as it is now. They
        test our checks and not the mod, so once is enough. In doubt there is no proof, and it is played."""
        try:
            there = json.loads((PROOFS / f'{self.id}.json').read_text())
            return {name: there[name] for name, key in self.keys.items() if there.get(name, {}).get('key') == key and there[name]['plays'] >= 0 and there[name]['run']}
        except (OSError, ValueError, KeyError, TypeError, AttributeError, Outcome):
            return {}

    def own_mistakes(self):
        """The mistakes made on purpose that this computer plays: those without a proof."""
        return [r for r in self.planted() if r['name'] not in self.proven and (self.pieces is None or f'mistakes/{r["name"]}' in self.pieces)]

    def own_worlds(self, mode, script):
        """The worlds of a script that this computer plays, or None for all. A planted mistake needs the sound play of the worlds
        where it should show, to compare with. When it doesn't say which those are, that is all of them."""
        if self.pieces is None:
            return None
        start, there = f'{mode}/{script.stem}:', worlds(script, mode)
        own = [p.removeprefix(start) for p in self.pieces if p.startswith(start) and cut.read(p.removeprefix(start))[0] in there]
        bases = [self.base_worlds(r, script) for r in self.own_mistakes() if mode == ('regions' if r.get('threads') else 'twin')] if script.stem == 'twin' else []
        if None in bases:
            return None
        needed = {world for some in bases for world in some}
        return [w for w in there if w in needed] + [w for w in own if cut.read(w)[0] not in needed]

    def base_worlds(self, mistake, script):
        """The worlds in which a planted mistake should show, or None when nobody wrote that down."""
        if 'by' in mistake:
            said = read_script(script.read_text())
            return sorted({c['world'] for c in said['case'] if c['name'] in mistake['by']} | set(mistake.get('try', ())))
        return sorted(mistake['try']) if mistake.get('try') else None

    # -- tools

    def call(self, *argv, cwd=None, timeout=4 * HOUR, **env):
        """Runs a program, keeps all it says in this check's log, and gives (exit code, text)."""
        with self.log.open('a') as log:
            log.write(f'\n+ {" ".join(map(str, argv))}\n')
        start = self.log.stat().st_size
        with self.log.open('ab') as log:
            process = subprocess.Popen([str(a) for a in argv], cwd=cwd or self.folder, stdout=log, stderr=subprocess.STDOUT,
                                       stdin=subprocess.DEVNULL, env=self.env | {k: str(v) for k, v in env.items()})
            try:
                code = process.wait(timeout)
            except subprocess.TimeoutExpired:
                process.terminate()  # the twin run then stops its servers itself
                process.wait()
                raise Outcome(NOT_TESTED, f'stopped after {timeout // 60} minutes without an answer')
            except BaseException:
                process.terminate()
                process.wait()
                raise
        with self.log.open('rb') as log:
            log.seek(start)
            return code, log.read().decode(errors='replace')

    def must(self, *argv, **how):
        """A program that only has to end well."""
        code, text = self.call(*argv, **how)
        if code:
            raise Outcome(FAIL, f'ended with {code}', tail(text))
        return text

    def needs(self, check):
        if self.done.get(check) not in (PASS, FAIL) or not self.made(check):
            raise Outcome(NOT_TESTED, f'needs "{CHECKS[check][0]}", which has no result')

    def made(self, check):
        return {'package': self.package, 'launcher': self.engine}[check].exists()

    @property
    def engine(self):
        """The game with the mod built in. Only a native mod has one."""
        return self.hz / 'launcher-work/engine/horizon-engine'

    # -- without a game

    def papers(self):
        code, text = self.call('python3', REPO / 'tools/mod-list/lists.py', '--check')
        others = tuple(f'mods/{p.parent.name}:' for p in REPO.glob('mods/*/horizon-mod.toml') if p.parent.name != self.id)
        found = [line.strip() for line in text.splitlines() if line.startswith(' ')]
        mine = [line for line in found if not line.startswith(others)]
        wrong = (mine or tail(text)) if code and (mine or not found) else []
        rows = touches.other_rows((self.folder / 'PORT.md').read_text())
        self.different = [{'where': row, 'what': what[:200], 'java': '', 'ours': '', 'decision': self.decided.get(row), 'why': f'PORT.md calls it {state}'}
                          for row, what, state in rows]
        wrong += [f'{row} is not like the original ({state}), and no decision allows it: {what[:160]}' for row, what, state in rows if row not in self.decided]
        if wrong:
            raise Outcome(FAIL, '', wrong)
        raise Outcome(PASS)

    def tests(self):
        if not self.code:
            raise Outcome(SKIPPED, 'this mod has no code')
        self.has_kit()
        text = self.must('cargo', 'test')
        ran = sum(int(n) for n in re.findall(r'^test result: ok\. (\d+) passed', text, re.M))
        ignored = sum(int(n) for n in re.findall(r'(\d+) ignored', text))
        if not ran:
            raise Outcome(NOT_TESTED, 'the mod has no tests')
        if unsaid := re.findall(r'^test (\S+) \.\.\. ignored$', text, re.M):
            raise Outcome(NOT_TESTED, f'{len(unsaid)} tests are switched off and nobody says why', [f'{name}: write #[ignore = "the reason"]' for name in unsaid])
        raise Outcome(PASS, f'{ran} tests' + (f', {ignored} switched off' if ignored else ''))

    def lint(self):
        if not self.code:
            raise Outcome(SKIPPED, 'this mod has no code')
        self.has_kit()
        self.must('cargo', 'clippy', '--all-targets', '--', '-D', 'warnings')
        raise Outcome(PASS)

    def source(self):
        """This also puts Horizon's mod kit in the mod's folder, which its tests need."""
        code, text = self.kit('check', '--uses')
        if code and 'SDK download' in text:
            raise Outcome(NOT_TESTED, "Horizon's mod kit could not be set up", tail(text))
        if code:
            raise Outcome(FAIL, f'ended with {code}', tail(text))
        raise Outcome(PASS)

    def kit(self, *words, **how):
        """Horizon's mod tool. A new computer has to fetch Horizon's list once, see docs/frozen-build.md."""
        code, text = self.call('cargo', 'horizon-mod', *words, **how)
        if "list isn't current" in text:
            whole, self.env = self.env, {k: v for k, v in self.env.items() if k != 'HORIZON_SDK_BASE'}
            try:
                self.call('cargo', 'horizon-mod', *(word for word in words if word != '--uses'), **how)
            finally:
                self.env = whole
            code, text = self.call('cargo', 'horizon-mod', *words, **how)
        return code, text

    def has_kit(self):
        if not (self.folder / '.horizon/sdk').exists():
            raise Outcome(NOT_TESTED, f'needs "{CHECKS["source"][0]}", which sets up Horizon\'s mod kit')

    def make_package(self):
        """In a run on several computers only the one with the piece `package` checks it. The others need the same file, and
        join.py refuses parts that made another one."""
        self.package.unlink(missing_ok=True)  # an old one must never pass for the new one
        if 'wasm' in self.manifest:  # without --wasm it packs whatever was built last, and doesn't say so
            paper = self.folder / 'horizon-mod.toml'
            before = paper.read_text()
            code, text = self.call('cargo', 'horizon-mod', 'build', '--wasm')
            now = tomllib.loads(paper.read_text())
            if now != self.manifest:
                paper.write_text(before)
                raise Outcome(FAIL, 'the code was changed after its last build: run `cargo horizon-mod build --wasm` and save horizon-mod.toml',
                              [f'{key}: {self.manifest["wasm"].get(key)} there, {new} now' for key, new in now['wasm'].items()
                               if self.manifest['wasm'].get(key) != new])
        else:
            code, text = self.kit('build')
        # It packs a mod that changes the game's own functions, but leaves building it to the launcher.
        if code and not ('not yet supported by direct' in text and self.package.exists()):
            raise Outcome(FAIL, f'ended with {code}', tail(text))
        if self.pieces is None or 'package' in self.pieces:
            self.check_package()
        self.packed()

    def check_package(self):
        text = self.must('cargo', 'horizon-mod', 'check', self.package)
        if warned := [line.strip() for line in text.splitlines() if line.strip().lower().startswith('warning')]:
            raise Outcome(FAIL, 'Horizon warns about the package', warned[:15])  # such as files it won't read
        if self.code:
            # Without it no launcher can tell which builds the mod fits, and `build` doesn't complain.
            with zipfile.ZipFile(self.package) as inside:
                listed = 'uses.json' in inside.namelist()
            if not listed and 'has no uses table' not in self.call('cargo', 'horizon-mod', 'check')[1]:
                raise Outcome(FAIL, 'the package has no uses.json')

    def packed(self):
        raise Outcome(PASS, f'SHA-256 {hashlib.sha256(self.package.read_bytes()).hexdigest()[:16]}...')

    def rules(self):
        self.must('python3', self.hz / 'src/.claude/skills/port-mod-to-horizon/scripts/check_port.py', '.', '--release')
        raise Outcome(PASS)

    def delivered(self):
        """The file that was handed over has to be what this source makes."""
        self.needs('package')
        sent = handed_over(self.id, self.version)
        if not sent:
            raise Outcome(NOT_TESTED, f'{self.version} has not been handed over yet, so nobody knows whether the right file will be' if BUILDS.is_dir() else f'{BUILDS} is not there')

        def contents(path):
            with zipfile.ZipFile(path) as inside:
                return {n: hashlib.sha256(inside.read(n)).hexdigest() for n in inside.namelist()}
        ours, theirs = contents(self.package), contents(sent)
        wrong = sorted(n for n in ours.keys() | theirs.keys() if ours.get(n) != theirs.get(n))
        if wrong:
            raise Outcome(FAIL, f'{sent} is not what this source makes', wrong[:15])
        raise Outcome(PASS, f'the same {len(ours)} files as in {sent.parent.relative_to(BUILDS)}')

    def launcher(self):
        if not self.native:
            raise Outcome(SKIPPED, 'not native, so a friend\'s launcher builds nothing')
        self.engine.unlink(missing_ok=True)
        self.needs('package')
        self.build_game(self.package)
        raise Outcome(PASS)

    def build_game(self, package):
        try:
            self.must(REPO / 'tools/launcher-build/build.sh', self.hz / 'launcher-work', package,
                      LAUNCHER=self.hz / 'launcher/horizon-launcher', SDK_BASE=self.env['FROZEN'], SOURCE=self.hz / 'src')
        except Outcome as end:
            self.engine.unlink(missing_ok=True)  # whatever lies there isn't this build, so nothing may play it
            if refused := [line for line in end.details if DROPPED in line]:
                raise Outcome(NOT_TESTED, "Horizon's site no longer offers the version we build for, so its launcher refused to build any mod. See docs/frozen-build.md", refused) from None
            raise
        if not self.engine.exists():
            raise Outcome(NOT_TESTED, 'the launcher said it worked, but there is no game')

    def idle_game(self):
        """The game with a native mod in it that does nothing, for `speed`. Made once."""
        source, made = REPO / 'tools/twin/idle-mod', self.engine.parent
        kept = self.hz / 'kept/idle' / f'{self.env["TAG"]}-{digest(*(p for p in source.rglob("*") if p.is_file() and p.suffix in (".rs", ".toml") and ".horizon" not in p.parts))[:12]}'
        if not kept.exists():
            package, aside = source / 'target/horizon-mod/idle.hmod', made.with_name('engine-aside')
            package.unlink(missing_ok=True)
            text = self.kit('build', cwd=source)[1]
            if not package.exists():
                raise Outcome(NOT_TESTED, 'the mod that does nothing could not be built', tail(text))
            shutil.rmtree(aside, ignore_errors=True)
            made.rename(aside)
            try:
                self.build_game(package)
                kept.parent.mkdir(parents=True, exist_ok=True)
                made.rename(kept)
            except Outcome as end:
                raise Outcome(NOT_TESTED, 'the game with the mod that does nothing could not be built', end.details)
            finally:
                shutil.rmtree(made, ignore_errors=True)
                aside.rename(made)
        return kept / self.engine.name

    # -- with the games

    def fetch_games(self, original):
        return ['python3', TWIN / 'setup.py', self.hz / 'twin', '--horizon-files', self.env['FROZEN'],
                '--horizon', self.env['TAG'], '--original', original, '--port',
                self.folder if self.native else self.package, '--accept-minecraft-eula']

    def fetch_early(self, log):
        """Gets both games ready while the mod is packed and built, which doesn't need them."""
        original = self.scripts / 'original.toml'
        if original.exists():
            self.fetching = subprocess.Popen([str(a) for a in self.fetch_games(original)], cwd=self.folder, stdout=log, stderr=subprocess.STDOUT,
                                             stdin=subprocess.DEVNULL, env=self.env, start_new_session=True)

    def stop_fetching(self):
        if self.fetching and self.fetching.poll() is None:
            os.killpg(self.fetching.pid, signal.SIGTERM)  # with what it started itself
            self.fetching.wait()

    def setup(self):
        """The setup file of the twin run, with the game that `launcher` made. Fetches what is missing."""
        if hasattr(self, 'made_setup'):
            return self.made_setup
        original = self.scripts / 'original.toml'
        if not original.exists():
            raise Outcome(NOT_TESTED, f'{original.relative_to(REPO)} is missing, so the original can\'t be fetched')
        self.needs('launcher' if self.native else 'package')
        if self.fetching:
            self.fetching.wait()  # what went wrong there is tried again here, and told here
        self.must(*self.fetch_games(original))
        text = (self.hz / 'twin' / f'{self.id}-{self.env["TAG"]}.toml').read_text()
        if self.native:
            text = text.replace('[horizon]\n', f'[horizon]\nwith_mods = {json.dumps(str(self.engine))}\n', 1)
        if (self.scripts / 'log.toml').exists():
            text = f'log = {json.dumps(str(self.scripts / "log.toml"))}\n{text}'
        made = self.out / 'setup.toml'
        made.write_text(text)
        self.made_setup = made
        return made

    def starts(self):
        """Starts a server with the mod, stops it, and starts it again in the same world."""
        code, text = self.call('python3', TWIN / 'restart.py', self.setup(), self.out / 'starts')
        if code == 2:
            raise Outcome(NOT_TESTED, 'the server without the mod didn\'t start either', tail(text))
        if code:
            raise Outcome(FAIL, 'see below', few(tail(text, 400))[-25:])
        raise Outcome(PASS, 'twice in the same world, and nothing new in the log')

    def writer(self):
        """The program that writes this mod's script, or None when a file has it."""
        original = self.scripts / 'original.toml'
        return tomllib.loads(original.read_text()).get('written_by') if original.exists() else None

    def written(self, writer):
        done = subprocess.run(['python3', str(REPO / writer)], capture_output=True, text=True, env=self.env)
        if done.returncode:
            raise Outcome(NOT_TESTED, f'{writer} failed', tail(done.stderr))
        return done.stdout

    def play_scripts(self):
        """The mod's scripts, some written by a program. There can be several, such as one with players."""
        if writer := self.writer():
            made = self.out / 'twin.toml'
            made.write_text(self.written(writer))
            found = [made]
        else:
            found = self.scripts_there()
        if not found:
            raise Outcome(NOT_TESTED, f'nobody wrote a script in {self.scripts.relative_to(REPO)}')
        return found

    def scripts_there(self):
        """The same scripts as they are saved, without playing anything."""
        return [p for p in sorted(self.scripts.glob('*.toml')) if 'case' in read_script(p.read_text())]

    def played(self, script, mode):
        return self.out / f'{script.stem}-{mode}'

    def twin(self, mode, *options, only=None, setup=None):
        """Every script in one way of playing. Java's side is kept, and only played again when the script,
        the original, the Horizon build or the twin run itself has changed. `only` maps the names of
        scripts to the situations to play, and `setup` is for playing with another game than the usual."""
        setup, notes, details, worst = setup or self.setup(), [], [], PASS
        for script in self.play_scripts():
            if only is not None and script.stem not in only:
                continue
            # Situations that were named come from what this computer played, so it plays all of them
            own = self.own_worlds(mode, script) if only is None else None
            if own == []:
                continue
            out = self.played(script, mode)
            command = ['python3', TWIN / 'twin.py', 'run', script, '--setup', setup, '--out', out, *options, *self.allowing(),
                       *(part for name in (only or {}).get(script.stem, ()) for part in ('--only', name)),
                       *(part for world in own or () for part in ('--world', world))]
            name = f'{script.stem}-{CLOCKS[mode]}'
            # What only holds some worlds is for the other checks of this run, never for later ones
            kept = self.hz / 'kept' / self.id / name if own is None else self.out / 'kept' / f'{name}-{hashlib.sha256(json.dumps(own).encode()).hexdigest()[:12]}'
            code, text = self.call(*command, '--reuse', kept) if (kept / 'runs.json').exists() else (None, 'run without --reuse')
            if 'run without --reuse' in text:
                shutil.rmtree(out, ignore_errors=True)
                code, text = self.call(*command)
                if (out / 'runs.json').exists() and only is None:
                    self.keep(out, kept)
            if not (out / 'summary.json').exists():
                raise Outcome(NOT_TESTED, f'{script.stem}: the twin run stopped with an error', tail(text, 12))
            said = json.loads((out / 'summary.json').read_text())
            if mode != 'old-only':  # what the version before did is not about this one
                self.situations = (self.situations or []) + [f'{script.stem}: {one}' for one in said['names']]
                self.different = (self.different or []) + said['listed']
            status = {('pass', 0): PASS, ('fail', 1): FAIL, ('unsure', 2): NOT_TESTED}.get((said['conclusion'], code), NOT_TESTED)
            worst = max(worst, status, key=(PASS, NOT_TESTED, FAIL).index)
            left = len(said['known']) + len(said['left_out'])
            notes.append(f'{script.stem}: {said["same"]} of {said["cases"]} the same as Java'
                         + (f', {left} can\'t be compared (known why)' if left else ''))
            whys = {one['where']: one['why'] for one in said['listed'] if one['decision'] is None and 'compared' not in one}
            details += [f'{script.stem}: different: {name}' + (f'. {whys[name]}' if 'no decision' in whys.get(name, '') else '') for name in said['different']]
            details += [f'{script.stem}: not tested: {line}' for line in said['unsure']]
            details += few([f'{script.stem}: new in the log: {line[:250]}' for line in said['log']])
            details += [f'{script.stem}: no regions split and joined in {place}, so it proves nothing' for place in said['proves_nothing']]
        if not notes:
            raise Outcome(NOT_TESTED, 'nothing was played')
        raise Outcome(worst, '; '.join(notes), details[:60])

    def keep(self, out, kept):
        """Saves the original's side for next time, without the worlds."""
        shutil.rmtree(kept, ignore_errors=True)
        kept.mkdir(parents=True)
        shutil.copy2(out / 'runs.json', kept)
        for log in (log for side in ('port-plain', 'java-1') for what in ('twin-server.log', 'ended.txt', 'logs/*') for log in out.glob(f'{side}/*/{what}') if log.is_file()):
            place = kept / log.relative_to(out)
            place.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(log, place)

    def same_as_java(self):
        self.twin('twin', *WAYS['twin'])

    def parallel(self):
        self.twin('parallel', *WAYS['parallel'])

    def regions(self):
        """Many regions, once with the mod as it is and three times with a pause at each spot that regions share, so that two of
        them really meet there. Everything they share has its reason written down. The build with the pauses is thrown away after it."""
        made = self.out / 'pausing'
        code, text = self.call('python3', TWIN / 'shared.py', self.folder, self.scripts / 'shared.toml', '--setup', self.setup(), '--out', made)
        try:
            engine, wrong = made / 'server/horizon-engine', None
            if code == 1:
                wrong = Outcome(FAIL, 'a shared spot has no good reason', few(tail(text, 40)))
            elif code:
                wrong = Outcome(NOT_TESTED, 'the test build with the pauses couldn\'t be made', tail(text, 12))
            note = wrong.note if wrong else tail(text, 1)[-1]
            try:
                self.twin('regions', *WAYS['regions'], *(('--paused', engine) if engine.exists() else ()))
            except Outcome as end:
                raise Outcome(max(end.status, wrong.status if wrong else PASS, key=(PASS, NOT_TESTED, FAIL).index), f'{note}. {end.note}',
                              [*(wrong.details if wrong else []), *end.details][:60]) from None
        finally:
            shutil.rmtree(made, ignore_errors=True)

    def reopened(self):
        self.twin('world', *WAYS['world'])

    def mistakes(self):
        """Mistakes put in on purpose have to be noticed. Each is played once, and again only when something its proof
        depends on changed. The report says which run an old proof is from."""
        plan, every = self.scripts / 'breaks.toml', self.planted()
        if not every:
            raise Outcome(NOT_TESTED, f'no {plan.relative_to(REPO)}: nobody has shown that the script notices mistakes')
        rows = self.own_mistakes()
        # On several computers one of them answers for all old proofs, see every_piece()
        self.relied = self.proven if self.pieces is None or 'mistakes' in self.pieces else {}
        results = self.play_mistakes(plan, rows) if rows else []
        when = f'{datetime.datetime.now(datetime.timezone.utc):%Y-%m-%d %H:%M} UTC'
        self.proved = {r['name']: {'key': self.keys[r['name']], 'noticed': len(r['noticed']), 'plays': r['plays'],
                                   'situations': r.get('situations', 0), 'run': f'{when}, version {self.version}'}
                       for r in results if not r['error'] and (r['noticed'] or r['plays'])}
        results += [{'name': name, 'error': None, **proof, 'noticed': [''] * proof['noticed']} for name, proof in self.relied.items()]
        silent = [r for r in results if not r['noticed'] and not r['error']]
        missed = [r['name'] for r in silent if not r['plays']]
        reasons = {r['name']: r['never_seen'] for r in every if str(r.get('never_seen', '')).strip()}
        unproven = [f'NOT PROVEN: {r["name"]}, never seen in {r["plays"]} plays with pauses at what regions share. Put a pause where it happens, in the mistake itself. '
                    f'{reasons.get(r["name"], "Nobody wrote down why")}' for r in silent if r['plays']]
        broken = [f'{r["name"]}: {r["error"].splitlines()[0][:200]}' for r in results if r['error']]
        if len(results) != len(rows) + len(self.relied):
            broken.append(f'{len(rows) + len(self.relied)} mistakes were asked for and {len(results)} answered')
        note = f'{len(results) - len(silent) - len(broken)} of {len(results)} noticed'
        if self.relied:
            runs = sorted({proof['run'] for proof in self.relied.values()})
            note += f'. {len(self.relied)} of them not played again, nothing they depend on changed since the run of {" and ".join(runs)}'
        by_chance = [f'{r["name"]}: showed in {len(r["noticed"])} of {r["plays"]} plays, so "{CHECKS["regions"][0]}" would notice it '
                     f'{seen_at_all(r):.0%} of the time' for r in results if r['noticed'] and r['plays']]
        details = [f'nothing noticed: {n}' for n in missed] + [f'could not be tried: {n}' for n in broken] + unproven + by_chance
        self.explained = [f'{r["name"]}: {reasons[r["name"]]}' for r in silent if r['plays'] and r['name'] in reasons]
        if len(self.explained) != len(unproven):
            self.explained = []
        raise Outcome(FAIL if missed else NOT_TESTED if broken or not results else NOT_PROVEN if unproven else PASS, note, details)

    def play_mistakes(self, plan, rows):
        script, setup = next(s for s in self.play_scripts() if s.stem == 'twin'), self.setup()
        results = []
        for on in sorted({b.get('threads', False) for b in rows}):
            mode = 'regions' if on else 'twin'
            reference = self.played(script, mode)
            if not (reference / 'runs.json').exists():
                raise Outcome(NOT_TESTED, f'needs "{CHECKS[mode][0]}", which has no result')
            out = self.out / f'mistakes-{mode}'
            code, text = self.call('python3', TWIN / 'twin.py', 'breaks', script, plan, '--setup', setup,
                                   '--reference', reference, '--out', out, *(['--threads', 'regions'] if on else []),
                                   *(part for b in rows for part in ('--only', b['name']) if b.get('threads', False) == on),
                                   *(part for world in self.own_worlds(mode, script) or () for part in ('--world', world) if cut.read(world)[0] == world),
                                   timeout=8 * HOUR)
            if not (out / 'breaks.json').exists():
                raise Outcome(NOT_TESTED, 'the mistakes stopped with an error', tail(text, 12))
            results += json.loads((out / 'breaks.json').read_text())
        return results

    def facts(self):
        """Every number of every block, item and recipe in both games, and every text."""
        out = self.out / 'facts'
        code, text = self.call('python3', TWIN / 'facts.py', self.id, '--setup', self.setup(), '--package', self.package,
                               '--out', out, '--known', self.scripts / 'facts.toml', *self.allowing())
        if code == 3:
            known = self.scripts / 'facts.toml'
            why = tomllib.loads(known.read_text()).get('nothing') if known.exists() else None
            raise Outcome(SKIPPED if why else NOT_TESTED, f'the original has no blocks, items, recipes or texts. {why or "If that is right, say why in facts.toml: nothing = ..."}')
        if not (out / 'facts.json').exists():
            raise Outcome(NOT_TESTED, 'nothing to compare', tail(text, 6))
        said = json.loads((out / 'facts.json').read_text())
        self.different = said['listed']
        note = ', '.join(f'{n} {kind}s' for kind, n in said['compared'].items() if n) + ' compared'
        if said['known']:
            note += f', {sum(said["known"].values())} differ as decided'
        if said['texts_of_other_mods']:
            note += f'. {said["texts_of_other_mods"]} names of things that only exist with other mods are not compared'
        if code == 0 and said['only_there']:
            note += f'. {len(said["only_there"])} recipes are only seen to be there, not what is in them'
        gone = [f'written down as different, but it is the same now: {k["fact"]} of {k["ids"]}' for k in said['known_but_gone']]
        undecided = [f'{one["what"]} of {one["where"]}: {one["why"]}' for one in said['listed'] if not one['decision'] and 'No decision' in one['why']]
        raise Outcome({0: PASS, 1: FAIL}.get(code, NOT_TESTED), note, [*undecided, *said['different'][:20], *gone])

    def works_every_tick(self):
        """The hooks in the mod's code that a server calls every tick."""
        code = '\n'.join(p.read_text() for p in sorted((self.folder / 'src').rglob('*.rs')))
        return sorted(set(re.findall(r'\bfn ((?:server|level|entity|player|world)_tick\w*)\(&self', code)))

    def speed(self, only=()):
        """The same scenes in both games, without the mod and with it. The table belongs in the mod's papers."""
        script = self.scripts / 'speed.toml'
        if not script.exists():
            raise Outcome(NOT_TESTED, f'nobody wrote {script.relative_to(REPO)}')
        if nothing := tomllib.loads(script.read_text()).get('nothing'):
            if works := self.works_every_tick():
                raise Outcome(NOT_TESTED, f'speed.toml says "{nothing}", but the code does something every tick ({", ".join(works)}), and nobody measured what that costs')
            raise Outcome(SKIPPED, nothing)
        own = only or [scene for scene in scenes(script) if self.pieces is None or f'speed/{scene}' in self.pieces]
        out, setup = self.out / ('speed' if not only else f'speed-{len(list(self.out.glob("speed*")))}'), self.setup()
        code, text = self.call('python3', TWIN / 'speed.py', script, '--setup', setup, '--out', out, '--mod', self.id,
                               '--reader', self.hz / 'perf/horizon-perf', *(['--idle', self.idle_game()] if self.native else []),
                               *(part for scene in own for part in ('--only', scene)))
        if not (out / 'speed.json').exists():
            raise Outcome(NOT_TESTED, 'nothing could be measured', tail(text, 6))
        rows = json.loads((out / 'speed.json').read_text())
        said = [f'{r["scene"]}, {r["copies"]} copies: the mod costs {r["cost"]["java"]:.1f} ms a tick in Java, '
                f'{r["cost"]["port"]:.1f} ms in ours, and it adds {r["cost"]["java_first"]:.0f} and {r["cost"]["port_first"]:.0f} ms to the slowest tick at the start' for r in rows]
        slow = [line for line, r in zip(said, rows) if r['verdict'] == 'slower']
        silent = json.loads((out / 'not-measured.json').read_text())
        raise Outcome(FAIL if slow else NOT_TESTED if silent or code else PASS, f'{said[-1] if said else "nothing could be measured"}. All numbers: {out / "speed.md"}',
                      slow + [f'not measured: {line}' for line in silent])

    def older(self):
        """The newest version handed over before this one."""
        there = [p.name for p in (BUILDS / self.id).glob('*') if handed_over(self.id, p.name) and p.name != self.version]
        if not there and order(self.version) == order('0.1'):
            raise Outcome(SKIPPED, 'this is the first version')
        if not there:
            raise Outcome(NOT_TESTED, f'this is not the first version, but no older one is in {BUILDS / self.id}')
        older = [version for version in there if order(version) < order(self.version)]
        if not older:
            raise Outcome(NOT_TESTED, f'{", ".join(there)} was handed over, but none of it counts as older than {self.version}')
        return handed_over(self.id, max(older, key=order))

    def updated(self):
        """The previous version plays every situation halfway in a world, and this one opens it and plays on. What
        differs from Java then is played again by the old version alone, because it can be a mistake that it had."""
        sent = self.older()
        old = sent.parent
        if not self.native:
            raise Outcome(NOT_TESTED, 'only built for native mods so far')
        setup, engines, new = self.setup(), self.out / 'engines', self.engine.parent
        engines.mkdir()
        # The launcher makes the old game in the same place, so this one steps aside
        aside, before = engines / 'new', engines / 'old'
        shutil.copytree(new, aside)
        try:
            code, text = self.call(REPO / 'tools/launcher-build/build.sh', self.hz / 'launcher-work', sent,
                                   LAUNCHER=self.hz / 'launcher/horizon-launcher', SDK_BASE=self.env['FROZEN'], SOURCE=self.hz / 'src')
            if code or not self.engine.exists():
                raise Outcome(NOT_TESTED, f'{old.name} can\'t be built any more', tail(text, 6))
            shutil.move(new, before)
        finally:
            shutil.rmtree(new, ignore_errors=True)
            shutil.copytree(aside, new)
        both, name = engines / 'old-then-new', self.engine.name
        both.write_text(f'#!/bin/sh\n# The first start in a server\'s folder gets the old version, every later one the new\n'
                        f'case " $* " in *" --dedicated "*)\n    if [ ! -e twin-versions ]; then\n        echo old > twin-versions\n'
                        f'        exec "{before / name}" "$@"\n    fi\n    echo new >> twin-versions ;;\nesac\nexec "{aside / name}" "$@"\n')
        both.chmod(0o755)

        def played(mode, engine, only=None):
            made = self.out / f'setup-{mode}.toml'
            made.write_text(re.sub(r'(?m)^with_mods = .*$', lambda _: f'with_mods = {json.dumps(str(engine))}', setup.read_text()))
            try:
                self.twin(mode, *WAYS['update'], only=only, setup=made)
            except Outcome as end:
                said = {s.stem: self.played(s, mode) / 'summary.json' for s in self.play_scripts()}
                return end, {name: json.loads(file.read_text()) for name, file in said.items() if file.exists()}
        try:
            end, said = played('update', both)
            starts = [p.read_text().split() for p in self.out.glob('*-update/port*/*/twin-versions')]
            if end.status != NOT_TESTED and not (starts and all(s[0] == 'old' and 'new' in s for s in starts)):
                raise Outcome(NOT_TESTED, f'not every world was opened by {old.name} and then by this one')
            note = f'from {old.name}. {end.note}'
            if end.status == NOT_TESTED:
                raise Outcome(NOT_TESTED, note, end.details)
            wrong = {name: s['different'] for name, s in said.items() if s['different']}
            alone = played('old-only', before / name, wrong)[1] if wrong else {}
            before_too = {case for s in alone.values() for case in s['different']}
            self.different = [one for one in self.different or [] if one['decision'] or 'compared' in one or one['where'] not in before_too]
            left = [f'{script}: different: {case}' for script, cases in wrong.items() for case in cases
                    if case not in alone.get(script, {'different': ()})['different']]
            theirs = sum(map(len, wrong.values())) - len(left)
            note += f'. {theirs} of the different ones are mistakes {old.name} had by itself' if theirs else ''
            left += few([f'{script}: new in the log: {line[:250]}' for script, s in said.items() for line in s['log'] if not NEWER.search(line)])
            unsure = [f'{script}: not tested: {line}' for script, s in said.items() for line in s['unsure']]
            raise Outcome(FAIL if left else NOT_TESTED if unsure else PASS, note, left + unsure)
        finally:
            shutil.rmtree(engines, ignore_errors=True)


# check: (its name in the report, the method, whether it needs no game). In the order they run.
CHECKS = {
    'papers': ('origin and documents', Mod.papers, True),
    'source': ("Horizon's check of the source", Mod.source, True),
    'tests': ('its own tests', Mod.tests, True),
    'lint': ('lint', Mod.lint, True),
    'package': ("Horizon's check of the package", Mod.make_package, True),
    'rules': ("Horizon's porting rules", Mod.rules, True),
    'delivered': ('the file handed over', Mod.delivered, True),
    'launcher': ("the launcher's build", Mod.launcher, True),
    'starts': ('starts, stops, starts again', Mod.starts, False),
    'facts': ('facts of blocks, items, recipes, texts', Mod.facts, False),
    'twin': ('same as Java, tick by tick', Mod.same_as_java, False),
    'parallel': ('same as Java, parallel_tick', Mod.parallel, False),
    'regions': ('same as Java, many regions', Mod.regions, False),
    'world': ('save and reopen halfway', Mod.reopened, False),
    'mistakes': ('mistakes made on purpose', Mod.mistakes, False),
    'speed': ('speed and memory', Mod.speed, False),
    'update': ('an older world, updated', Mod.updated, False),
}
NEEDED = {'tests': ('source',), 'lint': ('source',), 'package': ('source',),
          'delivered': ('package',), 'launcher': ('package',), 'starts': ('package', 'launcher'), 'twin': ('package', 'launcher'),
          'parallel': ('package', 'launcher'), 'regions': ('package', 'launcher'), 'world': ('package', 'launcher'),
          'speed': ('package', 'launcher'), 'facts': ('package', 'launcher'), 'update': ('package', 'launcher'), 'mistakes': ('package', 'launcher', 'twin', 'regions')}


def unfit(mod):
    """The mistakes made on purpose in our own code that can't be put in any more, because that code changed."""
    plan = TWIN / 'scripts' / mod / 'breaks.toml'
    rows = tomllib.loads(plan.read_text())['break'] if plan.exists() else []

    def fits(row):
        file = REPO / 'mods' / mod / row['file']
        return row['side'] == 'java' or file.exists() and file.read_text().count(row['find']) == 1
    return [row['name'] for row in rows if not fits(row)]


def after_fixes(mod, build):
    """What to run after fixes: ({check: why}, {check: the kinds of changes that can't touch it})."""
    lib, broken = REPO / 'mods' / mod / 'src/lib.rs', []
    runs = saved.read(mod, broken)
    if broken:  # one that can't be read could be the one that failed
        return {key: broken[0] for key in CHECKS}, {}
    learned = {tuple(json.loads(p.read_text())[k] for k in ('kind', 'check')) for p in GUESSES.glob('*.json')}
    return touches.pick(CHECKS, runs, build, saved.here(mod), lambda run: saved.changed(mod, run),
                        lib.read_text() if lib.exists() else '', learned, unfit(mod))


def remember(run, runs):
    """Writes down what a full run found and the quick runs before it had left out, so that no later one leaves it out."""
    said = []
    for kind, key in touches.wrong_guesses(run, runs):
        file = GUESSES / f'{kind.replace(" ", "-")}--{key}.json'
        if not file.exists():
            GUESSES.mkdir(parents=True, exist_ok=True)
            file.write_text(json.dumps({'kind': kind, 'check': key, 'mod': run['mod'], 'found': run['finished']}, indent=1))
            said.append(f'A quick run had left out "{CHECKS[key][0]}" by mistake. From now on it runs after every change of the kind "{kind}".')
    return said


def keep_proofs(name, env, results):
    """Saves which planted mistakes were shown, for the next runs. A file that changed meanwhile makes the proof worthless."""
    proved = {n: proof for r in results for n, proof in r.get('proved', {}).items()}
    keys = Mod(name, env, Path()).keys if proved else {}
    fresh = {n: proof for n, proof in proved.items() if keys.get(n) == proof['key']}
    if fresh:
        PROOFS.mkdir(parents=True, exist_ok=True)
        file = PROOFS / f'{name}.json'
        try:
            there = json.loads(file.read_text())
        except (OSError, ValueError):
            there = {}
        part = file.with_suffix('.part')
        part.write_text(json.dumps({n: proof for n, proof in sorted({**there, **fresh}.items()) if n in keys}, indent=1))
        part.replace(file)
    return len(fresh)


def alone(env):
    """Waits until no other run is busy, because two at once would build in the same folder."""
    Path(env['HZ']).mkdir(parents=True, exist_ok=True)
    lock = (Path(env['HZ']) / 'checks.lock').open('w')
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print('Another run of the checks is busy, so this one waits for it.', file=sys.stderr, flush=True)
        fcntl.flock(lock, fcntl.LOCK_EX)
    return lock


def tidy(folder):
    """Throws the worlds that were played in away, and keeps what was said and read."""
    for made in [p for p in folder.rglob('*') if p.name in ('world', '.horizon-cache') and p.is_dir() and not p.is_symlink()]:
        shutil.rmtree(made, ignore_errors=True)


def length(seconds):
    return f'{seconds:.0f} s' if seconds < 90 else f'{seconds / 60:.0f} min'


def check(mod, chosen):
    """Runs the chosen checks on one mod and gives (title, version, [result])."""
    out, pieces, results = mod.out, mod.pieces, []
    if 'mistakes' in chosen:
        mod.proven  # now, so that a file that changes meanwhile fits no proof
    for key, (title, method, _) in CHECKS.items():
        if key not in chosen:
            results.append({'check': key, 'name': title, 'status': SKIPPED, 'note': 'not asked for', 'details': [], 'took': 0})
            continue
        mod.log, begin, mod.different = out / f'{key}.log', time.time(), None
        mod.situations = None
        mod.log.touch()
        print(f'{datetime.datetime.now():%H:%M:%S} {mod.id}: {title}', file=sys.stderr, flush=True)
        try:
            method(mod)
            end = Outcome(NOT_TESTED, 'the check ended without an answer')
        except Outcome as outcome:
            end = outcome
        except Exception as error:  # a mistake in a check is no pass, and no reason to leave out the others
            with mod.log.open('a') as log:
                log.write(traceback.format_exc())
            end = Outcome(NOT_TESTED, f'the check itself broke: {error!r}'[:300])
        except BaseException:  # stopped by hand
            tidy(out)
            raise
        tidy(out)  # now, because the worlds of one mod's checks together fill a small disk
        mod.done[key] = end.status
        results.append({'check': key, 'name': title, 'status': end.status, 'note': end.note, 'details': end.details,
                        **({} if mod.different is None else {'different': mod.different}),
                        **({} if mod.situations is None or pieces is None else {'situations': mod.situations}),
                        **({'proved': mod.proved, 'relied': {name: proof['key'] for name, proof in mod.relied.items()},
                            **({'explained': mod.explained} if end.status == NOT_PROVEN and mod.explained else {})} if key == 'mistakes' else {}),
                        'took': round(time.time() - begin, 1), **({} if pieces is None else {'pieces': [p for p in pieces if p.partition('/')[0] == key]})})
    return f'{mod.title} {mod.version}', mod.version, results


def report(title, results, tag, out):
    lines = [f'{title}, on {tag}', '']
    for r in results:
        if r['note'] != 'not asked for':
            took = f' ({length(r["took"])})' if r['took'] >= 1 else ''
            lines.append(f'{r["status"]:13} {r["name"]:32} {r["note"]}{took}'.rstrip())
    for r in results:
        if r['details']:
            lines += ['', f'{r["status"]}: {r["name"]}. All of it: {out / (r["check"] + ".log")}', *(f'    {d}' for d in r['details'])]
    return '\n'.join([*lines, '', conclusion(results), f'Logs: {out}'])


def conclusion(results):
    names = {s: [r['name'] for r in results if r['status'] == s and r['note'] != 'not asked for'] for s in (PASS, FAIL, NOT_PROVEN, NOT_TESTED)}
    left = sum(r['note'] == 'not asked for' for r in results)
    parts = [f'{len(names[PASS])} passed']
    reason = ' (the reason is written down)' if all(map(explained, (r for r in results if r['status'] == NOT_PROVEN))) else ''
    for status, words in ((FAIL, 'FAILED'), (NOT_PROVEN, f'NOT PROVEN{reason}'), (NOT_TESTED, 'NOT TESTED')):
        if names[status]:
            parts.append(f'{len(names[status])} {words}: {", ".join(names[status])}')
    return '. '.join([*parts, *([f'{left} left out on purpose'] if left else [])]) + '.'


def explained(result):
    """Whether everything that isn't proven has a written reason. Then it doesn't hold the mod up."""
    return bool(result.get('explained'))


def code(results):
    found = {r['status'] for r in results if not (r['status'] == NOT_PROVEN and explained(r))}
    return 1 if FAIL in found else 2 if {NOT_TESTED, NOT_PROVEN} & found or PASS not in found else 0


def with_needed(chosen, needed=NEEDED):
    """These checks, and the ones they can't do without."""
    chosen = set(chosen)
    for _ in range(3):  # what they need can need something too
        chosen |= {other for key in chosen for other in needed.get(key, ())}
    return chosen


def for_pieces(pieces, rows, wasm=False):
    """The checks for these pieces, with what they need. `rows` are the mistakes among them. Packing alone doesn't need Horizon's
    check of the source: the package comes out the same without it (tried on five mods). Only a mod in WebAssembly is compiled then."""
    played = {'regions' if row.get('threads') else 'twin' for row in rows}
    needed = {**NEEDED, 'mistakes': tuple(n for n in NEEDED['mistakes'] if n not in ('twin', 'regions') or n in played)}
    if 'package' not in pieces and not wasm:
        needed['package'] = ()
    return with_needed({p.partition('/')[0] for p in pieces}, needed)


@functools.lru_cache(64)
def read_script(text):
    return tomllib.loads(text)


def worlds(script, mode):
    """The worlds a script plays in. Each has a server of its own, so what happens in one can't matter to another."""
    said, how = read_script(script.read_text()), {'world': 'reopen', 'update': 'reopen'}.get(mode, mode)
    return [w['name'] for w in said['world'] if any(c['world'] == w['name'] and how not in c.get('not_with', {}) for c in said['case'])]


def situations(script, mode):
    """{world: its situations in the order they are played}, each with whether this way of playing leaves it out."""
    said, how = read_script(script.read_text()), {'world': 'reopen', 'update': 'reopen'}.get(mode, mode)
    found = {w['name']: [] for w in said['world']}
    for case in said['case']:
        found[case['world']].append(case | {'left out': how in case.get('not_with', {})})
    return found


def most_parts(mod, piece):
    """In how many parts a world can be cut at most, so that each part has something to play in every way that shares what the
    original did there, see cut.py. 1 for what can't be cut."""
    key, _, place = piece.partition('/')
    stem, _, world = place.partition(':')
    script = next((s for s in mod.scripts_there() if s.stem == stem), None) if key in CLOCKS else None
    if not script:
        return 1
    ways = [cases for way in WAYS if CLOCKS[way] == CLOCKS[key] and (cases := situations(script, way)[world]) and not all(c['left out'] for c in cases)]
    running, parts = CLOCKS[key] == 'running', 1
    while all(len(cut.batches(cases) if running else cases) > parts and
              all(any(not c['left out'] for c in cut.cut(cases, n, parts + 1, running)) for n in range(1, parts + 2)) for cases in ways):
        parts += 1
    return parts


def every_situation(mod):
    """{check: every situation that a full run has an answer about, or a reason for leaving it out}."""
    return {key: {f'{script.stem}: {case["name"]}' for script in mod.scripts_there() for world, cases in situations(script, key).items()
                  if world in worlds(script, key) for case in cases} for key in WAYS}


def scenes(script):
    """Every size of every scene in a mod's speed.toml. Each has servers of its own."""
    return [f'{scene["name"]} x{copies}' for scene in tomllib.loads(script.read_text()).get('scene', ()) for copies in scene['copies']] if script.exists() else []


def every_piece(mod, relied=None):
    """Everything a full run of this mod does, in the smallest pieces that several computers can divide. The piece
    `mistakes` is all planted mistakes with an old proof together: `relied`, or those that have one now."""
    found, relied = [], mod.proven if relied is None else relied
    for key in CHECKS:
        if key == 'mistakes' and (rows := mod.planted()):
            found += [key] if relied else []
            found += [f'mistakes/{row["name"]}' for row in rows if row['name'] not in relied]
        elif key == 'speed' and (sizes := scenes(mod.scripts / 'speed.toml')):
            found += [f'speed/{size}' for size in sizes]
        elif key in WAYS and (scripts := mod.scripts_there()):
            found += [f'{key}/{script.stem}:{world}' for script in scripts for world in worlds(script, key)]
        else:
            found.append(key)
    return found


def picked(name, why, left):
    lines = [f'{name}: {len(why)} of {len(CHECKS)} checks run']
    lines += [f'    runs      {CHECKS[key][0]:32} {why[key]}' for key in CHECKS if key in why]
    lines += [f'    left out  {CHECKS[key][0]:32} {"nothing changed since it passed" if not left[key] else "can not be touched by: " + ", ".join(left[key])}'
              for key in CHECKS if key in left]
    return '\n'.join([*lines, ''])


def stop(*_):
    raise KeyboardInterrupt  # so that a check that is stopped stops its servers too


def main():
    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)  # also when started in the background, where it would be ignored
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('mod', nargs='*')
    parser.add_argument('--all', action='store_true', help='every mod in mods/')
    parser.add_argument('--quick', action='store_true', help='only the checks that need no game')
    parser.add_argument('--only', action='append', default=[], choices=CHECKS, help='can be repeated')
    parser.add_argument('--after-fixes', action='store_true', help='the checks that failed, and those that the changes since could touch')
    parser.add_argument('--trial', action='store_true', help="don't save the result for the map, such as for a mod broken on purpose")
    parser.add_argument('--pieces', type=Path, metavar='FILE', help='only these pieces of a full run, for a run on several computers, see split.py')
    parser.add_argument('--list', action='store_true', help='the names of the checks')
    args = parser.parse_args()
    if args.list and not args.after_fixes:
        print('\n'.join(f'{key:10} {title}' for key, (title, _, _) in CHECKS.items()))
        return 0
    there = sorted(p.parent.name for p in REPO.glob('mods/*/horizon-mod.toml'))
    mods = there if args.all else args.mod
    if not mods or set(mods) - set(there):
        parser.error(f'which mod? There are: {", ".join(there)}')
    chosen = set(args.only) or {key for key, (_, _, quick) in CHECKS.items() if quick or not args.quick}
    chosen, pieces = with_needed(chosen), None
    if args.pieces:
        if args.only or args.quick or args.after_fixes or len(mods) != 1:
            parser.error('--pieces is for one mod, and says itself what to run')
        one, pieces = Mod(mods[0], os.environ | workshop(), Path()), json.loads(args.pieces.read_text())
        if unknown := {p for p in pieces if cut.read(p)[0] not in every_piece(one) or cut.read(p)[2] > most_parts(one, cut.read(p)[0])}:
            parser.error(f'{mods[0]} has no such pieces: {", ".join(sorted(unknown))}')
        one.pieces = pieces
        chosen = for_pieces(pieces, one.own_mistakes(), 'wasm' in one.manifest)
        args.trial = True  # a part is no run for the map: join.py saves the whole

    if args.after_fixes and (args.only or args.quick):
        parser.error('--after-fixes picks the checks itself')

    env = os.environ | workshop()
    hz = Path(env['HZ'])
    if args.after_fixes:
        for name in mods:
            print(picked(name, *after_fixes(name, env['TAG'])), flush=True)
        if args.list:
            return 0
    held = alone(env)
    stamp = datetime.datetime.now().strftime('%Y%m%d-%H%M%S')
    runs = hz / 'checks' / stamp
    runs.mkdir(parents=True)
    found = [Mod(name, env, runs / name) for name in mods]
    with (runs / 'setup.log').open('w') as log, (runs / 'games.log').open('w') as games:
        if any(key in chosen for key, (_, _, quick) in CHECKS.items() if not quick):
            found[0].fetch_early(games)
        try:
            return run(found, args, chosen, pieces, runs, log)
        finally:
            found[0].stop_fetching()
            held.close()


def run(found, args, chosen, pieces, runs, log):
    env = found[0].env
    if subprocess.run([str(REPO / 'tools/workshop/setup.sh')], stdout=log, stderr=subprocess.STDOUT,
                      env=env | ({'CHOSEN': ' '.join(chosen)} if args.pieces else {})).returncode:
        print(f'NOT TESTED: this computer could not be set up, see {log.name}')
        return 2
    codes, short = [], []
    for mod in found:
        name, out, mod.pieces = mod.id, mod.out, pieces
        out.mkdir()
        before = saved.here(name)
        wanted, left = chosen, {}
        if args.after_fixes:
            why, left = after_fixes(name, env['TAG'])
            wanted = with_needed(why)
            left = {key: kinds for key, kinds in left.items() if key not in wanted}
        title, version, results = check(mod, wanted)
        text = report(title, results, env['TAG'], out)
        (out / 'report.txt').write_text(text + '\n')
        (out / 'report.json').write_text(json.dumps({
            'mod': name, 'title': title, 'version': version, 'build': env['TAG'], 'marks': before, 'checks': results}, indent=1))
        print(text, flush=True)
        if not args.trial:
            try:  # the map only believes what is written here
                keep_proofs(name, env, results)
                earlier = saved.read(name, [])
                file = saved.save(name, version, env['TAG'], before, results, CHECKS, left)
                print(f'Saved for the map: {file}', flush=True)
                if any(r['check'] == 'package' and r['status'] == PASS for r in results):
                    print(f'This version is kept: {keep.tested(REPO / "mods" / name / "target/horizon-mod" / f"{name}.hmod", name, version)}', flush=True)
                told = json.loads(file.read_text())
                if told['full']:
                    print(*remember(told, earlier), sep='\n', flush=True)
                elif not code(results):
                    print('Not done yet: this wasn\'t a full run, and only a full run on the final version counts.', flush=True)
            except Exception as error:
                print(f'NOT SAVED for the map: {error!r}', flush=True)
        codes.append(code(results))
        short.append(f'{("PASS", "FAIL", "NOT TESTED")[codes[-1]]:13} {title}: {conclusion(results)}')
    if len(found) > 1:
        print('\n' + '\n'.join(short))
    return 1 if 1 in codes else max(codes)


if __name__ == '__main__':
    sys.exit(main())
