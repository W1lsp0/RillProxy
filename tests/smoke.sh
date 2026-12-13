#!/bin/sh
# Exercise Android scripts with mksh, a native Rust controller and simulated network commands.
set -eu
cd "$(dirname "$0")/.."
shell=$(command -v mksh)
bb=$(command -v busybox)
root=$(mktemp -d)
trap 'test -z "${child:-}" || kill "$child" 2>/dev/null || :; rm -rf "$root"' EXIT
cp -R rillproxy controller/Cargo.* controller/src "$root/"
cd "$root"
mkdir -p rillproxy/run mocks
for script in rillproxy/scripts/* rillproxy/settings.ini; do
  sed -i "s|/system/bin/sh|$shell|g;s|/data/adb/rillproxy|$root/rillproxy|g" "$script"
  "$shell" -n "$script"
done
sed -i "s|/system/bin/sh|$shell|g;s|/data/adb/rillproxy|$root/rillproxy|g;s|/data/system/packages.list|$root/packages.list|g" src/*.rs
sed -i "s|/sys/class/net|$root/net|g" src/tether.rs
mkdir -p net/wlan2
echo 30 > net/wlan2/ifindex
ctl="$root/rillproxy/scripts/rillproxy.control"
cargo build --locked --quiet
cp target/debug/rillproxy-control "$ctl"
echo 'com.example.test 10110 0' > packages.list
export TRACE="$root/trace" BB="$bb"
cat > mocks/stub <<'EOF'
#!/bin/sh
case "${0##*/}" in
  busybox)
    if [ "$1" = ifconfig ]; then echo "meta tun0"
    elif [ "$1" = grep ] && [ "${2:-}" = -qs ] && [ "${3#*rpudp0}" != "${3:-}" ]; then
      test "${NO_UDP_TUN:-}" != true; exit $?
    else exec "$BB" "$@"; fi ;;
  getprop) echo 31 ;;
  tc)
    echo "tc $*" >> "$TRACE"
    case "$*" in
      "filter show dev wlan2 ingress")
        if [ -f mock-filter ]; then cat mock-filter; fi
        if [ -f foreign-filter ]; then cat foreign-filter; fi
        echo "filter protocol ipv6 pref 2 bpf chain 0 handle 0x1 prog_offload_schedcls_tether_upstream6_ether:[*fsobj] direct-action not_in_hw" ;;
      "filter add dev wlan2 ingress protocol ipv6 pref 1 handle 0x5250 matchall classid 1:5250")
        test ! -f mock-filter || exit 1
        echo 'filter protocol ipv6 pref 1 matchall chain 0 handle 0x5250 flowid 1:5250' > mock-filter ;;
      "filter del dev wlan2 ingress protocol ipv6 pref 1 handle 0x5250 matchall") rm mock-filter ;;
      *) exit 1 ;;
    esac ;;
  ss)
    if [ "${NO_DNS:-}" != true ]; then
      for proto in udp tcp; do
        for addr in 127.0.0.1 '[::1]'; do
          echo "$proto LISTEN $addr:1054 pid=$DNS_PID,fd=5"
        done
      done
    fi ;;
  ip) case "$*" in
    *" route add "*|*" route del "*|*" rule add "*|*" rule del "*) echo "ip $*" >> "$TRACE" ;;
    "-4 route show table local_network") echo '192.168.42.0/24 dev wlan2 proto static' ;;
    "-6 route show table local_network") echo 'fe80::/64 dev wlan2 proto static' ;;
    "-4 addr show") echo " inet 192.0.2.1/24" ;; "-6 addr show") echo " inet6 2001:db8::2/64" ;; esac ;;
  iptables|ip6tables|sysctl)
    echo "${0##*/} $*" >> "$TRACE"
    if [ "${FAIL_RULE:-}" = true ]; then
      case "$*" in *"-I OUTPUT -j RILLPROXY_LOCAL"*) exit 1 ;; esac
    fi ;;
