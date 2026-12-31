#!/usr/bin/env python3
"""The list to try before a mod goes in the pack (map, D206): every spot where two mods want the same thing, and what came of it.

    python3 tools/pack/spots.py                          # what the pack in pack/mods.toml has left to try
    python3 tools/pack/spots.py --new FILE...            # the same with these new or changed .hmod files in it: only what they change is open
    python3 tools/pack/spots.py --all                    # also what was answered before
    python3 tools/pack/spots.py --say KEY fine HOW "what I did and saw"      # or: clash. HOW is tried, played or read
    options: --files FILE... instead of pack/mods.toml

Every run compares all pairs of the whole pack, not only the new mod. So as soon as this program learns a new kind of clash, it shows
that kind between older mods too. Nothing joins the pack until those lines have an answer as well (the pack owner agreed on 2026-12-30).

The answers are in pack/spots.toml. An answer holds as long as the code of that spot is the same in every mod that shares it, so a new version
of a mod opens only the lines that it really changed. `read` is the weakest: nobody saw it happen.

It also names what past clashes taught us (LEARNED). Those are repaired first, before anything is built. **A new clash? Give it a test, and
add a rule there when a program could have seen it.** docs/how-to/whole-pack.md has the whole way.

What it can't see: a mod of WebAssembly without its source, and two mods that only meet through what they do in the world. For those the mods'
own situations are played with the whole pack in (tools/pack/everybody.py).
"""

import argparse
import hashlib
import json
import os
import re
import sys
import tomllib
import zipfile
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PROJECT = Path("/mnt/project-files")
ANSWERS = REPO / "pack/spots.toml"
HOW = ("tried", "played", "read")

# Keys that every screen uses, and that no mod takes for itself.
COMMON_KEYS = {"unknown", "escape", "enter", "tab", "backspace", "delete", "up", "down", "left", "right", "home", "end", "page.up", "page.down",
               "left.shift", "right.shift", "left.control", "right.control", "left.alt", "right.alt", "keypad.enter", "space", "mouse.left", "mouse.right", "mouse.middle"}
# The game's own keys that do something while one plays (Options.keyMappings, and Horizon's own emotes). Those with F3 don't count.
GAME_KEYS = {"w": "walking", "a": "walking", "s": "walking", "d": "walking", "q": "dropping", "e": "the inventory", "t": "the chat", "slash": "a command",
             "o": "friends", "p": "the other players", "f1": "hiding the screen", "f2": "a screenshot", "f5": "looking from outside", "f11": "the full screen",
             "f": "the other hand", "r": "the same recipe again", "c": "saving a hotbar", "x": "loading a hotbar", "l": "advancements", "g": "quick actions",
             "b": "emotes", **{str(n): "the hotbar" for n in range(1, 10)}}
# The game's own commands, from the list that 26.4.1 writes itself.
GAME_COMMANDS = set("""
advancement attribute ban ban-ip banlist bossbar clear clone compute damage data datapack debug defaultgamemode deop dialog difficulty effect enchant
execute experience fetchprofile fill fillbiome forceload function gamemode gamerule give help item jfr kick kill list locate loot me msg op pardon
pardon-ip particle perf place playsound posteffect publish random recipe reload return ride rotate save-all save-off save-on say schedule scoreboard
seed setblock setidletimeout setworldspawn spawnpoint spectate spreadplayers stop stopsound stopwatch summon swing tag team teammsg teleport tell
tellraw test tick time title tm tp transfer trigger unpublish version w waypoint weather whitelist worldborder xp
""".split())
# Where mods draw something on the screen. Nobody can take anything from another there, but one can cover the other, and no test of a mod sees that.
DRAWS = re.compile(r"gui_layer_draw|screen_render_\w+|screen_opening|screen_init\w*|item_tooltip|tooltip_gather_components|draw_stack_tooltip\w*|render_level_stage")
# A listener that takes away, puts another in the place, or empties: the ones after it get something else. Adding alone takes nothing from anybody.
CHANGES = re.compile(r"\bevent(?:\.\w+)+\.(?:clear|retain\w*|remove\w*|swap_remove|truncate|drain|take|replace|dedup\w*)\(|\*?\bevent(?:\.\w+)+\s*[-+*/]?=(?!=)|\bevent\.set_\w+\(")
TOLD = re.compile(r"/(?:lang|tags)/")  # files that the game adds together, whoever brings them


