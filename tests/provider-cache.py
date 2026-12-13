"""Offline Mihomo integration test. Supply a local Mihomo executable."""
from pathlib import Path
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.request import Request, urlopen
from urllib.error import URLError, HTTPError
import json
import socket
import subprocess
import sys
import tempfile
import threading
import time

import yaml


class Unavailable(BaseHTTPRequestHandler):
    def do_GET(self):
        self.server.reached = True
        self.send_error(503)

    def log_message(self, *args):
        pass


def check(binary):
    with tempfile.TemporaryDirectory() as temp, HTTPServer(('127.0.0.1', 0), Unavailable) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with socket.socket() as spare:
            spare.bind(('127.0.0.1', 0))
            controller = '127.0.0.1:%d' % spare.getsockname()[1]
        cache = Path(temp, 'cache.txt')
        original = b'+.example.org\n'
        cache.write_bytes(original)
        provider = dict(type='http', behavior='domain', format='text', interval=86400,
                        path='./cache.txt', url='http://127.0.0.1:%d/list' % server.server_port)
        config = {'external-controller': controller, 'rule-providers': {'local': provider},
                  'rules': ['RULE-SET,local,DIRECT', 'MATCH,DIRECT']}
        Path(temp, 'config.yaml').write_text(yaml.safe_dump(config))
        api = 'http://' + controller + '/providers/rules'
        proc = subprocess.Popen([binary, '-d', temp])
        try:
            for _ in range(60):
                try:
                    with urlopen(api, timeout=2) as resp:
                        if json.load(resp)['providers']['local']['ruleCount'] == 1:
                            break
                except (KeyError, URLError):
                    pass
                time.sleep(.1)
            else:
                raise AssertionError('Cached provider did not load')
            try:
                urlopen(Request(api + '/local', method='PUT'), timeout=5).close()
            except HTTPError as error:
                assert getattr(server, 'reached', False), 'Provider did not contact test server'
                assert 500 <= error.code < 600, error.code
            else:
                raise AssertionError('Expected refresh failure')
            with urlopen(api, timeout=2) as resp:
                assert json.load(resp)['providers']['local']['ruleCount'] == 1
            assert cache.read_bytes() == original
        finally:
            proc.terminate()
            proc.wait(timeout=5)
            server.shutdown()
    print('Failed HTTP refresh retained both in-memory rules and cache file')


if __name__ == '__main__':
    check(sys.argv[1])
