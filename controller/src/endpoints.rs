//! Local file rule provider for tethered clients running a second proxy.
//! The device owns both the input profiles and the generated addresses.
use super::*;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, ToSocketAddrs},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

const RULES: &str = "clash/ruleset/rillproxy-endpoints.txt";
const CACHE: &str = "run/endpoint-dns.json";
const RETAIN: u64 = 900;
type Ports = BTreeSet<u16>;
type Targets = BTreeMap<String, Ports>;
type Cache = BTreeMap<String, BTreeMap<IpAddr, u64>>;
type Files = BTreeMap<PathBuf, (u64, u64, i64, i64)>;

fn valid_ip(ip: IpAddr) -> bool {
    let ip = ip.to_canonical();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || matches!(ip, IpAddr::V4(v4) if v4.is_broadcast() || v4.is_link_local())
        || matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local()))
}

// Hosts are embedded in classical rules. Never accept patterns, CIDRs or
// syntax from a subscription as a rule, or copy unrelated hosts or TLS SNI.
fn address(text: &str) -> Option<String> {
    let raw = text.trim();
    let text = raw
        .strip_prefix('[')
        .and_then(|x| x.strip_suffix(']'))
        .unwrap_or(raw);
    if let Ok(ip) = text.parse::<IpAddr>() {
        return valid_ip(ip).then(|| ip.to_canonical().to_string());
    }
    let name = raw.strip_suffix('.').unwrap_or(raw);
    if name.len() > 253
        || !name.contains('.')
        || !name.bytes().any(|c| c.is_ascii_alphabetic())
        || name.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    {
        return None;
    }
    Some(name.to_ascii_lowercase())
}

fn add_nodes(targets: &mut Targets, profile: &Value, hosts: &Value) {
    let mut aliases: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, value) in hosts.as_object().into_iter().flatten() {
        let Some(key) = address(name) else { continue };
        let values = value
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(value));
        aliases.insert(
            key,
            values.iter().filter_map(|v| address(v.as_str()?)).collect(),
        );
    }
    for node in profile["nodes"].as_array().into_iter().flatten() {
        let Some(host) = node["s"].as_str().and_then(address) else {
            continue;
        };
        let port = match &node["p"] {
            Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
            Value::String(s) => s.parse::<u16>().ok(),
            _ => None,
        };
        let Some(port) = port.filter(|&p| p > 0) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        let mut queue = vec![host];
        while let Some(host) = queue.pop() {
            if !seen.insert(host.clone()) {
                continue;
            }
            if let Some(next) = aliases.get(&host) {
                queue.extend(next.iter().cloned());
            }
            targets.entry(host).or_default().insert(port);
        }
    }
}

fn profiles(dir: &Path, files: &mut Files) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.')
            || matches!(name.as_ref(), "config_docs.yaml" | "dashboard" | "ruleset")
        {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            profiles(&entry.path(), files)?;
        } else if kind.is_file() && (name.ends_with(".yaml") || name.ends_with(".yml")) {
            let m = entry.metadata()?;
            files.insert(entry.path(), (m.ino(), m.len(), m.mtime(), m.mtime_nsec()));
        }
    }
    Ok(())
}

