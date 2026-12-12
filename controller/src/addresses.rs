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

impl Controller {
    pub fn refresh_addresses(&self) -> Result<()> {
        let Some(pid) = self.pid()? else {
            return Ok(());
        };
        let fields = self.fields("profile")?;
        let [_, mode, v6, ..] = fields.as_slice() else {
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
        let mut changes = Vec::new();
        for ipv6 in [false, true] {
            if ipv6 && (v6 != "true" || !matches!(mode.as_str(), "enhance" | "tproxy")) {
                continue;
            }
            let family = if ipv6 { "-6" } else { "-4" };
            let data = Command::new("ip").args([family, "addr", "show"]).output()?;
            if !data.status.success() {
                return Err("Cannot read interface addresses".into());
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
                    table,
                    ips.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                ));
            }
        }
        let cache = self.path("run/addresses.cache");
        if fs::read_to_string(&cache).ok().as_ref() == Some(&signature) {
            return Ok(());
        }
        if cache.exists() {
            fs::remove_file(&cache)?
        }
        for (ipv6, table, ips) in changes {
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
