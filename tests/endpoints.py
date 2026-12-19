"""Offline integration test: python3 tests/endpoints.py /path/to/mihomo /path/to/yq."""
from contextlib import ExitStack
from pathlib import Path
from socketserver import BaseRequestHandler, TCPServer
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time

import yaml


class Echo(BaseRequestHandler):
    def handle(self):
        self.request.settimeout(2)
        self.request.sendall(self.request.recv(4, socket.MSG_WAITALL))


def sandbox(base, yq):
    repo = Path(__file__).resolve().parents[1]
    for sub in ('bin', 'scripts', 'run', 'policies', 'clash/ruleset'):
        (base / sub).mkdir(parents=True)
    (base / 'bin/yq').symlink_to(Path(yq).resolve())
    for manifest in ('Cargo.toml', 'Cargo.lock'):
        shutil.copy(repo / 'controller' / manifest, base)
    shutil.copytree(repo / 'controller/src', base / 'src')
    script = base / 'scripts/prepare.policy'
    shutil.copy(repo / 'rillproxy/scripts/prepare.policy', script)
    for path in [script, *(base / 'src').glob('*.rs')]:
        path.write_text(path.read_text().replace('/data/adb/rillproxy', str(base)))
    subprocess.run(['cargo', 'build', '--quiet', '--offline', '--locked', '--target-dir', base / 'target'],
                   cwd=base, check=True)
    ctl = base / 'scripts/rillproxy.control'
    ctl.symlink_to(base / 'target/debug/rillproxy-control')
    return ctl


def direct(proxy, target):
    ip, port = target.server_address
    with socket.create_connection(('127.0.0.1', proxy), timeout=2) as client:
        client.sendall(b'\x05\x01\x00')
        assert client.recv(2, socket.MSG_WAITALL) == b'\x05\x00'
        client.sendall(b'\x05\x01\x00\x01' + socket.inet_aton(ip) + port.to_bytes(2, 'big'))
        assert client.recv(10, socket.MSG_WAITALL)[:2] == b'\x05\x00'
        client.sendall(b'ping')
        return client.recv(4, socket.MSG_WAITALL) == b'ping'


def wait_direct(proxy, target):
    for _ in range(50):
        try:
            if direct(proxy, target):
                return
        except ConnectionRefusedError:
            pass
        time.sleep(.1)
    raise AssertionError(f'No DIRECT route to {target.server_address}')


def check(mihomo, yq):
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
        base = Path(tmp)
        ctl = sandbox(base, yq)
        clash = base / 'clash'
        active, other = clash / 'manual.yaml', clash / 'other profile.yml'
        runtime = base / 'run/hotspot.yaml'
        provider = clash / 'ruleset/rillproxy-endpoints.txt'
        # With a REJECT fallback, only a matching endpoint can echo our probe.
        servers = [stack.enter_context(TCPServer((ip, 0), Echo))
                   for ip in ('127.0.0.1', '127.0.0.1', '127.0.0.2', '127.0.0.2')]
        for server in servers:
            threading.Thread(target=server.serve_forever, args=(.05,), daemon=True).start()
            stack.callback(server.shutdown)
        literal, wrong, before, after = servers
        with socket.socket() as spare:
            spare.bind(('127.0.0.1', 0))
            proxy = spare.getsockname()[1]
        policy = {'dns': {'enable': False}, 'sniffer': {'enable': False}, 'profile': {},
                  'rules': ['MATCH,PROXY'], 'rule-providers': {}}
        (base / 'policies/hotspot.yaml').write_text(yaml.safe_dump(policy))
        node = dict(type='trojan', name='test', password='test-only',
                    server='192.0.2.10', port=literal.server_address[1])
        active.write_text(yaml.safe_dump({
            'socks-port': proxy, 'proxies': [node],
            'proxy-groups': [dict(name='PROXY', type='select', proxies=['REJECT'])],
        }))

        def set_alias(target):
            # Exercise more than Mihomo's limit of 28 ranges per DST-PORT.
            used = {server.server_address[1] for server in servers}
            ports = [p for p in range(20001, 20126, 2) if p not in used]
            ports.append(target.server_address[1])
            other.write_text(yaml.safe_dump({
                'proxies': [dict(node, name=f'example-{p}', server='node.invalid', port=p) for p in ports],
                'hosts': {'node.invalid': 'alias.invalid', 'alias.invalid': '198.51.100.10'},
            }))

        def localize():
            # Production skips loopbacks. Only translate the generated test addresses.
            rules = provider.read_text()
            assert '192.0.2.10/32' in rules and rules.count('198.51.100.10/32') == 3, rules
            staged = provider.with_suffix('.tmp')
            staged.write_text(rules.replace('192.0.2.10/32', '127.0.0.1/32')
                                   .replace('198.51.100.10/32', '127.0.0.2/32'))
            staged.replace(provider)

        set_alias(before)
        originals = [p.read_bytes() for p in (active, other)]
        subprocess.run(['sh', base / 'scripts/prepare.policy', active, runtime], check=True)
        assert [p.read_bytes() for p in (active, other)] == originals
        assert yaml.safe_load(runtime.read_text())['rules'][0] == 'RULE-SET,rillproxy-endpoints,DIRECT,no-resolve'
        localize()
        proc = subprocess.Popen([mihomo, '-d', clash, '-f', runtime])
        try:
            wait_direct(proxy, literal)
            assert not direct(proxy, wrong)
            assert direct(proxy, before)
            assert not direct(proxy, after)
            set_alias(after)
            subprocess.run([ctl, 'endpoints'], check=True)
            localize()
            wait_direct(proxy, after)
            assert not direct(proxy, before)
            assert direct(proxy, literal)
            assert not direct(proxy, wrong)
        finally:
            proc.terminate()
            proc.wait(timeout=5)
    print('Endpoint rules matched only the configured server ports and refreshed live')


if __name__ == '__main__':
    check(*sys.argv[1:])
