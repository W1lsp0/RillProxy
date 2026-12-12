use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const CORES: [(&str, &str); 5] = [
    ("clash", "name_clash_config"),
    ("sing-box", "name_sing_config"),
    ("xray", "name_xray_config"),
    ("v2fly", "name_v2fly_config"),
    ("hysteria", "name_hysteria_config"),
];
const KEYS: [&str; 11] = [
    "tproxy_port",
    "redir_port",
    "use_module_on_wifi",
    "use_module_on_wifi_disconnect",
    "use_ssid_matching",
    "use_wifi_list_mode",
    "inotify_log_enabled",
    "run_crontab",
    "update_geo",
    "update_subscription",
    "interva_update",
];

pub fn payload(args: &[String]) -> Result<Value> {
    let text = args.get(1).ok_or("缺少请求参数")?;
    if text.len() > 64000 || !text.is_ascii() || text.len() % 2 != 0 {
        return Err("参数编码错误".into());
    }
    let bytes = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn quoted(v: &str) -> Result<String> {
    if v.chars().any(char::is_control) {
        return Err("设置中包含控制字符".into());
    }
    Ok(format!("'{}'", v.replace('\'', "'\\''")))
}

fn change(text: &str, items: &BTreeMap<&str, String>) -> Result<String> {
    let mut found = std::collections::HashSet::new();
    let mut result = String::new();
    for line in text.split_inclusive('\n') {
        if let Some((key, _)) = line.split_once('=')
            && let Some(next) = items.get(key)
        {
            if !found.insert(key) {
                return Err(format!("重复配置项 {key}").into());
            }
            result.push_str(&format!("{key}={next}\n"));
        } else {
            result.push_str(line);
        }
    }
    if found.len() != items.len() {
        return Err("配置项缺失，请检查 settings.ini".into());
    }
    Ok(result)
}

impl Controller {
    fn files(&self, core: &str) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for e in fs::read_dir(self.path(core))? {
            let e = e?;
            if !e.file_type()?.is_file() {
                continue;
            }
            let Ok(name) = e.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || name.chars().any(char::is_control) {
                continue;
            }
            let ext = name.rsplit('.').next().unwrap_or("");
            if match core {
                "clash" | "hysteria" => matches!(ext, "yaml" | "yml"),
                _ => ext == "json",
            } {
                names.push(name)
            }
        }
        names.sort();
        Ok(names)
    }
    pub fn options(&self) -> Result<()> {
        let fields = self.fields("options")?;
        if fields.len() < 16 {
            return Err("设置不完整".into());
        }
        let mut result =
            json!({"ssids":fields[16..].iter().filter(|s|!s.is_empty()).collect::<Vec<_>>()});
        for (i, (core, _)) in CORES.iter().enumerate() {
            result[*core] = json!({"files":self.files(core)?,"selected":fields[i]});
        }
        for (key, value) in KEYS.iter().zip(&fields[5..]) {
            result[*key] = json!(value);
        }
        println!("{result}");
        Ok(())
    }

    pub fn apply(&self, params: &Value) -> Result<()> {
        let get = |key: &str| {
            params[key]
                .as_str()
                .ok_or_else(|| format!("缺少参数 {key}"))
        };
        let core = get("core")?;
        let (_, key) = CORES.iter().find(|(k, _)| *k == core).ok_or("无效核心")?;
        let file = get("file")?;
        if !self.files(core)?.iter().any(|name| name == file) {
            return Err("配置文件不存在".into());
        }
        let original = fs::read_to_string(self.path("settings.ini"))?;
        let base = config::edit(
            &original,
            &[
                core.into(),
                get("mode")?.into(),
                get("ipv6")?.into(),
                get("network")?.into(),
            ],
        )?;
        let mut edits = BTreeMap::from([(*key, quoted(file)?)]);
        for key in KEYS {
            let value = get(key)?;
            let valid = match key {
                "tproxy_port" | "redir_port" => value.parse::<u16>().is_ok_and(|p| p > 0),
                "use_wifi_list_mode" => matches!(value, "blacklist" | "whitelist"),
                "interva_update" => {
                    value.split_whitespace().count() == 5
                        && value
                            .bytes()
                            .all(|b| b.is_ascii_digit() || b" ,*/-".contains(&b))
                }
                _ => value.parse::<bool>().is_ok(),
            };
            if !valid {
                return Err(format!("无效设置 {key}").into());
            }
            edits.insert(key, format!("\"{value}\""));
        }
        if get("tproxy_port")?.parse::<u16>()? == get("redir_port")?.parse::<u16>()? {
            return Err("两个端口不能相同".into());
        }
        let ssids = params["ssids"]
            .as_array()
            .ok_or("缺少 Wi-Fi 名单")?
            .iter()
            .map(|v| quoted(v.as_str().ok_or("无效 SSID")?))
            .collect::<Result<Vec<_>>>()?;
        edits.insert("wifi_ssids_list", format!("({})", ssids.join(" ")));
        let next = change(&base, &edits)?;
        let live = self.pid()?.is_some();
        if !live && self.path("run/rillproxy.pid").exists() {
            return Err("请先清理异常退出的服务".into());
        }
        if live {
            self.stop()?
        }
        let selected = self.path(core).join(file);
        let backup = self.path("run/selected-config.bak");
        if let Err(err) = fs::copy(&selected, &backup)
            .map_err(Into::into)
            .and_then(|_| self.save("settings.ini", &next))
        {
            if live {
                self.start()?
            }
            return Err(err);
        }
        if live && let Err(err) = self.start() {
            self.stop()?;
            fs::copy(backup, selected)?;
            fs::rename(self.path("settings.ini.bak"), self.path("settings.ini"))?;
            self.start()
                .map_err(|e| format!("已恢复设置，服务重启失败 {e}"))?;
            return Err(format!("切换失败，已恢复原配置 {err}").into());
        }
        Ok(())
    }
}

#[test]
fn literal_values() {
    assert_eq!(quoted("A'$(id)").unwrap(), "'A'\\''$(id)'");
    assert!(quoted("a\nb").is_err());
    assert!(payload(&["panel".into(), "zz".into()]).is_err());
    assert_eq!(
        payload(&["panel".into(), "7b7d".into()]).unwrap(),
        json!({})
    );
}
