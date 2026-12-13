// Android's tether_upstream6 can forward established packets before TPROXY
// even though the initial TCP handshake went to Mihomo. A class-only match
// returns the packet to the kernel stack without modifying the system filter.
use super::*;
use std::collections::BTreeSet;

const RULE: &[&str] = &[
    "protocol", "ipv6", "pref", "1", "handle", "0x5250", "matchall",
];

fn ours(line: &str) -> bool {
    line.starts_with("filter protocol ipv6 pref 1 matchall ")
        && line
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(4)
            .any(|v| v == ["handle", "0x5250", "flowid", "1:5250"])
}

// Never shadow an unrelated IPv6 classifier, including other BPF programs.
fn android_offload(filters: &str, installed: bool) -> bool {
    let mut found = false;
    for line in filters
        .lines()
        .filter(|l| l.starts_with("filter protocol "))
    {
        if line.starts_with("filter protocol ip ") || line.starts_with("filter protocol arp ") {
            continue;
        }
        if installed
            && (ours(line) || line.trim_end() == "filter protocol ipv6 pref 1 matchall chain 0")
        {
            continue;
        }
        if !line.starts_with("filter protocol ipv6 pref 2 bpf ") {
            return false;
        }
        if line.contains(" handle ") {
            if !line.contains("tether_upstream6_") || !line.contains(" direct-action") {
                return false;
            }
            found = true;
        }
    }
    found
}

fn tc(dev: &str, op: &str, args: &[&str]) -> Result<String> {
    let result = Command::new("tc")
        .args(["filter", op, "dev", dev, "ingress"])
        .args(args)
        .output()?;
    if !result.status.success() {
        return Err(format!("tc {op} {dev}: {}", String::from_utf8_lossy(&result.stderr)).into());
    }
    Ok(String::from_utf8(result.stdout)?)
}

impl Controller {
    pub fn sync_tether(&self, active: &BTreeSet<String>) -> Result<()> {
        let state = self.path("run/tether-v6");
        if !state.exists() && active.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(&state)?;
        let mut devices = active.clone();
        for entry in fs::read_dir(&state)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                devices.insert(
                    entry
                        .file_name()
                        .into_string()
                        .map_err(|_| "Invalid interface")?,
                );
            }
        }
        for dev in devices {
            if let Err(e) = sync_one(&dev, &state.join(&dev), active.contains(&dev)) {
                // Unsupported tc versions must not take down the proxy or DNS.
                eprintln!("RillProxy IPv6 tethering {dev}: {e}");
                fs::write(self.path("run/tether-error.log"), format!("{dev}: {e}\n"))?;
            }
        }
        Ok(())
    }
}

fn sync_one(dev: &str, state: &Path, active: bool) -> Result<()> {
    let index = match fs::read_to_string(format!("/sys/class/net/{dev}/ifindex")) {
        Ok(index) => index,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if state.exists() {
                fs::remove_file(state)?;
            }
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let filters = tc(dev, "show", &[])?;
    if state.exists() {
        if fs::read_to_string(state)? == index && filters.lines().any(ours) {
            if active && android_offload(&filters, true) {
                return Ok(());
            }
            tc(dev, "del", RULE)?;
        }
        fs::remove_file(state)?;
    }
    if active && android_offload(&filters, false) {
        // Record ownership only after exclusive add. Never replace a filter.
        tc(dev, "add", &[RULE, &["classid", "1:5250"]].concat())?;
        if let Err(e) = fs::write(state, index) {
            tc(dev, "del", RULE)?;
            return Err(e.into());
        }
    }
    Ok(())
}

#[test]
fn only_android_upstream_on_free_priority() {
    let system = "filter protocol ipv6 pref 2 bpf chain 0\nfilter protocol ipv6 pref 2 bpf chain 0 handle 0x1 prog_offload_schedcls_tether_upstream6_ether:[*fsobj] direct-action not_in_hw\nfilter protocol ip pref 3 bpf chain 0";
    assert!(android_offload(system, false));
    assert!(!android_offload("", false));
    assert!(!android_offload(
        &system.replace("upstream6", "downstream6"),
        false
    ));
    let rule = "filter protocol ipv6 pref 1 matchall chain 0 handle 0x5250 flowid 1:5250 ";
    assert!(ours(rule));
    assert!(!ours(&rule.replace("1:5250", "1:5251")));
    let live = format!("filter protocol ipv6 pref 1 matchall chain 0 \n{rule}\n{system}");
    assert!(!android_offload(&live, false));
    assert!(android_offload(&live, true));
    assert!(!android_offload(rule, true));
    assert!(!android_offload(
        &format!("{live}\nfilter protocol all pref 4 bpf chain 0"),
        true
    ));
}
