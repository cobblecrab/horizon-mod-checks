"""A mod's own messages, for players of a script: `messages` in twin.toml says what is in one, such as "string tag tags string"."""
import json
import struct

from bot import BotError, Reader, string, varint


def text(words):
    """Java's own way: a smiley is two halves of three bytes each."""
    halves = words.encode('utf-16-be', 'surrogatepass')
    data = b''.join(chr(one).encode('utf-8', 'surrogatepass') for one, in struct.iter_unpack('>H', halves))
    return struct.pack('>H', len(data)) + data


def tag(value):
    """(kind, bytes) of a value from JSON as Minecraft writes it."""
    if isinstance(value, bool):
        return 1, bytes([value])
    if isinstance(value, int):
        return (3, struct.pack('>i', value)) if -2**31 <= value < 2**31 else (4, struct.pack('>q', value))
    if isinstance(value, float):
        return 6, struct.pack('>d', value)
    if isinstance(value, str):
        return 8, text(value)
    if isinstance(value, list):
        parts = [tag(one) for one in value]
        if len({kind for kind, _ in parts}) > 1:
            raise ValueError(f'a list holds one kind of thing: {value}')
        return 9, struct.pack('>Bi', parts[0][0] if parts else 0, len(parts)) + b''.join(data for _, data in parts)
    if isinstance(value, dict):
        return 10, b''.join(bytes([tag(one)[0]]) + text(key) + tag(one)[1] for key, one in value.items()) + b'\0'
    raise ValueError(f'no such thing in a tag: {value!r}')


def whole(value):
    kind, data = tag(value)
    return bytes([kind]) + data


WRITE = {'string': string, 'number': varint, 'tag': whole, 'tags': lambda all_: varint(len(all_)) + b''.join(map(whole, all_))}
READ = {'string': Reader.string, 'number': Reader.varint, 'tag': Reader.nbt, 'tags': lambda reader: [reader.nbt() for _ in range(reader.varint())]}


def write(layout, words):
    """The bytes of a message. `words` is a JSON list with one value for each part, or `raw` and the bytes themselves, for a broken one."""
    if words.startswith('raw '):
        return bytes.fromhex(words[4:])
    values, kinds = json.loads(words), layout.split()
    if len(values) != len(kinds):
        raise ValueError(f'a message has {len(kinds)} parts ({layout}): {words}')
    return b''.join(WRITE[kind](value) for kind, value in zip(kinds, values))


def in_order(value):
    """Java writes the names in a tag in any order."""
    if isinstance(value, dict):
        return {key: in_order(value[key]) for key in sorted(value)}
    return [in_order(one) for one in value] if isinstance(value, list) else value


def read(layout, data):
    """What a message says. One that isn't as the layout says is told as such, and never lost."""
    reader = Reader(data)
    try:
        out = [in_order(READ[kind](reader)) for kind in layout.split()]
    except (BotError, UnicodeDecodeError, struct.error) as error:
        return f'cannot be read ({error}): {data.hex()}'
    return out if reader.at == len(data) else [*out, f'{len(data) - reader.at} bytes too many']


def check(messages):
    for channel, layout in messages.items():
        if not layout.split() or set(layout.split()) - set(WRITE):
            raise ValueError(f'{channel}: a message is made of {", ".join(WRITE)}, not {layout!r}')
