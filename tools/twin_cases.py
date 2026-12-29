"""What the scripts share that write a mod's twin run: places on the ground, and sharing the situations out over servers."""
import json


def spots(things, step, low=-20, high=22):
    """A place for each thing, `step` apart, on ground where things move: further out they stand still."""
    row = range(low, high + 1, step)
    places = [(x, z) for z in row for x in row]
    assert len(places) >= len(things), (len(places), len(things))
    return list(zip(things, places))


def table(values):
    return "{ " + ", ".join(f"{key} = {json.dumps(value)}" for key, value in values.items()) + " }"


def at(x, y, z):
    return " ".join("~" + (str(v) if v else "") for v in (x, y, z))


def shows(x, y, z, block):
    return f"command execute if block {at(x, y, z)} {block}"


class Script:
    def __init__(self, worlds):
        """`worlds` maps a kind of server to its name in the script and how many of them there are."""
        self.load = {kind: dict.fromkeys([kind if count == 1 else f"{kind}_{n}" for n in range(1, count + 1)], 0)
                     for kind, count in worlds.items()}
        self.cases = []

    def case(self, name, do, watch, text, ticks=1, read=None, kind="flat", **more):
        """One situation. `text` is what the answers of the original have to be one of."""
        # Each command waits for a tick, so the situations are shared out over servers that run side by side.
        load = self.load[kind]
        world = min(load, key=load.get)
        steps = more.pop("step", [])
        load[world] += len(do) + sum(len(s["do"]) for s in steps) + len(watch) * (1 + len(read or range(ticks)))
        lines = ["[[case]]", f'world = "{world}"', f"name = {json.dumps(name)}", f"ticks = {ticks}", "alone = true"]
        if read:
            lines.append(f"read = {read}")
        for key, values in [("do", do), ("watch", watch), ("expect_text", text)]:
            lines += [f"{key} = [", *(f"  {json.dumps(v)}," for v in values), "]"]
        never = more.pop("never", {})  # a part of the question: why its answer is never yes
        if never:
            lines.append("never = [" + ", ".join(table({"says": says, "why": why}) for says, why in never.items()) + "]")
        for key, value in more.items():
            lines.append(f"{key} = {table(value) if isinstance(value, dict) else json.dumps(value)}")
        for step in steps:
            lines += ["[[case.step]]", f"at = {step['at']}", f"do = {json.dumps(step['do'])}"]
        self.cases.append("\n".join(lines))

    def write(self, writer, head, settings=None):
        """The whole script. `settings` gives what a kind of server has besides its name."""
        worlds = [f'[[world]]\nname = "{world}"\n{(settings or {}).get(kind, "")}'.rstrip()
                  for kind, names in self.load.items() for world in names]
        print(f"# Written by {writer}. Don't edit.\n{head}\n\n" + "\n\n".join(worlds + self.cases))