def sha(*texts):
    return hashlib.sha256("\0".join(texts).encode()).hexdigest()[:12]


def body(text, start):
    """From `start` to the end of the block that opens after it. Good enough for code that a formatter wrote."""
    at = text.find("{", start)
    if at < 0:
        return text[start:]
    deep, i = 1, at + 1
    while deep and i < len(text):
        deep += {"{": 1, "}": -1}.get(text[i], 0)
        i += 1
    return text[start:i]


def bare(text):
    """Code without its comments."""
    return re.sub(r"(?m)(?<!:)//.*$", "", text)


class Mod:
    def __init__(self, manifest, files):
        """`files`: {path: text, or None when it's no text we read}."""
        self.manifest, self.files = manifest, files
        self.id, self.name, self.version = manifest["id"], manifest.get("name", manifest["id"]), str(manifest.get("version", "?"))
        self.code = {path: bare(text) for path, text in files.items()
                     if text is not None and path.startswith("src/") and path.endswith(".rs") and "test" not in Path(path).stem}
        self.mixins = manifest.get("native", {}).get("mixin", [])
        # A mod that is only WebAssembly comes without its code, and one that brings a jar has its files in there: nobody can look inside.
        self.closed = "wasm" in manifest and not self.code or bool(manifest.get("jar"))
        self.names = {self.id, *manifest.get("namespaces", [])}

    def listeners(self):
        """{hook: (its code, whether it may stop it for the others, whether it changes what they get)} of every `impl Hooks for`."""
        found = {}
        for text in self.code.values():
            for one in re.finditer(r"impl(?:<[^>]*>)? (?:\w+::)*Hooks for \w+", text):
                inside = body(text, one.start())
                for hook in re.finditer(r"\n    fn (\w+)\([^{;]*?\)\s*(->[^{;]*)?\{", inside):
                    code = body(inside, hook.start())
                    only_looks = re.search(r"Flow::Continue\s*\}$", code) and not re.search(r"[Cc]ancel|\w!\(event|return (?!Flow::Continue)", code)
                    found[hook[1]] = (code, bool(hook[2]) and not only_looks, bool(CHANGES.search(code)))
        return found


def read(file):
    with zipfile.ZipFile(file) as packed:
        files = {}
        for one in packed.infolist():
            if not one.is_dir():
                small = one.filename.endswith((".rs", ".toml", ".json", ".mcmeta")) and one.file_size < 2_000_000
                files[one.filename] = packed.read(one).decode(errors="replace") if small else None
        return Mod(tomllib.loads(files["horizon-mod.toml"]), files)


def plain(target):
    return re.sub(r"<[^<>]*>|\s", "", target)


