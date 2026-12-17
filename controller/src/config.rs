use super::*;
use std::{io::Write, os::unix::fs::OpenOptionsExt};

fn valid(core: &str, mode: &str) -> bool {
    match core {
        "clash" | "sing-box" => matches!(mode, "tproxy" | "redirect" | "enhance" | "mixed" | "tun"),
        "xray" | "v2fly" => mode == "tproxy",
        "hysteria" => matches!(mode, "redirect" | "enhance" | "tproxy"),
        _ => false,
    }
}

pub fn edit(text: &str, args: &[String]) -> Result<String> {
    let [core, mode, v6, network] = args else {
        return Err("Expected four settings".into());
    };
    if !valid(core, mode) || v6.parse::<bool>().is_err() || network.parse::<bool>().is_err() {
        return Err("Invalid core, mode or switch".into());
    }
    let keys = [
        "bin_name",
        "network_mode",
        "ipv6",
        "enable_network_service_control",
    ];
    let mut seen = [false; 4];
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if let Some((key, value)) = line.split_once('=')
            && let Some(i) = keys.iter().position(|&k| k == key)
        {
            if seen[i] {
                return Err("Duplicate setting".into());
            }
            seen[i] = true;
            let suffix = value.find([' ', '\t', '\n']).unwrap_or(value.len());
            out.push_str(&format!("{key}=\"{}\"{}", args[i], &value[suffix..]));
        } else {
            out.push_str(line)
        }
    }
    if seen.contains(&false) {
        return Err("Missing setting".into());
    }
    Ok(out)
}

pub fn port(text: &str) -> Option<u16> {
    text.lines().find_map(|line| {
        let (key, val) = line.trim().split_once(':')?;
        if !matches!(
            key.trim().trim_matches('"'),
            "external-controller" | "external_controller"
        ) {
            return None;
        }
        val.split(['#', ','])
            .next()?
            .rsplit(':')
            .next()?
            .trim()
            .trim_matches(['"', '\''])
            .parse()
            .ok()
    })
}

impl Controller {
    pub fn fields(&self, group: &str) -> Result<Vec<String>> {
        let output = Command::new(self.path("scripts/ctr.utils"))
            .arg(group)
            .output()?;
        if !output.status.success() {
            return Err("Cannot load settings.ini".into());
        }
        Ok(String::from_utf8(output.stdout)?
            .split_terminator('\0')
            .map(str::to_owned)
            .collect())
    }
    pub fn profile(&self) -> Result<()> {
        let fields = self.fields("profile")?;
        let [core, mode, v6, network, filter, clash, sing] = fields.as_slice() else {
            return Err("Invalid profile".into());
        };
        if !valid(core, mode) {
            return Err("Unsupported network mode".into());
        }
        let dashboard = match core.as_str() {
            "clash" => Some(clash),
            "sing-box" => Some(sing),
            _ => None,
        }
        .and_then(|path| fs::read_to_string(path).ok());
        let selected_file = match core.as_str() {
            "clash" => Some(clash),
            "sing-box" => Some(sing),
            _ => None,
        }
        .and_then(|path| std::path::Path::new(path).file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("");
        let dashboard_port = dashboard.as_deref().and_then(port);
        let pid = self.pid()?;
        let rss = pid
            .and_then(|id| fs::read_to_string(format!("/proc/{id}/status")).ok())
            .and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("VmRSS:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                })
            });
        println!("core={core}\nmode={mode}\nipv6={v6}\nnetwork={network}\nfilter={filter}\nfile={selected_file}");
        println!(
            "pid={}\nrss={}\nport={}\nstale={}",
            pid.unwrap_or(0),
            rss.unwrap_or(0),
            dashboard_port.unwrap_or(0),
            pid.is_none() && self.path("run/rillproxy.pid").exists()
        );
        Ok(())
    }
    pub fn configure(&self, args: &[String]) -> Result<()> {
        if self.path("run/rillproxy.pid").exists() {
            return Err("Stop RillProxy before editing settings".into());
        }
        let path = self.path("settings.ini");
        let text = fs::read_to_string(&path)?;
        let next = edit(&text, args)?;
        self.save("settings.ini", &next)
    }
    pub fn save(&self, name: &str, next: &str) -> Result<()> {
        let path = self.path(name);
        let tmp = self.path(&format!(".settings.{}", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            file.write_all(next.as_bytes())?;
            file.sync_all()?;
            if name == "settings.ini"
                && !Command::new("/system/bin/sh")
                    .arg("-n")
                    .arg(&tmp)
                    .status()?
                    .success()
            {
                return Err("Invalid settings syntax".into());
            }
            let backup = self.path(&format!("{name}.bak"));
            let staging = self.path(".settings.backup");
            if staging.exists() {
                fs::remove_file(&staging)?
            }
            fs::hard_link(&path, &staging)?;
            fs::rename(staging, backup)?;
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_profile() {
        let original = include_str!("../../rillproxy/settings.ini");
        let args = ["sing-box", "mixed", "false", "true"].map(String::from);
        let output = edit(original, &args).unwrap();
        assert!(output.contains("network_mode=\"mixed\""));
        assert_eq!(
            original
                .lines()
                .zip(output.lines())
                .filter(|(a, b)| a != b)
                .count(),
            4
        );
        assert!(edit(&format!("bin_name=x\n{original}"), &args).is_err());
        assert!(
            edit(
                original,
                &["xray", "tun", "true", "false"].map(String::from)
            )
            .is_err()
        );
        assert!(
            edit(
                original,
                &["clash", "tproxy", "$(id)", "true"].map(String::from)
            )
            .is_err()
        );
    }
    #[test]
    fn dashboard() {
        assert_eq!(
            port("# external-controller: :42\nexternal-controller: 0.0.0.0:9090 # port"),
            Some(9090)
        );
        assert_eq!(
            port("  \"external_controller\": \"127.0.0.1:9091\","),
            Some(9091)
        );
    }
}
