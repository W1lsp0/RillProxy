"""Validate the shared policy and the module package without loading any private profile."""
from pathlib import Path
from zipfile import ZipFile
import sys
import yaml

base = Path(__file__).resolve().parents[1]
path = 'rillproxy/policies/hotspot.yaml'
policy = yaml.safe_load((base / path).read_bytes())
assert set(policy) == {'dns', 'rules', 'rule-providers', 'sniffer', 'profile'}
providers = policy['rule-providers']
assert len(providers) == 8
assert policy['rules'][-1] == 'MATCH,PROXY'
assert policy['dns']['listen'].startswith('127.0.0.1:')
assert policy['dns']['enhanced-mode'] == 'normal'
sniffer = policy['sniffer']
assert all(sniffer[key] is True for key in ('enable', 'parse-pure-ip', 'force-dns-mapping'))
assert sniffer['override-destination'] is False
assert not sniffer.get('skip-domain')
assert {'TLS', 'HTTP', 'QUIC'} <= sniffer['sniff'].keys()
assert sniffer['sniff']['HTTP']['override-destination'] is False
for protocol, options in sniffer['sniff'].items():
    assert options.get('override-destination', sniffer['override-destination']) is False, protocol
for key, spec in providers.items():
    assert spec['type'] == 'http' and spec['interval'] == 86400
    assert spec['url'].startswith(('https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/', 'https://ruleset.skk.moe/Clash/'))
    assert spec['path'] == './ruleset/' + key + ('.mrs' if spec['format'] == 'mrs' else '.txt')
    assert spec['proxy'] == 'PROXY'
lookup = {}
for domains, servers in policy['dns']['nameserver-policy'].items():
    if domains.startswith('rule-set:'):
        for key in domains[9:].split(','):
            assert key in providers and providers[key]['behavior'] != 'ipcidr'
            lookup[key] = 'PROXY' if all('#PROXY' in s for s in servers) else 'DIRECT'
used = []
for line in policy['rules']:
    cells = line.split(',')
    if cells[0] == 'RULE-SET':
        _, key, target = cells[:3]
        used.append(key)
        if providers[key]['behavior'] != 'ipcidr':
            assert lookup[key] == target
assert set(used) == set(providers)
assert [k for k in used if k in lookup] == list(lookup)
if len(sys.argv) == 2:
    with ZipFile(sys.argv[1]) as z:
        assert {s for s in z.namelist() if s.startswith('rillproxy/')} == set((base/'package-files.txt').read_text().splitlines())
        assert z.read(path) == (base/path).read_bytes()
        assert not any(n.startswith(('rillproxy/run/', 'rillproxy/clash/ruleset/')) or n.endswith(('.bak', 'hotspot.list')) for n in z.namelist())
print('Hotspot policy checks passed')