def spots(mods, game=None):
    """[{key, what, mods: {id: fingerprint}, first, quiet}] for every spot that two mods share. `first`: look at this one first, and why.
    `quiet`: nobody can take anything from the others there, so it isn't tried by hand. The mods' own situations play it."""
    shared = defaultdict(dict)
    look, about = {}, {}

    def add(key, what, mod, text):
        shared[key][mod.id] = sha(shared[key].get(mod.id, ""), text)
        about[key] = what

    answers, same_words, stoppers, changers = defaultdict(list), defaultdict(list), defaultdict(set), defaultdict(set)
    owners = {name: mod for mod in mods for name in mod.names}
    for mod in mods:
        own, code = mod.names, "\n".join(mod.code.values())
        consts = dict(re.findall(r'const (\w+):\s*&(?:\'static )?str\s*=\s*"([^"]*)"', code))
        for mixin in mod.mixins:
            key = f"function {plain(mixin['target'])}"
            add(key, "They all change this function of the game", mod, repr(sorted(mixin.items(), key=str)) + (mod.files.get(mixin.get("helper", "")) or ""))
            if mixin.get("cancellable") or mixin.get("kind") == "OVERWRITE":
                answers[key].append(mod.id)
            elif mixin.get("selector"):
                same_words[key, plain(mixin["selector"]), mixin.get("ordinal")].append(mod.id)
        for hook, (code, stops, changes) in mod.listeners().items():
            add(f"listener {hook}", "They all listen here", mod, code)
            if stops:
                stoppers[f"listener {hook}"].add(mod.id)
            if changes:
                changers[f"listener {hook}"].add(mod.id)
        if any("KeyRegistration" in text for text in mod.code.values()):
            for key in {key for text in mod.code.values() for key in re.findall(r'"key\.(?:keyboard\.)?((?:mouse\.)?[a-z0-9.]+)"', text)
                        if f'"key.keyboard.{key}"' in text or key.startswith("mouse.")} - COMMON_KEYS:
                add(f"key {key}", "They all use this key", mod, "")
                if key in GAME_KEYS:
                    look[f"key {key}"] = f"The game itself uses it for {GAME_KEYS[key]}: does that still work, and is it meant only for a screen or a text box?"
        for path, text in mod.code.items():
            for quoted, named in set(re.findall(r'(?<!process::)\bCommand::new\(\s*(?:&?format!\(\s*)?(?:"(\{?\w+)|(?:\w+::)*([A-Z][A-Z0-9_]*)\b)', text)):
                word = consts.get(named, mod.id) if named else mod.id if quoted.startswith("{") else quoted
                add(f"command /{word}", "They all have this command", mod, "")
                if word in GAME_COMMANDS:
                    look[f"command /{word}"] = "The game itself has this command: does it still do all it did?"
        for path, text in mod.files.items():
            parts = path.split("/")
            if len(parts) > 2 and parts[0] in ("data", "assets") and parts[1] not in own and not TOLD.search(path):
                add(f"file {path}", "They all bring this file", mod, text or "")
                if (owner := owners.get(parts[1])) and owner is not mod:
                    add(f"file {path}", "One brings a file for the other", owner, owner.files.get(path) or "")
        for name in own:
            add(f"name {name}:", "They all put things under this name", mod, "")
    for (key, words, _), who in same_words.items():
        if len(who) > 1:
            look[key] = f"{' and '.join(sorted(who))} change the same words there, `{words}`: does the second keep what the first made of it?"
    for key, who in shared.items():
        if len(who) > 1 and key.startswith(("function", "listener")) and DRAWS.search(key):
            look[key] = "They all draw there: does one cover another, or put its lines in between?"
    for key, who in changers.items():
        look[key] = f"{', '.join(sorted(who))} may take something away there: do the others still get all they need?"
    for key, who in stoppers.items():
        look[key] = f"{', '.join(sorted(who))} may stop it for the others: only for its own things?"
    for key, who in answers.items():
        look[key] = f"{' and '.join(sorted(who))} may answer in the game's place: do the others still get asked?"
    return [{"key": key, "what": about[key], "mods": dict(sorted(who.items())), "first": look.get(key),
             "quiet": key.startswith(("function", "listener")) and key not in look}
            for key, who in sorted(shared.items(), key=lambda one: (one[0] not in look, one[0]))
            if len(who) > 1 or key.startswith(("key ", "command ")) and key in look] + same_recipes(mods, game)


# --- Two recipes for the same things ----------------------------------------------------------------------------------

ONE_THING = ("smelting", "blasting", "smoking", "campfire_cooking")
GAME = Path(os.environ.get("HZ", "/root/hz")) / "twin/launcher-home/hl/versions"


def of_the_game():
    """The game's own recipes and tags, {path: text}, from the resources of the newest Horizon here. Without them only the mods are compared."""
    found = sorted(GAME.glob("*/.local/horizon-client/*/data"), key=lambda one: one.stat().st_mtime)
    if not found:
        return {}
    return {str(file.relative_to(found[-1].parent)): file.read_text() for kind in ("recipe", "tags/item") for file in found[-1].glob(f"*/{kind}/**/*.json")}


def loaded(text):
    try:
        found = json.loads(text)
        return found if isinstance(found, dict) else {}
    except ValueError:
        return {}


