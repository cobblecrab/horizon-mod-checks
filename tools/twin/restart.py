#!/usr/bin/env python3
"""Starts a Horizon server with the port, stops it, and starts it again in the same world.

    restart.py SETUP.toml FOLDER

A server without the port does the same first, so that only what the port adds to the log counts. Ends with 1 when the
port's server doesn't start or its log says more, and with 2 when the one without it doesn't start.
"""
import sys
import time
import tomllib
from pathlib import Path

from servers import ServerError, end_together
from twin import maker, new_complaints, unexpected


def twice(server):
    with server:
        server.run('forceload add 0 0')
        time.sleep(3)
        server.stop()
        server.launch()
        time.sleep(3)
        answer = server.run('time query gametime')
        if 'game time is' not in answer.lower():
            raise ServerError(f'no answer after the second start: {answer!r}')


def main():
    setup, out = tomllib.loads(Path(sys.argv[1]).read_text()), Path(sys.argv[2])
    make = maker(setup, 'horizon')
    for with_mod, name in ((False, 'plain'), (True, 'port')):
        try:
            twice(make({}, with_mod, out / name / 'flat'))
        except ServerError as error:
            print(f'{"With" if with_mod else "Without"} the port: {error}')
            return 1 if with_mod else 2
    lines, missing = unexpected(new_complaints(out / 'port', out / 'plain'), setup)
    lines += [f'no longer in the log, so take it out of log.toml: {line}' for line in missing]
    print('\n'.join(['The log complains only with the port:', *lines] if lines else ['Nothing new in the log']))
    return bool(lines)


if __name__ == '__main__':
    end_together()
    sys.exit(main())
