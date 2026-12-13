use super::*;
use std::{collections::BTreeSet, net::IpAddr};

fn addresses(text: &str, ipv6: bool) -> BTreeSet<&str> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            if parts.next()? != if ipv6 { "inet6" } else { "inet" } {
                return None;
            }
            let cidr = parts.next()?;
            let (ip, bits) = cidr.split_once('/')?;
            let addr = ip.parse::<IpAddr>().ok()?;
            if addr.is_ipv6() != ipv6
                || addr.is_loopback()
                || bits.parse::<u8>().ok()? > if ipv6 { 128 } else { 32 }
            {
                return None;
            }
            if ipv6 && (ip.starts_with("fe80") || ip.starts_with("fd00")) {
                return None;
            }
            Some(cidr)
        })
        .collect()
}

// AP and station interfaces can both be named wlan*. Only accept downstream
// interfaces installed by Android in the local_network routing table.
fn downstreams(routes: &str, config: &str) -> BTreeSet<String> {
    let allowed: Vec<_> = config
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            (cols.next()? == "allow").then(|| cols.next()).flatten()
        })
        .collect();
    routes
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            let prefix = cols.next()?;
            if !prefix.contains('/') || cols.next()? != "dev" {
                return None;
            }
            let dev = cols.next()?;
            if dev == "lo"
                || !dev
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            {
                return None;
            }
            allowed
                .iter()
                .any(|s| {
                    s.strip_suffix('+')
                        .map_or(*s == dev, |p| dev.starts_with(p))
                })
                .then(|| dev.to_owned())
        })
        .collect()
}

impl Controller {
    pub fn refresh_addresses(&self) -> Result<()> {
        let Some(pid) = self.pid()? else {
            return Ok(());
        };
        let fields = self.fields("profile")?;
        let [core, mode, v6, ..] = fields.as_slice() else {
            return Err("Missing network profile".into());
        };
        if mode == "tun" {
            return Ok(());
        }
        let wait = Command::new("getprop")
            .arg("ro.build.version.sdk")
            .output()?
            .stdout;
        let wait = String::from_utf8_lossy(&wait)
            .trim()
            .parse::<u32>()
            .unwrap_or(0)
            >= 30;
        let mut signature = format!("{pid} {mode} {v6}\n");
        let dns = core == "clash"
            && matches!(mode.as_str(), "enhance" | "tproxy")
            && self.path("run/hotspot.yaml").exists();
        let mut routes = String::new();
        let mut changes = Vec::new();
        for ipv6 in [false, true] {
            if ipv6 && (v6 != "true" || !matches!(mode.as_str(), "enhance" | "tproxy")) {
                continue;
            }
            let family = if ipv6 { "-6" } else { "-4" };
            let udp_tun = dns
                && fs::read_to_string(self.path(&format!("run/udp-tun{family}")))
                    .is_ok_and(|s| s.trim() == pid.to_string());
            signature.push_str(&format!("udp{family} {udp_tun}\n"));
            let data = Command::new("ip").args([family, "addr", "show"]).output()?;
            if !data.status.success() {
                return Err("Cannot read interface addresses".into());
            }
            if dns {
                let output = Command::new("ip")
                    .args([family, "route", "show", "table", "local_network"])
                    .output()?;
                if !output.status.success() {
                    return Err("Cannot read Android downstream routes".into());
                }
                routes.push_str(&String::from_utf8(output.stdout)?);
                routes.push('\n');
            }
            let text = String::from_utf8(data.stdout)?;
            let ips = addresses(&text, ipv6);
            signature.push_str(&format!("{family} {ips:?}\n"));
            for table in ["nat", "mangle"] {
                if table == "nat" && (ipv6 || mode == "tproxy") {
                    continue;
                }
                if table == "mangle" && !matches!(mode.as_str(), "enhance" | "tproxy") {
                    continue;
                }
                changes.push((
                    ipv6,
                    udp_tun,
                    table,
                    ips.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                ));
            }
        }
        let clients = if dns {
            let interfaces = downstreams(&routes, &fs::read_to_string(self.path("ap.list.cfg"))?);
            signature.push_str(&format!("dns {interfaces:?}\n"));
            interfaces
        } else {
            BTreeSet::new()
        };
        // Android can attach offload after routes appear, or recreate a
        // downstream with the same addresses. Check even on a cache hit.
        if v6 == "true" && dns {
            self.sync_tether(&clients)?;
        }
        let cache = self.path("run/addresses.cache");
        if fs::read_to_string(&cache).ok().as_ref() == Some(&signature) {
            return Ok(());
        }
        if cache.exists() {
            fs::remove_file(&cache)?
        }
        for (ipv6, udp_tun, table, ips) in changes {
            let (program, chain) = if ipv6 {
                ("ip6tables", "LOCAL_IP_V6")
            } else {
                ("iptables", "LOCAL_IP_V4")
            };
            let rule = |args: &[&str]| -> Result<()> {
                let mut command = Command::new(program);
                if wait {
                    command.args(["-w", "5"]);
                }
                if !command.args(["-t", table]).args(args).status()?.success() {
                    return Err(format!("Cannot update {table}/{chain}").into());
                }
                Ok(())
            };
            if dns && table == "mangle" {
                let addr = if ipv6 { "::1" } else { "127.0.0.1" };
                if udp_tun {
                    rule(&["-F", "RILLPROXY_UDP"])?;
                    for interface in &clients {
                        rule(&[
                            "-A",
                            "RILLPROXY_UDP",
                            "-i",
                            interface,
                            "-p",
                            "udp",
                            "-j",
                            "MARK",
                            "--set-xmark",
                            "0x52000000/0xff000000",
                        ])?;
                    }
                }
                rule(&["-F", "RILLPROXY_DNS"])?;
                for interface in &clients {
                    for proto in ["udp", "tcp"] {
                        rule(&[
                            "-A",
                            "RILLPROXY_DNS",
                            "-i",
                            interface,
                            "-p",
                            proto,
                            "--dport",
                            "53",
                            "-j",
                            "TPROXY",
                            "--on-ip",
                            addr,
                            "--on-port",
                            "1054",
                            "--tproxy-mark",
                            "16777216/16777216",
                        ])?;
                    }
                }
            }
            rule(&["-F", chain])?;
            for ip in ips {
                rule(&["-A", chain, "-d", &ip, "-j", "ACCEPT"])?;
            }
        }
        fs::write(cache, signature)?;
        Ok(())
    }
}

#[test]
fn unique_addresses() {
    let ip = "  inet 127.0.0.1/8\n inet 10.1.2.3/24\n inet 10.1.2.3/24\n inet6 fe80::1/64\n inet6 2001:db8::1/64\n inet bad/999";
    assert_eq!(addresses(ip, false), BTreeSet::from(["10.1.2.3/24"]));
    assert_eq!(addresses(ip, true), BTreeSet::from(["2001:db8::1/64"]));
}

#[test]
fn only_active_allowed_downstreams() {
    let routes = "192.168.1.0/24 dev wlan2 proto static\nfe80::/64 dev wlan2 proto static\n10.0.0.0/24 dev rndis0\ndefault dev wlan0\n10.1.0.0/24 dev rmnet_data0\n10.2.0.0/24 dev eth1";
    assert_eq!(
        downstreams(routes, "allow wlan+\nallow rndis0\nignore eth1"),
        BTreeSet::from(["wlan2".to_owned(), "rndis0".to_owned()])
    );
    assert!(downstreams("", "allow wlan+").is_empty());
}