def items_of_tags(sources):
    """{tag: the items in it}, with everything that anybody puts in."""
    said = defaultdict(set)
    for files in sources:
        for path, text in files.items():
            if text and (one := re.fullmatch(r"data/([^/]+)/tags/item/(.+)\.json", path)):
                said[f"{one[1]}:{one[2]}"] |= {value["id"] if isinstance(value, dict) else value for value in loaded(text).get("values", [])}
    done = {}

    def of(tag):
        if tag not in done:
            done[tag] = set()  # a tag in a circle
            done[tag] = {item for value in said.get(tag, ()) for item in (of(full(value[1:])) if value.startswith("#") else [full(value)])}
        return done[tag]
    return of


def full(name):
    return name if ":" in name else f"minecraft:{name}"


def wanted(one, tag):
    """The items that fit in one square of a recipe."""
    if isinstance(one, list):
        return frozenset(item for each in one for item in wanted(each, tag))
    if isinstance(one, dict):  # with components or the like: then the item alone says too little, so it only fits itself
        return frozenset([json.dumps(one, sort_keys=True)])
    return frozenset((tag(full(one[1:])) or [f"#{full(one[1:])}"]) if one.startswith("#") else [full(one)])  # a tag that only the game's code fills


def squares(recipe, tag):
    """(kind, its rows or None, all that it wants), or None for a kind of recipe that can't get in another's way."""
    kind = recipe.get("type", "").removeprefix("minecraft:")
    if kind in ONE_THING and "ingredient" in recipe:
        return kind, None, [wanted(recipe["ingredient"], tag)]
    if kind == "crafting_shapeless":
        return "crafting", None, [wanted(one, tag) for one in recipe.get("ingredients", [])]
    if kind == "crafting_shaped" and recipe.get("pattern"):
        rows = [[wanted(recipe["key"][sign], tag) if sign != " " else None for sign in row] for row in recipe["pattern"]]
        return "crafting", rows, [one for row in rows for one in row if one is not None]
    return None


def both_fit(one, two):
    """Whether the same things in the same squares make both."""
    (_, rows, all_one), (_, other, all_two) = one, two
    if rows and other:
        def same(a, b):
            return len(a) == len(b) and all(len(x) == len(y) and all((p is None) == (q is None) and (p is None or p & q) for p, q in zip(x, y)) for x, y in zip(a, b))
        return same(rows, other) or same(rows, [row[::-1] for row in other])
    taken = {}  # which of the second each of the first is put on

    def place(at, seen):
        for to, items in enumerate(all_two):
            if to not in seen and all_one[at] & items:
                seen.add(to)
                if to not in taken or place(taken[to], seen):
                    taken[to] = at
                    return True
        return False
    return all(place(at, set()) for at in range(len(all_one)))


def same_recipes(mods, game=None):
    """Two recipes of two mods, or of a mod and the game, that want the same things and make something else: the player only gets one of them."""
    game = game or {}
    tag, by_item, every = items_of_tags([game, *(mod.files for mod in mods)]), defaultdict(list), []
    for who, files in [("the game", game), *((mod.id, mod.files) for mod in mods)]:
        for path, text in files.items():
            if text and (one := re.fullmatch(r"data/([^/]+)/recipe/(.+)\.json", path)):
                recipe = loaded(text)
                made = recipe.get("result")
                made = made.get("id") if isinstance(made, dict) else made
                if made and (fits_in := squares(recipe, tag)) and all(fits_in[2]):
                    every.append((who, f"{one[1]}:{one[2]}", full(made), fits_in, text))
    found = {}
    for at, (who, name, made, fits_in, text) in enumerate(every):
        rarest = min(fits_in[2], key=len)
        for other in {other for item in rarest for other in by_item[fits_in[0], len(fits_in[2]), item]}:
            who2, name2, made2, fits_too, text2 = every[other]
            if who2 != who and made2 != made and name2 != name and both_fit(fits_too, fits_in):
                pair = sorted([(who2, name2, made2, text2), (who, name, made, text)])
                found[f"recipe {pair[0][1]} and {pair[1][1]}"] = {
                    "what": f"The same things make {pair[0][2]} and {pair[1][2]}, and a player only gets one of them", "first": None, "quiet": False,
                    "mods": {one[0]: sha(one[3]) for one in pair}}
        for item in set().union(*fits_in[2]):
            by_item[fits_in[0], len(fits_in[2]), item].append(at)
    return [{"key": key, **spot} for key, spot in sorted(found.items())]


