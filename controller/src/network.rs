use super::*;
use std::collections::{BTreeSet, HashMap};

fn resolve(list: &str, packages: &str) -> BTreeSet<u32> {
    let apps: HashMap<_, _> = packages
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            Some((cols.next()?, cols.next()?.parse::<u32>().ok()?))
        })
        .collect();
    list.lines()
        .filter_map(|line| {
            let entry = line.split('#').next()?.split_whitespace().next()?;
            let (user, name) = entry.split_once(':').unwrap_or(("0", entry));
            user.parse::<u32>()
                .ok()?
                .checked_mul(100_000)?
                .checked_add(*apps.get(name)?)
        })
        .collect()
}

fn should_start(fields: &[String], connected: bool, ssid: &str) -> Result<bool> {
    let [_, offline, wifi, matching, policy, _, names @ ..] = fields else {
        return Err("Missing Wi-Fi settings".into());
    };
    if !connected {
        return Ok(offline.parse()?);
    }
    if wifi != "true" || matching != "true" {
        return Ok(wifi.parse()?);
    }
    let listed = !ssid.is_empty() && names.iter().any(|n| n == ssid);
    match policy.as_str() {
        "whitelist" => Ok(listed),
        "blacklist" => Ok(!listed),
        _ => Err("Invalid Wi-Fi policy".into()),
    }
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let data = Command::new(program).args(args).output().ok()?;
    data.status
        .success()
        .then(|| String::from_utf8_lossy(&data.stdout).into_owned())
}

fn ssid() -> String {
    for (program, args, key) in [
        ("cmd", &["wifi", "status"][..], "SSID: \""),
        ("iwconfig", &["wlan0"][..], "ESSID:\""),
    ] {
        if let Some(data) = output(program, args)
            && let Some((_, rest)) = data.split_once(key)
            && let Some((name, _)) = rest.split_once('"')
            && !matches!(name, "" | "<unknown ssid>")
        {
            return name.to_owned();
        }
    }
    String::new()
}

impl Controller {
    pub fn write_uids(&self, packages: &Path) -> Result<()> {
        let list = fs::read_to_string(self.path("package.list.cfg"))?;
        let mut out = String::new();
        if list
            .lines()
            .any(|l| l.split('#').next().is_some_and(|v| v.contains('.')))
        {
            for id in resolve(&list, &fs::read_to_string(packages)?) {
                out.push_str(&format!("{id}\n"))
            }
        }
        fs::write(self.path("run/appuid.list"), out)?;
        Ok(())
    }
    pub fn network(&self, boot: bool) -> Result<()> {
        if self.path("manual").exists() || Path::new("/data/adb/modules/rillproxy/disable").exists()
        {
            return Ok(());
        }
        let fields = self.fields("network")?;
        if fields.first().is_none_or(|v| v != "true") {
            return if boot { self.start() } else { Ok(()) };
        }
        let connected =
            output("ip", &["-4", "addr", "show", "wlan0"]).is_some_and(|s| s.contains("inet "));
        let name = if connected && fields.get(3).is_some_and(|v| v == "true") {
            ssid()
        } else {
            String::new()
        };
        let desired = should_start(&fields, connected, &name)?;
        if fields[5] == "true" {
            println!("Wi-Fi connected={connected}, requested running={desired}")
        }
        if desired && self.pid()?.is_none() {
            self.start()
        } else if desired {
            // Android can recreate the hotspot interface and discard the
            // module's mangle/TProxy chains without stopping Mihomo. Reapply
            // the complete forwarding setup when the network watcher fires.
            self.run("rillproxy.iptables", "renew")
        } else if !desired && self.path("run/rillproxy.pid").exists() {
            self.stop()
        } else {
            Ok(())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn users_and_duplicates() {
        let result = resolve(
            "mode:blacklist\na.b\n0:a.b\n10:a.b # work\n999:a.b\n999999:c.d\nbad:a.b\n#skip",
            "a.b 10112 0\nc.d 10113 0",
        );
        assert_eq!(result, BTreeSet::from([10112, 1010112, 99910112]));
    }
    #[test]
    fn wifi_policy() {
        let mut fields = [
            "true",
            "true",
            "true",
            "true",
            "whitelist",
            "false",
            "My WiFi",
            "A*B",
        ]
        .map(String::from);
        assert!(should_start(&fields, false, "").unwrap());
        assert!(should_start(&fields, true, "My WiFi").unwrap());
        assert!(!should_start(&fields, true, "AxB").unwrap());
        fields[4] = "blacklist".into();
        assert!(!should_start(&fields, true, "A*B").unwrap());
        fields[2] = "false".into();
        assert!(!should_start(&fields, true, "other").unwrap());
    }
}
