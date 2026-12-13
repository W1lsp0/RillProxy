"""Run with python3 tests/sniffer.py /path/to/mihomo. No Internet or nodes needed."""
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import time

import yaml


def listener():
    sock = socket.socket()
    sock.bind(('127.0.0.1', 0))
    sock.settimeout(4)
    sock.listen()
    return sock


def handshake(port, target):
    sock = socket.create_connection(('127.0.0.1', port), timeout=4)
    sock.sendall(b'\x05\x01\x00')
    assert sock.recv(2, socket.MSG_WAITALL) == b'\x05\x00'
    sock.sendall(b'\x05\x01\x00\x01' + socket.inet_aton('127.0.0.1') + target.to_bytes(2, 'big'))
    assert sock.recv(2, socket.MSG_WAITALL) == b'\x05\x00'
    return sock


def client_hello(host):
    out = ssl.MemoryBIO()
    client = ssl.create_default_context().wrap_bio(ssl.MemoryBIO(), out, server_hostname=host)
    try:
        client.do_handshake()
    except ssl.SSLWantReadError:
        return out.read()
    raise AssertionError('expected a TLS ClientHello')


def check(binary):
    root = Path(__file__).resolve().parents[1]
    sniff = yaml.safe_load((root / 'rillproxy/policies/hotspot.yaml').read_text())['sniffer']
    # Only the sniffed domain can satisfy the rule. Resolving that domain
    # would point elsewhere, so success also proves the numeric IP survived.
    host = 'route-test.invalid'
    with tempfile.TemporaryDirectory() as tmp, listener() as target:
        target_port = target.getsockname()[1]
        with listener() as spare:
            port = spare.getsockname()[1]
        for proto in ('TLS', 'HTTP'):
            sniff['sniff'][proto]['ports'] = [target_port]
        cfg = {'socks-port': port, 'mode': 'rule', 'sniffer': sniff,
               'hosts': {host: '127.0.0.2'}, 'rules': [f'DOMAIN,{host},DIRECT', 'MATCH,REJECT']}
        Path(tmp, 'config.yaml').write_text(yaml.safe_dump(cfg))
        proc = subprocess.Popen([binary, '-d', tmp])
        try:
            for _ in range(50):
                try:
                    with socket.create_connection(('127.0.0.1', port), timeout=.2):
                        break
                except OSError:
                    time.sleep(.1)
            for body in [f'GET / HTTP/1.1\r\nHost: {host}\r\n\r\n'.encode(), client_hello(host)]:
                with handshake(port, target_port) as client:
                    client.sendall(body)
                    with target.accept()[0] as peer:
                        peer.settimeout(3)
                        assert peer.recv(len(body), socket.MSG_WAITALL) == body
        finally:
            proc.terminate()
            proc.wait(timeout=5)
    print('HTTP and TLS domain rules kept the original IP')


if __name__ == '__main__':
    check(sys.argv[1])