# --- What past clashes taught us --------------------------------------------------------------------------------------

def one_spelling(mods):
    """Jade wrote `Game<'_>::pauses_game` and four of ours `Game::pauses_game`: the launcher built nothing (December 30, 2026)."""
    seen = defaultdict(lambda: defaultdict(set))
    for mod in mods:
        for mixin in mod.mixins:
            seen[plain(mixin["target"])][mixin["target"]].add(mod.id)
    for place, ways in seen.items():
        if len(ways) > 1:
            odd = [f"{', '.join(sorted(who))} as {way}" for way, who in ways.items() if way != place]
            yield f"{place} is written in two ways, and then the launcher builds nothing: {'; '.join(odd)}"


def nobody_left_out(mods):
    """GeOre answered for the game without asking the others, and came before Lithostitched: every village was gone (lithostitched-10)."""
    lines = defaultdict(list)
    for mod in mods:
        for mixin in mod.mixins:
            if mixin.get("kind") in ("HEAD", "OVERWRITE"):
                helper = bare(mod.files.get(mixin.get("helper", "")) or "")
                name = plain(mixin["target"]).split("::")[-1]
                alone = mixin.get("cancellable") and helper and "Continue" not in helper and not re.search(rf"\b{name}\(", helper)
                lines[plain(mixin["target"])].append((mixin.get("priority", 1000), mod.id, bool(alone or mixin["kind"] == "OVERWRITE")))
    for place, line in lines.items():
        line.sort()
        for at, (_, who, alone) in enumerate(line):
            after = [mod for _, mod, _ in line[at + 1:] if mod != who]
            if alone and after:
                yield (f"{who} always answers {place} itself, and {', '.join(after)} after it never gets asked. Those go first (`priority = 200`) and "
                       "ask the game again")


ONE_AT_A_TIME = "prepare_item_craft_result|prepare_smithing_result"


def shift_crafts_all(mods):
    """Packing Tape listened, and Shift crafted only one of everything, for every recipe of the game (packingtape-16)."""
    for mod in mods:
        found = {hook for hook in mod.listeners() if re.fullmatch(ONE_AT_A_TIME, hook)}
        found |= {one[1] for mixin in mod.mixins if (one := re.search(rf"::native_({ONE_AT_A_TIME})$", mixin["target"]))}
        if found:
            yield f"{mod.id} listens to {', '.join(sorted(found))}: Shift then crafts only one of everything. See docs/how-to/any-mod.md"


def blocks_that_keep_something(mods):
    """Packing Tape asked only `has_block_entity`, which says no for a mod's block made from a plain one (packingtape-15)."""
    for mod in mods:
        for text in mod.code.values():
            for one in re.split(r"\n(?= {0,8}(?:pub(?:\([^)]*\))? )?fn )", text):
                if "has_block_entity(" in one and "block_entity_type" not in one and (name := re.search(r"fn (\w+)", one)):
                    yield (f"{mod.id} asks only has_block_entity in `{name[1]}`: that says no for machines of mods that are made from a plain block. "
                           "Ask block_entity_type too")


def screens_of_its_own(mods):
    """Occultism opened its screen under the name `occultism`, but its id is `occultism_horizon`: its Dictionary never opened."""
    for mod in mods:
        code = "\n".join(mod.code.values())
        consts = dict(re.findall(r'const (\w+): &(?:\'static )?str = "([^"]*)"', code))
        for given in set(re.findall(r"\bmod_screen_open(?:_over_menu)?\(\s*([^)\n]+?)\s*\)", code)):
            name = given.strip('"') if given.startswith('"') else consts.get(given.split("::")[-1])
            if name and name != mod.id:
                yield f"{mod.id} opens its screen as {name}. Horizon only opens it under the mod's own id, so it never comes"


def versions_that_fit(mods):
    """Luminax asked for FramedBlocks ^0.1 and refused 0.4."""
    there = {mod.id: mod.version for mod in mods}
    for mod in mods:
        for other, wish in mod.manifest.get("dependencies", {}).items():
            wish, optional = (wish.get("version", "*"), wish.get("optional", False)) if isinstance(wish, dict) else (wish, False)
            if other not in there:
                if not optional:
                    yield f"{mod.id} needs {other}, and that isn't in the pack"
            elif not fits(there[other], wish):
                yield f"{mod.id} wants {other} {wish}, and the pack has {there[other]}. For a mod of ours write >="


