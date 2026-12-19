mod addresses;
mod apps;
mod config;
mod endpoints;
mod network;
mod panel;
mod preferences;
#[cfg(test)]
mod tests;
mod tether;

use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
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

    fn serve_import(&self) -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:9091")?;
        if self.path("run/hotspot.yaml").is_file() {
            self.watch_endpoints()?;
        }
        for stream in listener.incoming() {
            if let Ok(stream) = stream {
                let _ = self.handle_import(stream);
            }
        }
        Ok(())
    }

    fn active_clash_config(&self) -> PathBuf {
        let name = fs::read_to_string(self.path("settings.ini"))
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("name_clash_config="))
                    .map(|value| value.trim().trim_matches(['"', '\'']).to_owned())
            })
            .filter(|value| {
                !value.is_empty()
                    && !value.contains('/')
                    && !value.contains('\\')
                    && value != "."
                    && value != ".."
            })
            .unwrap_or_else(|| "config.yaml".to_owned());
        self.path("clash").join(name)
    }

    fn handle_import(&self, mut stream: TcpStream) -> Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut request = Vec::with_capacity(4096);
        let mut headers_end = None;
        while request.len() < 64 * 1024 {
            let mut chunk = [0u8; 2048];
            let count = stream.read(&mut chunk)?;
            if count == 0 { break; }
            request.extend_from_slice(&chunk[..count]);
            if let Some(index) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                headers_end = Some(index + 4);
                break;
            }
        }
        let Some(headers_end) = headers_end else { return self.import_response(&mut stream, 400, "Invalid request"); };
        let header_text = String::from_utf8_lossy(&request[..headers_end]);
        let request_line = header_text.lines().next().unwrap_or_default();
        if request_line.starts_with("OPTIONS ") {
            return self.import_response(&mut stream, 204, "");
        }
        if request_line.starts_with("GET /config ") {
            let content = fs::read_to_string(self.active_clash_config())
                .map_err(|_| "Active Clash config not found")?;
            return self.import_payload_response(&mut stream, 200, "text/yaml; charset=utf-8", &content);
        }
        let is_config_write = request_line.starts_with("PUT /config ");
        if !is_config_write {
            return self.import_response(&mut stream, 404, "Not found");
        }
        let length = header_text.lines()
            .find_map(|line| line.strip_prefix("Content-Length:").or_else(|| line.strip_prefix("content-length:")))
            .and_then(|value| value.trim().parse::<usize>().ok())
            .ok_or("Missing content length")?;
        if length == 0 || length > 4 * 1024 * 1024 {
            return self.import_response(&mut stream, 413, "Invalid body size");
        }
        while request.len() - headers_end < length {
            let mut chunk = [0u8; 8192];
            let count = stream.read(&mut chunk)?;
            if count == 0 { return self.import_response(&mut stream, 400, "Incomplete body"); }
            request.extend_from_slice(&chunk[..count]);
        }
        let content = &request[headers_end..headers_end + length];
        let temporary = self.path("run/rillproxy-config.tmp");
        fs::write(&temporary, content)?;
        fs::rename(temporary, self.active_clash_config())?;
        self.import_response(&mut stream, 204, "")
    }

    fn import_response(&self, stream: &mut TcpStream, status: u16, body: &str) -> Result<()> {
        self.import_payload_response(
            stream,
            status,
            "text/plain; charset=utf-8",
            body,
        )
    }

    fn import_payload_response(
        &self,
        stream: &mut TcpStream,
        status: u16,
        content_type: &str,
        body: &str,
    ) -> Result<()> {
        let reason = match status {
            200 => "OK",
            204 => "No Content",
            400 => "Bad Request",
            404 => "Not Found",
            413 => "Payload Too Large",
            _ => "Error",
        };
        write!(
            stream,
            "HTTP/1.1 {status} {reason}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, PUT, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        stream.write_all(body.as_bytes())?;
        stream.flush()?;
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
            "serve-import" => return self.serve_import(),
            "endpoints" => return self.endpoints(args.get(1).map(String::as_str) == Some("refresh")),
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