esac
exit 0
EOF
chmod +x mocks/stub
for cmd in busybox getprop ip tc ss iptables ip6tables sysctl; do ln -s stub "mocks/$cmd"; done
export PATH="$root/mocks:$PATH"
"$ctl" profile | grep -q 'core=clash'
# Upgrade values must survive literal shell metacharacters without copying scripts.
cp rillproxy/settings.ini upgrade.ini
cat > previous.ini <<'SETTINGS'
name_clash_config='example.yaml'
run_crontab="true"
tproxy_port="12345"
wifi_ssids_list=('Home | Wi-Fi' 'A&B')
bin_path="ignored"
SETTINGS
"$shell" rillproxy/scripts/restore.settings previous.ini upgrade.ini
head -n 4 previous.ini | while IFS= read -r setting; do grep -Fqx "$setting" upgrade.ini; done
if grep -q '^bin_path=.*ignored' upgrade.ini; then exit 1; fi
# A failed or empty download must leave the last usable file alone.
sed -n '/^upfile() (/,/^)/p' rillproxy/scripts/rillproxy.tool > download.sh
"$shell" -e <<'DOWNLOAD'
. ./download.sh
curl() { while [ "$1" != "-o" ]; do shift; done; printf %s "$content" > "$2"; return "$rc"; }
echo original > asset
rc=22 content=error
if upfile asset https://example.invalid/file; then exit 1; fi
rc=0 content=
if upfile asset https://example.invalid/file; then exit 1; fi
test "$(cat asset)" = original
content=updated
upfile asset https://example.invalid/file
test "$(cat asset)" = updated && test "$(cat asset.bak)" = original
DOWNLOAD
# Check the actual service helper without launching the Android core.
sed -n '/^prepare_clash_ipv6() {/,/^}/p' rillproxy/scripts/rillproxy.service > listener.sh
"$shell" -e <<'LISTENER'
. ./listener.sh
rillproxy_run="$PWD/rillproxy/run"
rillproxy_user_group="$(id -u):$(id -g)"
network_mode=enhance
tproxy_port=9898
ipv6=true
clash_config="$PWD/source.yaml"
echo 'allow-lan: false' > "$clash_config"
prepare_clash_ipv6
grep -q "type: tproxy, listen: '::1', port: 9898, udp: true" "$clash_config"
test "$(cat source.yaml)" = "allow-lan: false"
test "$(stat -c %a "$clash_config")" = 600
clash_config="$PWD/source.yaml"
ipv6=false
prepare_clash_ipv6
test "$clash_config" = "$PWD/source.yaml"
test ! -f "$rillproxy_run/mihomo-runtime.yaml"
LISTENER
# Exercise the WebUI apply format with the real settings parser, while stopped.
python3 - "$ctl" <<'PYTHON'
import json, subprocess, sys
ctl = sys.argv[1]
def options():
    return json.loads(subprocess.check_output([ctl, 'options']))
values = options()
form = {k: v for k, v in values.items() if isinstance(v, str)}
form.update(core='clash', file='config_docs.yaml', mode='enhance', ipv6='true',
            network='false', ssids=["Home Wi-Fi", "客厅's Wi-Fi"])
def apply():
    return subprocess.run([ctl, 'apply', json.dumps(form, ensure_ascii=False).encode().hex()],
                          capture_output=True)
result = apply()
assert result.returncode == 0, result.stderr
saved = options()
assert saved['clash']['selected'] == form['file']
assert saved['ssids'] == form['ssids']
form.update(file='config.yaml', redir_port=form['tproxy_port'])
assert apply().returncode != 0
assert options() == saved
PYTHON
"$ctl" filter whitelist 10:com.example.test
"$ctl" uids
grep -qx 1010110 rillproxy/run/appuid.list
"$ctl" apps | grep -qx '+10:com.example.test'
cp /bin/sh rillproxy/bin/clash
rillproxy/bin/clash -c 'while sleep 1; do :; done' &
child=$!
# An empty on-disk cache needs repair even when Mihomo has rules in memory.
mkdir -p rillproxy/clash/ruleset
echo "$child" > rillproxy/run/rillproxy.pid
cat > rillproxy/bin/curl <<'MOCK'
#!/bin/sh
case " $* " in
  *" -X PUT "*) echo refresh >> "$TRACE" ;;
  *) echo '{"providers":{"demo":{"vehicleType":"HTTP","ruleCount":5}}}' ;;
esac
MOCK
chmod +x rillproxy/bin/curl
: > rillproxy/clash/ruleset/demo.txt
"$ctl" rules repair | grep -qx 'demo updated'
echo example.org > rillproxy/clash/ruleset/demo.txt
"$ctl" rules repair | grep -qx 'demo 5 -'
test "$(grep -cx refresh "$TRACE")" -eq 1
rm rillproxy/bin/curl rillproxy/run/rillproxy.pid
for mode in tproxy redirect mixed enhance tun; do
  "$ctl" configure clash "$mode" false false
  "$ctl" profile | grep -qx "mode=$mode"
  echo "$child" > rillproxy/run/rillproxy.pid
  "$ctl" start
  "$ctl" addresses
  before=$(wc -l < "$TRACE")
  "$ctl" addresses
  test "$before" = "$(wc -l < "$TRACE")"
  rillproxy/scripts/rillproxy.iptables disable
  rm rillproxy/run/rillproxy.pid
