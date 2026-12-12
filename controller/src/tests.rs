use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicUsize, Ordering};

static PROCESS_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
struct Sandbox(Controller, std::sync::MutexGuard<'static, ()>);
impl Sandbox {
    fn new() -> Self {
        let guard = PROCESS_TEST.lock().unwrap_or_else(|err| err.into_inner());
        static INDEX: AtomicUsize = AtomicUsize::new(0);
        let root = env::temp_dir().join(format!(
            "rillproxy-test-{}-{}",
            std::process::id(),
            INDEX.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let ctl = Controller { root };
        for name in ["bin", "scripts", "run"] {
            fs::create_dir(ctl.path(name)).unwrap()
        }
        fs::copy("/bin/sh", ctl.path("bin/clash")).unwrap();
        let s = Self(ctl, guard);
        s.script(
            "rillproxy.service",
            r#"
case "$1" in
 start) ./bin/clash -c 'while sleep 1; do :; done' </dev/null >/dev/null 2>&1 & echo $! > run/rillproxy.pid; sleep 0.08 ;;
 stop) kill "$(cat run/rillproxy.pid)" && rm run/rillproxy.pid; sleep 0.08 ;;
esac"#,
        );
        s.script("rillproxy.iptables", "exit 0");
        s
    }
    fn script(&self, name: &str, body: &str) {
        let path = self.0.path("scripts").join(name);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\ncd \"$(dirname \"$0\")/..\" || exit 1\necho \"$1\" >> calls\n{body}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fn calls(&self) -> String {
        let _guard = &self.1;
        fs::read_to_string(self.0.path("calls")).unwrap()
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = self.0.terminate();
        let _ = fs::remove_dir_all(&self.0.root);
    }
}

#[test]
fn failed_start_skips_rules() {
    let s = Sandbox::new();
    s.script("rillproxy.service", "exit 1");
    assert!(s.0.start().is_err());
    assert_eq!(s.calls(), "start\n");
}
#[test]
fn failed_rules_roll_back_new_core() {
    let s = Sandbox::new();
    s.script("rillproxy.iptables", r#"[ "$1" = disable ]"#);
    assert!(s.0.start().is_err());
    assert_eq!(s.calls(), "start\nenable\ndisable\nstop\n");
    assert_eq!(s.0.pid().unwrap(), None);
}
#[test]
fn failed_address_refresh_rolls_back_start() {
    let s = Sandbox::new();
    s.script("ctr.utils", "exit 1");
    assert!(s.0.start().is_err());
    assert_eq!(s.calls(), "start\nenable\nprofile\ndisable\nstop\n");
    assert_eq!(s.0.pid().unwrap(), None);
}
#[test]
fn repeated_start_reuses_core() {
    let s = Sandbox::new();
    s.script("ctr.utils", r#"printf 'clash\0tun\0true\0'"#);
    s.0.start().unwrap();
    let pid = s.0.pid().unwrap().unwrap();
    s.0.start().unwrap();
    assert_eq!(s.0.pid().unwrap(), Some(pid));
    s.0.stop().unwrap();
    assert_eq!(
        s.calls(),
        "start\nenable\nprofile\nenable\nprofile\ndisable\nstop\n"
    );
}
#[test]
fn foreign_pid_is_never_signalled() {
    let s = Sandbox::new();
    let other = s.0.path("clash");
    fs::copy("/bin/sh", &other).unwrap();
    let mut child = Command::new(other)
        .args(["-c", "while sleep 1; do :; done"])
        .spawn()
        .unwrap();
    fs::write(s.0.path("run/rillproxy.pid"), child.id().to_string()).unwrap();
    s.0.terminate().unwrap();
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
}
#[test]
fn stale_pids_and_lock_contention() {
    let s = Sandbox::new();
    for bad in ["", "-1", "0", "1", "foo", "99999999999"] {
        fs::write(s.0.path("run/rillproxy.pid"), bad).unwrap();
        assert!(s.0.pid().unwrap().is_none());
    }
    let first = s.0.lock().unwrap();
    let second = File::open(s.0.path("run/control.lock")).unwrap();
    assert!(matches!(
        second.try_lock(),
        Err(fs::TryLockError::WouldBlock)
    ));
    first.unlock().unwrap();
    second.try_lock().unwrap();
}
