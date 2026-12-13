use super::*;
use serde_json::{Value, json};
use std::io::Write;
use std::process::Stdio;

fn component(name: &str) -> Result<String> {
    if matches!(name, "" | "." | "..") || name.len() > 1024 {
        return Err("无效的节点名称".into());
    }
    Ok(name
        .bytes()
        .map(|c| {
            if c.is_ascii_alphanumeric() || b"_-~.".contains(&c) {
                char::from(c).to_string()
            } else {
                format!("%{c:02X}")
            }
        })
        .collect())
}

struct Client {
    curl: PathBuf,
    port: u16,
    secret: String,
}
impl Client {
    fn call(&self, method: &str, path: &str, body: Value) -> Result<Value> {
        let mut cmd = Command::new(&self.curl);
        cmd.args([
            "-q",
            "--noproxy",
            "*",
            "-gfsS",
            "--max-time",
            "12",
            "--max-filesize",
            "8388608",
            "-X",
            method,
            "-H",
            "Content-Type: application/json",
        ]);
        if !body.is_null() {
            cmd.arg("--data-raw").arg(body.to_string());
        }
        if !self.secret.is_empty() {
            cmd.args(["-H", "@-"]);
        }
        let mut child = cmd
            .arg(format!("http://127.0.0.1:{}{path}", self.port))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if !self.secret.is_empty() {
            writeln!(
                child.stdin.take().unwrap(),
                "Authorization: Bearer {}",
                self.secret
            )?;
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err("本机核心 API 请求失败，请检查服务、控制端口或密钥".into());
        }
        if output.stdout.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    }
    fn get(&self, path: &str) -> Result<Value> {
        self.call("GET", path, Value::Null)
    }
    fn dashboard(&self) -> Result<Value> {
        let proxies = self.get("/proxies")?;
        let mut groups = Vec::new();
        if let Some(map) = proxies["proxies"].as_object() {
            for (key, p) in map {
                let Some(all) = p["all"].as_array() else {
                    continue;
                };
                let nodes: Vec<_> = all
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|name| {
                        let delay = map
                            .get(name)
                            .and_then(|v| v["history"].as_array())
                            .and_then(|h| h.last())
                            .and_then(|v| v["delay"].as_u64());
                        json!({"name":name,"delay":delay})
                    })
                    .collect();
                groups.push(json!({"name":key,"now":p["now"],"kind":p["type"],"nodes":nodes}));
            }
        }
        let cfg = self.get("/configs").unwrap_or_default();
        let stats = self.get("/connections").unwrap_or_default();
        Ok(
            json!({"groups":groups,"mode":cfg["mode"],"log":cfg["log-level"],"port":cfg["mixed-port"],"up":stats["uploadTotal"],"down":stats["downloadTotal"],"connections":stats["connections"].as_array().map(Vec::len)}),
        )
    }
}

impl Controller {
    fn api_client(&self) -> Result<Client> {
        if self.pid()?.is_none() {
            return Err("请先启动代理".into());
        }
        let fields = self.fields("profile")?;
        let [core, _, _, _, _, clash, sing] = fields.as_slice() else {
            return Err("配置不完整".into());
        };
        let (file, expression) = match core.as_str() {
            "clash" => (clash, "[.[\"external-controller\"], .secret]"),
            "sing-box" => (
                sing,
                "[.experimental.clash_api.external_controller,.experimental.clash_api.secret]",
            ),
            _ => return Err("该核心未提供 Clash API".into()),
        };
        let path = self.path("bin/yq");
        let (port, secret) = if path.exists() {
            let output = Command::new(path)
                .args(["-o=json", expression, file])
                .output()?;
            let data: Value =
                serde_json::from_slice(&output.stdout).map_err(|_| "控制器配置解析失败")?;
            let port = data[0]
                .as_str()
                .and_then(|s| s.rsplit(':').next()?.parse::<u16>().ok());
            (port, data[1].as_str().unwrap_or("").to_owned())
        } else {
            (config::port(&fs::read_to_string(file)?), String::new())
        };
        if secret.contains(['\n', '\r']) {
            return Err("控制器密钥格式无效".into());
        }
        let bundled = self.path("bin/curl");
        Ok(Client {
            curl: if bundled.is_file() {
                bundled
            } else {
                "/system/bin/curl".into()
            },
            port: port.ok_or("请在配置文件中启用本地控制端口")?,
            secret,
        })
    }