def fits(version, wish):
    """Whether a version fits a wish as Cargo reads it: ^1.2, 1.2, ~1.2, =1.2, >=1.2 and lists of them."""
    def number(text):
        return [int(one) for one in re.findall(r"\d+", text.split("-")[0])][:3]

    def full(numbers):
        return tuple((numbers + [0, 0, 0])[:3])

    have = full(number(version))
    for one in wish.split(","):
        sign, asked = re.match(r"\s*(>=|<=|>|<|=|\^|~|)\s*(.*?)\s*$", one).groups()
        if asked in ("", "*"):
            continue
        low = number(asked)
        want = full(low)
        if sign in (">=", ">", "<=", "<"):
            good = {">=": have >= want, ">": have > want, "<=": have <= want, "<": have < want}[sign]
        elif sign == "=":
            good = have[:len(low)] == want[:len(low)]
        else:
            same = 1 if low[0] or len(low) == 1 else 2 if len(low) == 2 or low[1] else 3
            if sign == "~":
                same = min(2, len(low))
            good = have >= want and have[:same] == want[:same]
        if not good:
            return False
    return True


def tags_that_throw_out(mods):
    """A tag with `replace` throws out what the game and all other mods put in it."""
    for mod in mods:
        for path, text in mod.files.items():
            if text and "/tags/" in path and path.split("/")[1] not in mod.names and loaded(text).get("replace"):
                yield f"{mod.id} throws everybody else out of the tag {path} (`replace`)"


def not_beside(mods):
    """A mod says itself which mods it can't stand."""
    names = {name: mod.id for mod in mods for name in mod.names}
    for mod in mods:
        for other in mod.manifest.get("incompatible", {}):
            if names.get(other, mod.id) != mod.id:
                yield f"{mod.id} says that it can't be in one game with {names[other]}"


def in_the_list_of_jei(mods):
    """JEI's list had neither compass and no tape measure: Horizon only asks for such items when a player opens the creative inventory."""
    late = sorted(mod.id for mod in mods if "build_creative_mode_tab_contents" in mod.listeners())
    for mod in mods:
        if late and "creative_tabs()" in "".join(mod.code.values()) and "jei" in mod.names and not any("refresh_creative_tabs()" in text for text in mod.code.values()):
            yield f"{mod.id} makes its list before Horizon asked {', '.join(late)} for their items in the creative tabs, so those are missing in it"


def the_name_of_the_mod_once(mods):
    """Jade wrote a mod's name below an item in a place where JEI can't see it, so JEI wrote it again."""
    if not any("jei" in mod.names for mod in mods):
        return
    for mod in mods:
        hooks = mod.listeners()
        if "render_tooltip_gather_components" in hooks and "item_tooltip" not in hooks and re.search(r"fn append_mod_name\b", "\n".join(mod.code.values())):
            yield f"{mod.id} writes the name of the mod in render_tooltip_gather_components, where JEI doesn't see it: it stands there twice. Use item_tooltip"


TESTS = re.compile(r"(?:^|/)(?:tests?|\w+_tests?|beside_\w+|java_model)(?:/|\.rs$)")


def talks_to_nobody(mods):
    """JEI wrote a line with `eprintln!` after the launcher's window was closed, and the whole game stopped (December 30, 2026)."""
    for mod in mods:
        if "native" not in mod.manifest:
            continue  # a mod of WebAssembly has no way out to the launcher's window
        found = {path for path, text in mod.code.items() if not TESTS.search(path)
                 and re.search(r"\b(?:e?print(?:ln)?|dbg)!", re.sub(r"//[^\n]*", "", re.split(r"#\[cfg\(test\)\]\s*(?:pub )?mod \w+ *\{", text)[0]))}
        if found:
            yield (f"{mod.id} writes with `eprintln!` or `println!` in {', '.join(sorted(found))}. That stops the whole game once the launcher's window is "
                   "closed. Use `say!` (tools/shared/say.rs)")


