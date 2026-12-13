mod addresses;
mod apps;
mod config;
mod network;
mod panel;
mod preferences;
#[cfg(test)]
mod tests;
mod tether;

use std::{
    env,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    thread::sleep,
    time::Duration,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Controller {
    root: PathBuf,
}

impl Controller {
    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
    fn run(&self, script: &str, arg: &str) -> Result<()> {
        let status = Command::new(self.path("scripts").join(script))
            .arg(arg)
            .status()?;
        if !status.success() {
            return Err(format!("{script} {arg} failed ({status})").into());
        }
        Ok(())
    }

    fn pid(&self) -> Result<Option<u32>> {
        let raw = match fs::read_to_string(self.path("run/rillproxy.pid")) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Ok(pid) = raw.trim().parse::<u32>() else {
            return Ok(None);
        };
        if pid < 2 {
            return Ok(None);
        }
        let exe = match fs::read_link(format!("/proc/{pid}/exe")) {
            Ok(p) => p,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let Ok(rel) = exe.strip_prefix(self.path("bin")) else {
            return Ok(None);
        };
        let name = rel.to_str().unwrap_or_default();
        let name = name.strip_suffix(" (deleted)").unwrap_or(name);
        Ok(matches!(
            name,
            "clash"
                | "xclash/mihomo"
                | "xclash/premium"
                | "sing-box"
                | "v2fly"
                | "xray"
                | "hysteria"
        )
        .then_some(pid))
    }

    fn terminate(&self) -> Result<()> {
        if let Some(pid) = self.pid()? {
            for attempt in 0..=30 {
                if self.pid()? != Some(pid) {
                    break;
                }
                match attempt {
                    0 | 20 => {
                        Command::new("kill")
                            .args([
                                if attempt == 0 { "-TERM" } else { "-KILL" },
                                &pid.to_string(),
                            ])
                            .status()?;
                    }
                    30 => return Err(format!("Cannot stop RillProxy PID {pid}").into()),
                    _ => (),
                }
                sleep(Duration::from_millis(100));
            }
        }
        let file = self.path("run/rillproxy.pid");
        if file.exists() {
            fs::remove_file(file)?
        }
        Ok(())
    }

    fn stop(&self) -> Result<()> {
        self.run("rillproxy.iptables", "disable")?;
        self.run("rillproxy.service", "stop")
    }

    fn start(&self) -> Result<()> {
        let started = self.pid()?.is_none();
        if started {
            if self.path("run/rillproxy.pid").exists() {
                self.stop()?;
            }
            self.run("rillproxy.service", "start")?;
        }
        if self.pid()?.is_none() {
            return Err("Core did not start".into());
        }
        // Enabling rules recreates empty local-address chains. Populate them
        // even if no subsequent network change fires the address watcher.
        if let Err(err) = self
            .run("rillproxy.iptables", "enable")
            .and_then(|_| self.refresh_addresses())
        {
            self.run("rillproxy.iptables", "disable")?;
            if started {
                self.run("rillproxy.service", "stop")?;
            }
            return Err(err);
        }
        Ok(())
    }

    fn lock(&self) -> Result<File> {
        let lock = File::create(self.path("run/control.lock"))?;
        for _ in 0..100 {
            match lock.try_lock() {
                Ok(()) => return Ok(lock),
                Err(fs::TryLockError::WouldBlock) => sleep(Duration::from_millis(200)),
                Err(e) => return Err(e.into()),
            }
        }
        Err("RillProxy busy".into())
    }

    fn hotspot(&self, args: &[String]) -> Result<()> {
        let [action] = args else {
            return Err("缺少热点操作".into());
        };
        if !matches!(action.as_str(), "status" | "on" | "off") {
            return Err("无效的热点操作".into());
        }
        let result = Command::new("/system/bin/app_process")
            .env("CLASSPATH", self.path("hotspot.dex"))
            .args(["/system/bin", "Hotspot", action])
            .output()?;
        let state = std::str::from_utf8(&result.stdout)?.trim();
        if !result.status.success() || !matches!(state, "on" | "off" | "changing") {
            return Err("热点操作失败，请检查系统热点设置和网络共享权限".into());
        }
        println!("{state}");
        Ok(())
    }

    fn dispatch(&self, args: &[String]) -> Result<()> {
        let cmd = args.first().map(String::as_str).unwrap_or_default();
        fs::create_dir_all(self.path("run"))?;
        // Internal helpers are also called by the child scripts while the parent holds the lock.
        match cmd {
            "pid" => {
                println!("{}", self.pid()?.ok_or("RillProxy is stopped")?);
                return Ok(());
            }
            "restore-tether" => return self.sync_tether(&Default::default()),
            "terminate" => return self.terminate(),
            "uids" => return self.write_uids(Path::new("/data/system/packages.list")),
            "apps" => return self.apps(),
            "profile" => return self.profile(),
            "hotspot" => return self.hotspot(&args[1..]),
            "options" => return self.options(),
            "rules" => return self.rules(args.get(1).map(String::as_str).unwrap_or("status")),
            "panel" => return self.panel(&preferences::payload(args)?),
            _ => (),
        }
        let _guard = self.lock()?;
        match cmd {
            "start" => self.start(),
            "stop" => self.stop(),
            "restart" => {
                self.stop()?;
                self.start()
            }
            "toggle" => {
                if self.pid()?.is_some() {
                    self.stop()
                } else {
                    self.start()
                }
            }
            "filter" => self.filter(&args[1..]),
            "configure" => self.configure(&args[1..]),
            "apply" => self.apply(&preferences::payload(args)?),
            "addresses" => self.refresh_addresses(),
            "boot" | "network" => self.network(cmd == "boot"),
            _ => Err("Unknown RillProxy command".into()),
        }
    }
}

fn main() -> ExitCode {
    let controller = Controller {
        root: "/data/adb/rillproxy".into(),
    };
    match controller.dispatch(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("RillProxy: {e}");
            ExitCode::FAILURE
        }
    }
}