    pub fn rules(&self, action: &str) -> Result<()> {
        if !matches!(action, "status" | "update" | "repair") {
            return Err("rules status|update|repair".into());
        }
        let client = self.api_client()?;
        let raw = client.get("/providers/rules")?;
        let providers = raw["providers"].as_object().ok_or("未找到规则集")?;
        let mut failures = 0;
        for (name, data) in providers {
            if data["vehicleType"] != "HTTP" {
                continue;
            }
            let count = data["ruleCount"].as_u64().unwrap_or(0);
            let encoded = component(name)?;
            let age = ["mrs", "txt"]
                .iter()
                .filter_map(|ext| {
                    let file = self.path("clash/ruleset").join(format!("{encoded}.{ext}"));
                    let meta = fs::metadata(file).ok()?;
                    if !meta.is_file() || meta.len() == 0 {
                        return None;
                    }
                    meta.modified().ok()?.elapsed().ok()
                })
                .min();
            let stale = needs_refresh(count, age);
            if action == "update" || (action == "repair" && stale) {
                let path = format!("/providers/rules/{encoded}");
                if client
                    .call("PUT", &path, Value::Null)
                    .and_then(|_| client.get("/providers/rules"))
                    .is_ok_and(|v| v["providers"][name]["ruleCount"].as_u64().unwrap_or(0) > 0)
                {
                    println!("{encoded} updated");
                } else {
                    failures += 1;
                    eprintln!("{encoded} refresh failed");
                }
            } else {
                println!(
                    "{} {} {}",
                    encoded,
                    count,
                    data["updatedAt"].as_str().unwrap_or("-")
                );
            }
        }
        if failures > 0 {
            return Err(format!("{failures} 个规则集更新失败").into());
        }
        Ok(())
    }

    pub fn panel(&self, input: &Value) -> Result<()> {
        let client = self.api_client()?;
        let name = input["name"].as_str().unwrap_or("");
        let result = match input["op"].as_str() {
            Some("read") => client.dashboard()?,
            Some("connections") => {
                let raw = client.get("/connections")?;
                let rows=raw["connections"].as_array().into_iter().flatten().take(500).map(|v|{
          let meta=&v["metadata"];
          let host=meta["host"].as_str().filter(|s|!s.is_empty()).or_else(||meta["destinationIP"].as_str());
          json!({"id":v["id"],"host":host,"port":meta["destinationPort"],"rule":v["rule"],"chain":v["chains"],"up":v["upload"],"down":v["download"]})
       }).collect::<Vec<_>>();
                json!(rows)
            }
            Some("close") => client.call(
                "DELETE",
                &format!("/connections/{}", component(name)?),
                Value::Null,
            )?,
            Some("rules") => {
                let raw = client.get("/rules")?;
                let search = name.to_lowercase();
                let rows: Vec<_> = raw["rules"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| {
                        ["type", "payload", "proxy"].iter().any(|k| {
                            v[*k]
                                .as_str()
                                .is_some_and(|s| s.to_lowercase().contains(&search))
                        })
                    })
                    .take(200)
                    .collect();
                json!(rows)
            }
            Some("sources") => {
                let mut rows = Vec::new();
                for kind in ["proxies", "rules"] {
                    if let Ok(raw) = client.get(&format!("/providers/{kind}"))
                        && let Some(map) = raw["providers"].as_object()
                    {
                        for (key, v) in map {
                            if v["vehicleType"] == "Compatible" {
                                continue;
                            }
                            rows.push(json!({"kind":kind,"name":key,"updated":v["updatedAt"],"count":v["proxies"].as_array().map(Vec::len).or_else(||v["ruleCount"].as_u64().map(|n|n as usize))}));
                        }
                    }
                }
                json!(rows)
            }
            Some("update") => {
                let kind = input["kind"]
                    .as_str()
                    .filter(|k| matches!(*k, "proxies" | "rules"))
                    .ok_or("无效类型")?;
                client.call(
                    "PUT",
                    &format!("/providers/{kind}/{}", component(name)?),
                    Value::Null,
                )?
            }
            Some("select") => {
                let node = input["node"].as_str().ok_or("缺少节点")?;
                client.call(
                    "PUT",
                    &format!("/proxies/{}", component(name)?),
                    json!({"name":node}),
                )?;
                json!({"ok":true})
            }
            Some("delay") => client.get(&format!(
                "/proxies/{}/delay?timeout=5000&url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204",
                component(name)?
            ))?,
            Some("mode") if matches!(name, "rule" | "global" | "direct") => {
                client.call("PATCH", "/configs", json!({"mode":name}))?
            }
            Some("log") if matches!(name, "silent" | "error" | "warning" | "info" | "debug") => {
                client.call("PATCH", "/configs", json!({"log-level":name}))?
            }
            _ => return Err("不支持的核心操作".into()),
        };
        println!("{result}");
        Ok(())
    }
}
#[test]
fn encoded_names() {
    assert_eq!(component("A /?#").unwrap(), "A%20%2F%3F%23");
    assert!(component("..").is_err());
}

fn needs_refresh(count: u64, age: Option<Duration>) -> bool {
    count == 0 || age.is_none_or(|d| d >= Duration::from_secs(36 * 3600))
}

#[test]
fn stale_cache() {
    assert!(needs_refresh(1, None));
    assert!(needs_refresh(0, Some(Duration::ZERO)));
    assert!(!needs_refresh(2, Some(Duration::from_secs(86400))));
    assert!(needs_refresh(2, Some(Duration::from_secs(36 * 3600))));
}