def hears_every_mob(mods):
    """Applied Energistics 2, as WebAssembly, asked to hear about every mob in every tick, and cost more than all other mods together (December 30, 2026)."""
    for mod in mods:
        if "wasm" not in mod.manifest or "native" in mod.manifest:
            continue  # for a native mod it's a plain call, that costs next to nothing
        listeners = mod.listeners()
        for hook in ("entity_tick_listened", "block_entity_ticks"):
            code = listeners.get(hook, ("",))[0]
            if re.search(r"\.(?:listened|ticks)\s*=\s*true", code) and not re.search(r"\b(?:if|match)\b|&&|\bkind\b", code):
                yield (f"{mod.id} is WebAssembly and has {hook} for everything there is, in every tick. Each call into WebAssembly costs a lot more than the look "
                       "itself. Ask only for its own kinds, or make it native. How much it is: tools/pack/idle.py")


LEARNED = (one_spelling, nobody_left_out, shift_crafts_all, blocks_that_keep_something, screens_of_its_own, versions_that_fit,
           tags_that_throw_out, not_beside, in_the_list_of_jei, the_name_of_the_mod_once, talks_to_nobody,
           hears_every_mob)


def learned(mods):
    """What those rules find, as lines of the same list. Not a mistake there? Then say `fine` and why, and it stays quiet."""
    return [{"key": f"mistake {found}", "what": rule.__doc__.split("\n")[0], "mods": {}, "first": None, "quiet": False}
            for rule in LEARNED for found in rule(mods)]


# --- The notes that a Claude wrote while building ---------------------------------------------------------------------

def written(mods):
    """The notes under "What could clash" in the MOD.md of the mods of ours that are in the pack, as lines of the same list."""
    sys.path.insert(0, str(REPO / "tools/mod-list"))
    import modfile
    inside, found = {mod.id for mod in mods}, []
    names = {mod.id: re.compile(rf"\b(?:{'|'.join(re.escape(name) for name in {mod.name.removesuffix('-H'), mod.id})})\b", re.I) for mod in mods}
    for one in modfile.every():
        if one["folder"] not in inside:
            continue
        for note in one["clashes"]:
            if note["wrong"] or not note["lines"].get("What could happen"):
                continue
            mark = sha(note["title"], note["lines"]["What could happen"], note["lines"].get("With", ""))
            told = f"{note['title']} {note['lines'].get('With', '')} {note['lines'].get('How to check it again', '')}"
            who = {one["folder"]} | {mod for mod, name in names.items() if name.search(told)}
            found.append({"key": f"note {one['folder']}: {note['title']}", "what": note["lines"]["What could happen"],
                          "mods": {mod: mark for mod in sorted(who)}, "quiet": False,
                          "first": f"With: {note['lines'].get('With', '?')} To try: {note['lines'].get('How to check it again', '?')}"})
    return found


# --- The answers ------------------------------------------------------------------------------------------------------

def answers(file=None):
    file = file or ANSWERS
    return {one["key"]: one for one in tomllib.loads(file.read_text()).get("spot", [])} if file.exists() else {}


def is_open(spot, known):
    """Open: nobody looked, or a mod joined, or the code of that spot changed in one of them. A mod that left opens nothing."""
    answer = known.get(spot["key"])
    return not answer or any(answer["mods"].get(mod) != mark for mod, mark in spot["mods"].items())


def text(value):
    return '"' + str(value).replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ") + '"'


def program():
    """Stands for this program as it is now: another one when it learned something."""
    return sha(Path(__file__).read_text())


def looked_with(file=None):
    """The program with which the whole pack last had no open line left."""
    file = file or ANSWERS
    return tomllib.loads(file.read_text()).get("looked_with") if file.exists() else None


def save(known, file=None, looked=None):
    looked = looked or looked_with(file)
    lines = ["# What came of every spot where mods of the pack meet. Made by tools/pack/spots.py --say, never by hand.",
             "# The codes behind the mods stand for their code at that spot: when it changes, the spot is open again.", "",
             *(["# The program that last saw the whole pack, all pairs, without an open line. It learned something since? Then it looks again.",
                f"looked_with = {text(looked)}", ""] if looked else [])]
    for key in sorted(known):
        one = known[key]
        marks = ", ".join(f"{text(mod)} = {text(mark)}" for mod, mark in sorted(one["mods"].items()))
        lines += ["[[spot]]", f"key = {text(key)}", f"answer = {text(one['answer'])}", f"how = {text(one['how'])}", f"saw = {text(one['saw'])}",
                  f"mods = {{ {marks} }}", ""]
    (file or ANSWERS).write_text("\n".join(lines))


