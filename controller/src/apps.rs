use super::*;
use std::collections::BTreeSet;

fn package(name: &str) -> bool {
    let name = if let Some((user, name)) = name.split_once(':') {
        if user.parse::<u16>().is_err() {
            return false;
        }
        name
    } else {
        name
    };
    name.contains('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_'))
}

impl Controller {
    pub fn apps(&self) -> Result<()> {
        let raw = fs::read_to_string(self.path("package.list.cfg"))?;
        for line in raw.lines() {
            if let Some(name) = line
                .split('#')
                .next()
                .and_then(|s| s.split_whitespace().next())
                && package(name)
            {
                println!("+{name}")
            }
        }
        for line in fs::read_to_string("/data/system/packages.list")?.lines() {
            if let Some(name) = line.split_whitespace().next()
                && package(name)
            {
                println!("{name}")
            }
        }
        Ok(())
    }
    pub fn filter(&self, args: &[String]) -> Result<()> {
        let live = self.pid()?.is_some();
        if !live && self.path("run/rillproxy.pid").exists() {
            return Err("Stop RillProxy before editing filters".into());
        }
        let Some((mode, names)) = args.split_first() else {
            return Err("Missing filter mode".into());
        };
        if !matches!(mode.as_str(), "blacklist" | "whitelist")
            || names.iter().any(|s| !package(s))
            || (names.is_empty() && mode == "whitelist")
        {
            return Err("Invalid application filter".into());
        }
        let mut data = format!("mode:{mode}\n");
        for name in names.iter().collect::<BTreeSet<_>>() {
            data.push_str(name);
            data.push('\n');
        }
        if live {
            self.stop()?;
        }
        if let Err(e) = self.save("package.list.cfg", &data) {
            if live {
                self.start()?;
            }
            return Err(e);
        }
        if live && let Err(e) = self.start() {
            self.stop()?;
            fs::rename(
                self.path("package.list.cfg.bak"),
                self.path("package.list.cfg"),
            )?;
            self.start()?;
            return Err(format!("已回滚应用名单 {e}").into());
        }
        Ok(())
    }
}

#[test]
fn package_names() {
    assert!(package("999:com.example.test"));
    for bad in ["x:com.test", "com.test;id", "a.b\nx", "a.$(id)", ""] {
        assert!(!package(bad))
    }
}
