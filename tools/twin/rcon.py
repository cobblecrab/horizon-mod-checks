"""A small client for Minecraft's remote console, which the Java and Horizon servers both speak."""
import socket
import struct
import threading


class RconError(RuntimeError):
    pass


class Rcon:
    LOGIN, COMMAND, END = 3, 2, 200

    def __init__(self, port, password, timeout=60):
        self.socket = socket.create_connection(('127.0.0.1', port), timeout)
        self.socket.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.next, self.one_at_a_time = 1, threading.Lock()
        self._send(1, self.LOGIN, password)
        if self._receive()[0] != 1:
            raise RconError('the server refused the remote console password')

    def _send(self, number, kind, text):
        body = struct.pack('<ii', number, kind) + text.encode() + b'\0\0'
        self.socket.sendall(struct.pack('<i', len(body)) + body)

    def _read(self, count):
        data = b''
        while len(data) < count:
            part = self.socket.recv(count - len(data))
            if not part:
                raise RconError('the server closed the remote console')
            data += part
        return data

    def _receive(self):
        size = struct.unpack('<i', self._read(4))[0]
        data = self._read(size)
        number, kind = struct.unpack('<ii', data[:8])
        return number, kind, data[8:-2]

    def run(self, command):
        """The command's whole answer. Long answers come in pieces, so a second packet that the
        server can only answer afterwards marks the end."""
        with self.one_at_a_time:
            return self._run(command)

    def _run(self, command):
        self.next += 2
        number, end = self.next, self.next + 1
        self._send(number, self.COMMAND, command)
        first = self._receive()
        if first[0] != number:
            raise RconError(f'answer {first[0]} to command {number}')
        self._send(end, self.END, '')
        parts = [first[2]]
        while True:
            answer = self._receive()
            if answer[0] == end:
                return b''.join(parts).decode('utf-8', 'replace')
            parts.append(answer[2])

    def close(self):
        self.socket.close()
