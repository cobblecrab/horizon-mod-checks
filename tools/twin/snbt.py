"""Reads the text Minecraft prints for saved data (SNBT) into plain Python values."""
import re

NUMBER = re.compile(r'[+-]?(\d+\.?\d*([eE][+-]?\d+)?|\.\d+([eE][+-]?\d+)?)([bBsSlLfFdD]?)$')
BARE = re.compile(r'[^\s,:;\[\]{}"\']+')


class SnbtError(ValueError):
    pass


def parse(text, start=0):
    """The value at `start` and the position after it."""
    at = _skip(text, start)
    if at >= len(text):
        raise SnbtError('nothing to read')
    char = text[at]
    if char == '{':
        return _compound(text, at + 1)
    if char == '[':
        return _list(text, at + 1)
    if char in '"\'':
        return _quoted(text, at)
    found = BARE.match(text, at)
    if not found:
        raise SnbtError(f'unexpected {char!r} at {at}')
    return _bare(found.group()), found.end()


def loads(text):
    value, end = parse(text)
    if text[end:].strip():
        raise SnbtError(f'text left over at {end}: {text[end:end + 40]!r}')
    return value


def _skip(text, at):
    while at < len(text) and text[at].isspace():
        at += 1
    return at


def _expect(text, at, chars):
    at = _skip(text, at)
    if at >= len(text) or text[at] not in chars:
        raise SnbtError(f'expected one of {chars!r} at {at}')
    return text[at], at + 1


def _bare(word):
    if word in ('true', 'false'):
        return int(word == 'true')
    found = NUMBER.match(word)
    if not found:
        return word
    kind = found.group(4).lower()
    body = word[:-1] if kind else word
    if kind in ('f', 'd') or any(c in body for c in '.eE'):
        return float(body)
    return int(body)


def _quoted(text, at):
    quote, out, at = text[at], [], at + 1
    while at < len(text):
        char = text[at]
        if char == '\\':
            out.append({'n': '\n', 't': '\t'}.get(text[at + 1], text[at + 1]))
            at += 2
        elif char == quote:
            return ''.join(out), at + 1
        else:
            out.append(char)
            at += 1
    raise SnbtError('a quote is never closed')


def _compound(text, at):
    out = {}
    at = _skip(text, at)
    if text[at:at + 1] == '}':
        return out, at + 1
    while True:
        at = _skip(text, at)
        if text[at:at + 1] in ('"', "'"):
            key, at = _quoted(text, at)
        else:
            found = BARE.match(text, at)
            if not found:
                raise SnbtError(f'expected a name at {at}')
            key, at = found.group(), found.end()
        _, at = _expect(text, at, ':')
        out[key], at = parse(text, at)
        char, at = _expect(text, at, ',}')
        if char == '}':
            return out, at


def _list(text, at):
    out = []
    typed = re.match(r'\s*[BIL];', text[at:])
    if typed:
        at += typed.end()
    at = _skip(text, at)
    if text[at:at + 1] == ']':
        return out, at + 1
    while True:
        value, at = parse(text, at)
        out.append(value)
        char, at = _expect(text, at, ',]')
        if char == ']':
            return out, at