fn read_profile(yq: &Path, file: &Path) -> Result<Value> {
    // Minimize data crossing the subprocess boundary. Never log the YAML.
    let out = Command::new(yq)
        .args([
            "-p=yaml",
            "-o=json",
            "-I=0",
            r#"{"hosts": .hosts,
            "nodes": [(.proxies[]?, .proxy-providers[]?.payload[]?) | {"s": .server, "p": .port}],
            "files": [.proxy-providers[]?.path]}"#,
        ])
        .arg(file)
        .output()?;
    if !out.status.success() {
        return Err("Invalid endpoint profile".into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

fn collect(home: &Path, yq: &Path, files: &Files) -> Result<Targets> {
    let mut parsed = BTreeMap::new();
    for file in files.keys() {
        match read_profile(yq, file) {
            Ok(profile) => {
                parsed.insert(file, profile);
            }
            Err(_) => eprintln!("Skipping unreadable YAML while collecting endpoints"),
        }
    }
    if parsed.is_empty() && !files.is_empty() {
        return Err("No readable profiles for endpoint rules".into());
    }
    let mut targets = Targets::new();
    for profile in parsed.values() {
        add_nodes(&mut targets, profile, &profile["hosts"]);
        // A provider can be stored separately from the profile defining its aliases.
        for path in profile["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let Ok(path) = home.join(path).canonicalize() else {
                continue;
            };
            if let Some(provider) = parsed.get(&path) {
                add_nodes(&mut targets, provider, &profile["hosts"]);
            }
        }
    }
    Ok(targets)
}

fn prune(cache: &mut Cache, targets: &Targets, now: u64) {
    cache.retain(|host, answers| {
        answers.retain(|ip, age| valid_ip(*ip) && *age <= now && now - *age < RETAIN);
        targets.contains_key(host) && !answers.is_empty()
    });
}

// Mihomo v1.19.35 rejects DST-PORT expressions with more than 28 ranges.
// Merge only consecutive ports, then split sparse lists into additional rules.
const MAX_RANGES: usize = 28;
fn ranges(ports: &Ports) -> Vec<String> {
    let mut ports = ports.iter().copied().peekable();
    let mut result = Vec::new();
    while let Some(first) = ports.next() {
        let mut end = first;
        while let Some(next) = ports.next_if(|p| end.checked_add(1) == Some(*p)) {
            end = next;
        }
        if end == first {
            result.push(first.to_string());
        } else {
            result.push(format!("{first}-{end}"));
        }
    }
    result
}

fn render(targets: &Targets, cache: &Cache) -> String {
    let mut merged = targets.clone();
    for (host, ips) in cache {
        if let Some(ports) = targets.get(host) {
            for ip in ips.keys() {
                merged.entry(ip.to_string()).or_default().extend(ports);
            }
        }
    }
    let mut text = String::new();
    for (host, ports) in merged {
        let addr = match host.parse::<IpAddr>() {
            Ok(IpAddr::V4(_)) => format!("IP-CIDR,{host}/32,no-resolve"),
            Ok(IpAddr::V6(_)) => format!("IP-CIDR6,{host}/128,no-resolve"),
            Err(_) => format!("DOMAIN,{host}"),
        };
        for chunk in ranges(&ports).chunks(MAX_RANGES) {
            text.push_str(&format!("AND,((DST-PORT,{}),({addr}))\n", chunk.join("/")));
        }
    }
    if text.is_empty() {
        text.push('\n');
    }
    text
}

fn replace(path: &Path, body: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == body) {
        return Ok(());
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = path.with_extension(format!("{}.{stamp}.tmp", std::process::id()));
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let res = out.write_all(body).and_then(|_| fs::rename(&tmp, path));
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn load_cache(path: &Path) -> Cache {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

// Resolve with Android's configured resolver, independently of the shared
// client DNS filter. Bound concurrent lookups and publish successful answers
// in batches so one unresponsive hostname cannot hold back the whole list.
fn resolve(targets: &Targets, cache: &mut Cache, path: &Path) -> io::Result<bool> {
    let names: Vec<_> = targets
        .keys()
        .filter(|h| h.parse::<IpAddr>().is_err())
        .collect();
    let mut complete = true;
    let mut publish_at = std::time::Instant::now() + Duration::from_secs(2);
    for batch in names.chunks(4) {
        thread::scope(|scope| -> io::Result<()> {
            let mut queries = Vec::new();
            for &host in batch {
                let task = thread::Builder::new()
                    .spawn_scoped(scope, move || (host.as_str(), 0).to_socket_addrs())?;
                queries.push((host, task));
            }
            for (host, query) in queries {
                let mut success = false;
                if let Ok(Ok(addrs)) = query.join() {
                    for addr in addrs {
                        let ip = addr.ip().to_canonical();
                        if valid_ip(ip) {
                            cache.entry(host.clone()).or_default().insert(ip, now());
                            success = true;
                        }
                    }
                }
                complete &= success;
            }
            Ok(())
        })?;
        if std::time::Instant::now() >= publish_at {
            publish_at = std::time::Instant::now() + Duration::from_secs(2);
            replace(path, render(targets, cache).as_bytes())?;
        }
    }
    Ok(complete)
}

impl Controller {
    // Called from prepare.policy before Mihomo has started. Use literal
    // endpoints and cached answers immediately, even during an offline boot.
    pub fn endpoints(&self, refresh: bool) -> Result<()> {
        let mut files = Files::new();
        profiles(&self.path("clash"), &mut files)?;
        let targets = collect(&self.path("clash"), &self.path("bin/yq"), &files)?;
        let mut cache = load_cache(&self.path(CACHE));
        fs::create_dir_all(self.path("clash/ruleset"))?;
        self.publish_endpoints(&targets, &mut cache, refresh)?;
        Ok(())
    }

    fn publish_endpoints(
        &self,
        targets: &Targets,
        cache: &mut Cache,
        refresh: bool,
    ) -> Result<bool> {
        prune(cache, targets, now());
        let path = self.path(RULES);
        replace(&path, render(targets, cache).as_bytes())?;
        let complete = !refresh || resolve(targets, cache, &path)?;
        if refresh {
            replace(&path, render(targets, cache).as_bytes())?;
        }
        replace(&self.path(CACHE), &serde_json::to_vec(cache)?)?;
        Ok(complete)
    }

    pub fn watch_endpoints(&self) -> Result<()> {
        let ctl = Controller {
            root: self.root.clone(),
        };
        thread::Builder::new()
            .name("rp-endpoints".into())
            .spawn(move || {
                let mut last = None;
                let mut next = std::time::Instant::now();
                let mut cache = load_cache(&ctl.path(CACHE));
                let mut targets = Targets::new();
                let mut tick = || -> Result<()> {
                    let mut files = Files::new();
                    profiles(&ctl.path("clash"), &mut files)?;
                    if last.as_ref() != Some(&files) {
                        targets = collect(&ctl.path("clash"), &ctl.path("bin/yq"), &files)?;
                        last = Some(files);
                    } else if std::time::Instant::now() < next {
                        return Ok(());
                    }
                    let complete = ctl.publish_endpoints(&targets, &mut cache, true)?;
                    next = std::time::Instant::now()
                        + Duration::from_secs(if complete { 120 } else { 30 });
                    Ok(())
                };
                while ctl.path("run/hotspot.yaml").is_file() {
                    if let Err(e) = tick() {
                        eprintln!("Endpoint refresh failed: {e}");
                    }
                    sleep(Duration::from_secs(30));
                }
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_exact_endpoints_and_aliases_with_ports() {
        let mut targets = Targets::new();
        let nodes = json!({"nodes": [
            {"s":"EDGE.Example.", "p":"20053"},
            {"s":"edge.example", "p":20053},
            {"s":"edge.example", "p":20054},
            {"s":"[2001:db8::3]", "p":443},
            {"s":"localhost", "p":7890},
            {"s":"127.0.0.1", "p":7890},
            {"s":"::1", "p":7890},
            {"s":"*.example.com", "p":443},
            {"s":"domain.example,PROXY", "p":443},
            {"s":"bad.example", "p":"1/65535"},
            {"s":"missing.example"},
            {"s":"bad.example", "p":65536},
            {"s":"bad.example", "p":0}
        ]});
        let hosts = json!({
            "edge.example":"alt.example",
            "alt.example":["edge.example","192.0.2.1","2001:db8::3"],
            "unused.example":"192.0.2.42"
        });
        add_nodes(&mut targets, &nodes, &hosts);
        assert_eq!(targets.len(), 4);
        let rules = render(&targets, &Cache::new());
        assert!(rules.contains("AND,((DST-PORT,20053-20054),(DOMAIN,edge.example))"));
        assert!(
            rules
                .contains("AND,((DST-PORT,443/20053-20054),(IP-CIDR6,2001:db8::3/128,no-resolve))")
        );
        assert!(rules.contains("AND,((DST-PORT,20053-20054),(IP-CIDR,192.0.2.1/32,no-resolve))"));
        assert!(!rules.contains("unused"));
    }

    #[test]
    fn long_provider_port_lists_do_not_exceed_mihomo_limit() {
        let ports: Ports = (20001..=20123).step_by(2).chain([65534, 65535]).collect();
        let targets = Targets::from([("test.example".into(), ports.clone())]);
        let text = render(&targets, &Cache::new());
        assert_eq!(text.lines().count(), 3);
        let mut parsed = Ports::new();
        for line in text.lines() {
            let value = line
                .strip_prefix("AND,((DST-PORT,")
                .unwrap()
                .split_once(')')
                .unwrap()
                .0;
            assert!(value.split('/').count() <= 28);
            for item in value.split('/') {
                let (start, end) = item.split_once('-').unwrap_or((item, item));
                parsed.extend(start.parse::<u16>().unwrap()..=end.parse::<u16>().unwrap());
            }
        }
        assert_eq!(ports, parsed);
    }

    #[test]
    fn dns_rotation_expiry_and_deleted_nodes() {
        let mut targets = Targets::from([("edge.example".into(), Ports::from([20053]))]);
        let mut cache = Cache::from([(
            "edge.example".into(),
            BTreeMap::from([
                ("192.0.2.5".parse().unwrap(), 1),
                ("192.0.2.6".parse().unwrap(), 301),
                ("2001:db8::2".parse().unwrap(), 301),
                ("127.0.0.1".parse().unwrap(), 301),
            ]),
        )]);
        prune(&mut cache, &targets, 500);
        assert_eq!(cache["edge.example"].len(), 3);
        prune(&mut cache, &targets, 901);
        let rules = render(&targets, &cache);
        assert!(!rules.contains("192.0.2.5"));
        assert!(rules.contains("192.0.2.6/32"));
        assert!(rules.contains("2001:db8::2/128"));
        targets.clear();
        prune(&mut cache, &targets, 902);
        assert!(cache.is_empty());
        assert_eq!(render(&targets, &cache), "\n");
    }
}