def say(all_spots, key, answer, how, saw, file=None):
    if answer not in ("fine", "clash") or how not in HOW or not saw.strip():
        raise SystemExit(f"Say fine or clash, then one of {', '.join(HOW)}, then what you did and saw")
    hit = [spot for spot in all_spots if spot["key"] == key]
    if not hit:
        raise SystemExit(f"There is no spot '{key}' with these mods")
    known = answers(file)
    known[key] = {"key": key, "answer": answer, "how": how, "saw": saw.strip(), "mods": hit[0]["mods"]}
    save(known, file)


# --- The command ------------------------------------------------------------------------------------------------------

def pack_files():
    sys.path.insert(0, str(Path(__file__).parent))
    import pack
    return [PROJECT / row["file"] for row in pack.rows() if row.get("file")]


def with_new(old, new):
    """The pack with new versions in the place of the old ones."""
    ids = {mod.id for mod in new}
    return [mod for mod in old if mod.id not in ids] + new


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--new", nargs="+", type=Path, default=[])
    ask.add_argument("--files", nargs="+", type=Path)
    ask.add_argument("--all", action="store_true")
    ask.add_argument("--say", nargs=4, metavar=("KEY", "ANSWER", "HOW", "SAW"))
    args = ask.parse_args()
    mods = with_new([read(file) for file in args.files or pack_files()], [read(file) for file in args.new])
    found = learned(mods) + spots(mods, of_the_game()) + written(mods)
    if args.say:
        return say(found, *args.say)
    known = answers()
    quiet = [spot for spot in found if spot["quiet"]]
    found = [spot for spot in found if not spot["quiet"]]
    left = [spot for spot in found if is_open(spot, known)]
    new = {read(file).id for file in args.new}
    if looked_with() != program():
        old = [spot for spot in left if spot["mods"] and not new & set(spot["mods"])]
        print(f"This program learned something since the whole pack was last looked at. {len(old)} open lines are between mods that were there before: "
              "answer those too, or nothing can join the pack.")
        if not left and not args.files:
            save(known, looked=program())
    print(f"{len(mods)} mods meet at {len(found)} spots. {len(left)} to try, {len(found) - len(left)} answered before.")
    print(f"At {len(quiet)} more they only look or add something. The mods' own situations play those: tools/pack/everybody.py.")
    if closed := [mod.name for mod in mods if mod.closed]:
        print(f"Can't look inside, so try these by hand beside the others: {', '.join(closed)}")
    if wrong := [spot for spot in left if spot["key"].startswith("mistake ")]:
        print("\nREPAIR FIRST, we know these mistakes from before:")
        print(*(f"  {spot['key'][8:]}" for spot in wrong), sep="\n")
        left = [spot for spot in left if spot not in wrong]
    if args.new and (loose := [spot["key"][5:] for spot in found if spot["key"].startswith("note ") and spot not in left]):
        print("\nREAD THESE TOO, does one fit the new mod?", *loose, sep="\n  ")
    for spot in (spot for spot in found if spot not in wrong) if args.all else left:
        answer = known.get(spot["key"])
        print(f"\n{'OPEN ' if spot in left else answer['answer'].upper()}  {spot['key']}\n       {spot['what']}{': ' if spot['mods'] else ''}{', '.join(spot['mods'])}")
        if spot["first"]:
            print(f"       {spot['first']}")
        if answer:
            print(f"       {'Before it changed' if spot in left else 'Seen'} ({answer['how']}): {answer['saw']}")
    clashes = [spot["key"] for spot in found if known.get(spot["key"], {}).get("answer") == "clash" and spot not in left]
    if clashes:
        print("\nSTILL CLASHES:", *clashes, sep="\n  ")
    return 1 if left or wrong or clashes else 0


if __name__ == "__main__":
    sys.exit(main())