done
# IPv4 enhance uses REDIRECT for TCP, IPv6 cannot rely on a NAT table.
"$ctl" configure clash enhance true false
for list in whitelist blacklist; do
  if [ "$list" = blacklist ]; then "$ctl" filter blacklist; fi
  : > "$TRACE"
  echo "$child" > rillproxy/run/rillproxy.pid
  "$ctl" start
  grep -q '^ip6tables .* -A LOCAL_IP_V6 -d 2001:db8::2/64 -j ACCEPT' "$TRACE"
  grep -q '^iptables .*RILLPROXY_LOCAL .*tcp .*REDIRECT' "$TRACE"
  # Hotspot clients must reach loopback-only Mihomo without redirecting
  # the gateway's DNS to an unbound address or rewriting TCP twice.
  if grep -Eq '^iptables .*tcp -i lo .*TPROXY|^iptables .*EXTERNAL .*udp --dport 53 .*REDIRECT|^iptables .*EXTERNAL .*tcp -i wlan[+] .*REDIRECT' "$TRACE"; then exit 1; fi
  for proto in tcp udp; do
    grep -Fq "RILLPROXY_EXTERNAL -p $proto -i wlan+ -j TPROXY --on-ip 127.0.0.1 --on-port 9898" "$TRACE"
  done
  grep -q '^iptables .*RILLPROXY_LOCAL -p udp --dport 53 -j REDIRECT' "$TRACE"
  grep -q '^ip6tables .*RILLPROXY_EXTERNAL -p tcp -i lo -j TPROXY --on-ip ::1 --on-port 9898' "$TRACE"
  grep -q '^ip6tables .*RILLPROXY_EXTERNAL -p udp -i lo -j TPROXY --on-ip ::1 --on-port 9898' "$TRACE"
  if [ "$list" = whitelist ]; then
    grep -q '^ip6tables .*RILLPROXY_LOCAL -p tcp -m owner --uid-owner 1010110 -j MARK' "$TRACE"
  else
    grep -q '^ip6tables .*RILLPROXY_LOCAL -p tcp -j MARK' "$TRACE"
  fi
  rillproxy/scripts/rillproxy.iptables disable
  rm rillproxy/run/rillproxy.pid
done
# Shared profiles redirect both address families and protocols before
# local gateway exemptions. Only active downstream interfaces qualify.
export DNS_PID=$child
echo 'dns: {}' > rillproxy/run/hotspot.yaml
for mode in enhance tproxy; do
  "$ctl" configure clash "$mode" true false
  echo "$child" > rillproxy/run/rillproxy.pid
  : > "$TRACE"
  "$ctl" start
  for proto in udp tcp; do
    grep -Fq "RILLPROXY_DNS -i wlan2 -p $proto --dport 53 -j TPROXY --on-ip 127.0.0.1 --on-port 1054" "$TRACE"
    grep -Fq "RILLPROXY_DNS -i wlan2 -p $proto --dport 53 -j TPROXY --on-ip ::1 --on-port 1054" "$TRACE"
  done
  test "$(grep -c ' -I PREROUTING .* --dport 53 -j RILLPROXY_DNS' "$TRACE")" -eq 4
  test "$(grep -c ' -A RILLPROXY_DNS ' "$TRACE")" -eq 4
  for family in 4 6; do
    grep -Fq "ip -$family route add default dev rpudp0 table 2025" "$TRACE"
    grep -Fq "ip -$family rule add pref 103 fwmark 0x52000000/0xff000000 unreachable" "$TRACE"
  done
  test "$(grep -c ' -A RILLPROXY_UDP -i wlan2 -p udp -j MARK ' "$TRACE")" -eq 2
  test -s mock-filter
  "$ctl" addresses
  test "$(grep -c '^tc filter add ' "$TRACE")" -eq 1
  # Android can recreate the interface with the same IP addresses.
  rm mock-filter
  "$ctl" addresses
  test "$(grep -c '^tc filter add ' "$TRACE")" -eq 2
  # If another IPv6 classifier appears it must never be shadowed.
  echo "filter protocol ipv6 pref 8 bpf chain 0" > foreign-filter
  "$ctl" addresses
  test ! -f mock-filter
  test -s foreign-filter
  rm foreign-filter
  "$ctl" addresses
  test -s mock-filter
  rillproxy/scripts/rillproxy.iptables disable
  test ! -f mock-filter
  test ! -e rillproxy/run/udp-tun-4
  test ! -e rillproxy/run/udp-tun-6
  grep -q ' -X RILLPROXY_UDP' "$TRACE"
  grep -q ' -X RILLPROXY_DNS' "$TRACE"
  rm rillproxy/run/rillproxy.pid
done
echo "$child" > rillproxy/run/rillproxy.pid
: > "$TRACE"
NO_UDP_TUN=true "$ctl" start
if grep -q ' -N RILLPROXY_UDP' "$TRACE"; then exit 1; fi
grep -Fq 'RILLPROXY_EXTERNAL -p udp -i wlan+ -j TPROXY' "$TRACE"
if NO_DNS=true "$ctl" start; then exit 1; fi
rm rillproxy/run/rillproxy.pid rillproxy/run/hotspot.yaml
"$ctl" configure clash tproxy true false
echo "$child" > rillproxy/run/rillproxy.pid
if FAIL_RULE=true "$ctl" start; then exit 1; fi
"$ctl" terminate
child=
echo "RillProxy smoke tests passed"
