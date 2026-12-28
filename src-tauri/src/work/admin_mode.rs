//! Admin mode: admin cleanups without the password each time. On Ubuntu the .deb
//! carries a helper that belongs to the administrator and knows only the jobs in
//! `admin`; turning the mode on lets this one person start it for them. A Mac has
//! a helper of its own (`mac`). Whether it is on is asked of the system each
//! time, never kept by Loudio.

#[cfg(target_os = "macos")]
pub mod mac;

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[cfg(not(target_os = "macos"))]
use std::{
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{anyhow, Result};
use serde::Serialize;

#[cfg(not(target_os = "macos"))]
use crate::install_flavor::{self, InstallFlavor};

#[cfg(not(target_os = "macos"))]
pub const HELPER: &str = "/usr/libexec/loudio-admin";
#[cfg(not(target_os = "macos"))]
const RULES: &str = "/etc/polkit-1/rules.d";
#[cfg(not(target_os = "macos"))]
const LOG: &str = "/var/lib/loudio/admin.log";
#[cfg(target_os = "macos")]
const LOG: &str = crate::admin_helper::log::PATH;
#[cfg(not(target_os = "macos"))]
const CLEAN: &str = "io.github.sudsarkar13.loudio.admin.clean";

/// What the system last said, for the words on cards and lists.
static IS_ON: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mode {
    pub is_on: bool,
    /// Turned on, but not working until the password is given once more: on a
    /// Mac, after its helper changed or was stopped in System Settings.
    pub needs_renewal: bool,
    /// Why it can't be turned on here.
    pub why_not: Option<String>,
    pub has_log: bool,
}

pub fn now() -> Mode {
    let why_not = why_not();
    let is_on = why_not.is_none() && is_on();
    #[cfg(target_os = "macos")]
    let needs_renewal = why_not.is_none() && !is_on && mac::is_registered();
    #[cfg(not(target_os = "macos"))]
    let needs_renewal = false;
    Mode { is_on, needs_renewal, why_not, has_log: Path::new(LOG).exists() }
}

fn why_not() -> Option<String> {
    #[cfg(target_os = "macos")]
    return mac::why_not();
    #[cfg(not(target_os = "macos"))]
    why_not_here().map(String::from)
}

#[cfg(not(target_os = "macos"))]
fn why_not_here() -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return Some("On Ubuntu and the Mac for now.");
    }
    if install_flavor::detect() != InstallFlavor::Native {
        return Some("The store version of Loudio can't have it. The one from the .deb can.");
    }
    if !Path::new(HELPER).exists() {
        return Some("It comes with the .deb, and this copy of Loudio was not installed from one.");
    }
    if ![RULES, "/usr/bin/pkexec", "/usr/bin/pkcheck"].iter().all(|path| Path::new(path).exists()) {
        return Some("It needs Ubuntu 24.04 or newer.");
    }
    None
}

/// Asks the system whether Loudio may clean without a password, now.
pub fn is_on() -> bool {
    #[cfg(target_os = "macos")]
    let is_on = mac::look() == mac::State::On;
    #[cfg(not(target_os = "macos"))]
    let is_on = Path::new(HELPER).exists()
        && Command::new("/usr/bin/pkcheck")
            .args(["--action-id", CLEAN, "--process", &std::process::id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
    IS_ON.store(is_on, Ordering::Relaxed);
    is_on
}

pub fn asks_password() -> bool {
    !IS_ON.load(Ordering::Relaxed)
}

/// Turning it on opens the system's password window. Turning it off needs none.
pub async fn turn(on: bool) -> Result<()> {
    if let Some(why) = why_not() {
        return Err(anyhow!(why));
    }
    #[cfg(target_os = "macos")]
    return mac::turn(on).await;
    #[cfg(not(target_os = "macos"))]
    turn_here(on).await
}

#[cfg(not(target_os = "macos"))]
async fn turn_here(on: bool) -> Result<()> {
    let ended = tokio::process::Command::new("/usr/bin/pkexec")
        .args([HELPER, if on { "on" } else { "off" }])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(|_| anyhow!("The system's password window could not be opened."))?;
    match ended.code() {
        Some(0) => {}
        Some(126) => return Err(anyhow!("The password window was closed, so nothing changed.")),
        Some(127) => return Err(anyhow!("The system did not give its permission, so nothing changed.")),
        _ => return Err(anyhow!("The system could not change it.")),
    }
    // The system reads its rules again a moment after they change.
    for _ in 0..20 {
        if tokio::task::spawn_blocking(is_on).await? == on {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    Err(anyhow!("The system has not taken the change yet. Look again in a moment."))
}

pub fn show_log() -> Result<()> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open").args(["-a", "Console", LOG]).spawn()?;
    #[cfg(not(target_os = "macos"))]
    Command::new("xdg-open").arg(LOG).spawn().map_err(|error| anyhow!("The log could not be opened: {error}"))?;
    Ok(())
}

/// The helper as it is shipped, with the system it works on swapped for a
/// folder and for commands that only write down what they were asked.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

    const SCRIPT: &str = include_str!("../../admin/loudio-admin");
    const POLICY: &str = include_str!("../../admin/io.github.sudsarkar13.loudio.admin.policy");

    struct Pretend {
        folder: PathBuf,
    }

    impl Pretend {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("loudio-helper-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            for inner in ["bin", "rules", "log", "crash"] {
                fs::create_dir_all(folder.join(inner)).unwrap();
            }
            let pretend = Self { folder };
            pretend.command("id", r#"case "$1" in -u) echo 0 ;; -un) echo asha ;; esac"#);
            pretend.command("apt-get", r#"case "$*" in "-s autoremove") cat "$ROOT/trial" ;; esac"#);
            pretend.command("journalctl", "");
            pretend.command("snap", r#"[ "$1" != list ] || cat "$ROOT/snaps""#);
            pretend
        }

        fn command(&self, name: &str, body: &str) {
            let root = self.folder.display();
            let path = self.folder.join("bin").join(name);
            fs::write(&path, format!("#!/bin/sh\nROOT={root}\necho \"{name} $*\" >>\"$ROOT/asked\"\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        fn run(&self, uid: &str, arguments: &[&str]) -> (Option<i32>, String) {
            let root = self.folder.to_str().unwrap();
            let script = SCRIPT
                .replace("PATH=/usr/sbin", &format!("PATH={root}/bin:/usr/sbin"))
                .replace("/etc/polkit-1/rules.d", &format!("{root}/rules"))
                .replace("/var/lib/loudio", &format!("{root}/state"))
                .replace("/var/log", &format!("{root}/log"))
                .replace("/var/crash", &format!("{root}/crash"));
            let path = self.folder.join("helper");
            fs::write(&path, script).unwrap();
            let ended = Command::new("/bin/sh").arg(&path).args(arguments).env_clear().env("PKEXEC_UID", uid).output().unwrap();
            (ended.status.code(), String::from_utf8_lossy(&ended.stdout).into_owned())
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.folder.join(name)).unwrap_or_default()
        }

        fn old_file(&self, name: &str, days: u64) -> PathBuf {
            let path = self.folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let file = fs::File::create(&path).unwrap();
            file.set_modified(std::time::SystemTime::now() - Duration::from_secs(days * 86_400 + 600)).unwrap();
            path
        }
    }

    impl Drop for Pretend {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn the_helper_does_nothing_that_is_not_on_its_list() {
        let pretend = Pretend::new("refuses");
        for asked in [
            &[][..],
            &["run", "id"],
            &["clean"],
            &["clean", "/etc/passwd"],
            &["clean", "turn_on"],
            &["clean", "packages="],
            &["clean", "packages=a;id"],
            &["clean", "packages=a\nb"],
            &["clean", "logs=/home"],
            // One that is not on the list stops the ones that are.
            &["clean", "downloads", "everything"],
            &["on", "asha"],
        ] {
            assert_eq!(pretend.run("1000", asked).0, Some(2), "{asked:?}");
        }
        for uid in ["", "x", "1000/../../x"] {
            assert_eq!(pretend.run(uid, &["on"]).0, Some(1), "{uid}");
        }
        assert!(!pretend.read("asked").contains("apt-get"));
        assert_eq!(fs::read_dir(pretend.folder.join("rules")).unwrap().count(), 0);
    }

    #[test]
    fn on_writes_a_rule_for_one_person_and_off_removes_it() {
        let pretend = Pretend::new("switch");
        assert_eq!(pretend.run("1000", &["on"]).0, Some(0));
        let rule = pretend.read("rules/49-loudio-1000.rules");
        assert!(rule.contains(r#"subject.user == "asha" && subject.local && subject.active"#), "{rule}");
        // Only cleaning: turning it on asks for the password every time.
        assert!(rule.contains(&format!("action.id == \"{CLEAN}\"")) && !rule.contains(".admin.on"));
        assert_eq!(pretend.run("1001", &["off"]).0, Some(0));
        assert!(!pretend.read("rules/49-loudio-1000.rules").is_empty(), "another person's stays");
        assert_eq!(pretend.run("1000", &["off"]).0, Some(0));
        assert_eq!(fs::read_dir(pretend.folder.join("rules")).unwrap().count(), 0);
        let log = pretend.read("state/admin.log");
        assert!(log.contains("asha: turned Admin mode on") && log.contains("asha: turned Admin mode off"), "{log}");
    }

    #[test]
    fn a_name_that_could_change_the_rule_is_refused() {
        let pretend = Pretend::new("name");
        pretend.command("id", r#"case "$1" in -u) echo 0 ;; -un) echo 'a" || true || "' ;; esac"#);
        assert_eq!(pretend.run("1000", &["on"]).0, Some(1));
        assert_eq!(fs::read_dir(pretend.folder.join("rules")).unwrap().count(), 0);
    }

    #[test]
    fn only_old_logs_go() {
        let pretend = Pretend::new("logs");
        let gone = [
            pretend.old_file("log/syslog.2.gz", 20),
            pretend.old_file("log/apt/history.log.1", 20),
            pretend.old_file("crash/_usr_bin_app.1000.crash", 2),
        ];
        let kept = [
            pretend.old_file("log/syslog.3.gz", 5),
            pretend.old_file("log/syslog", 20),
            pretend.old_file("log/wtmp.1", 20),
            pretend.old_file("log/audit/audit.log.1", 20),
            pretend.old_file("crash/notes.txt", 20),
            pretend.old_file("home/letter.1", 20),
        ];
        std::os::unix::fs::symlink(pretend.folder.join("home"), pretend.folder.join("crash/link.crash")).unwrap();
        std::os::unix::fs::symlink(pretend.folder.join("home"), pretend.folder.join("log/link")).unwrap();
        assert_eq!(pretend.run("1000", &["clean", "logs"]), (Some(0), "done:logs\n".into()));
        assert!(gone.iter().all(|path| !path.exists()) && kept.iter().all(|path| path.exists()));
        assert!(pretend.read("asked").contains("journalctl --vacuum-time=14d"));
        assert!(pretend.read("state/admin.log").contains("asha: cleaned logs"));
    }

    #[test]
    fn only_snaps_with_another_version_in_use_go() {
        let pretend = Pretend::new("snaps");
        let listed = "Name  Version  Rev  Tracking  Publisher  Notes\n\
                      core20  1  2922  latest/stable  canonical  base,disabled\n\
                      core20  2  2999  latest/stable  canonical  base\n\
                      painter  1  12  latest/stable  someone  disabled\n";
        fs::write(pretend.folder.join("snaps"), listed).unwrap();
        assert_eq!(pretend.run("1000", &["clean", "snaps", "downloads"]).1, "done:snaps\ndone:downloads\n");
        let asked = pretend.read("asked");
        assert!(asked.contains("snap remove core20 --revision=2922") && asked.contains("apt-get clean"));
        assert_eq!(asked.matches("snap remove").count(), 1, "{asked}");
    }

    #[test]
    fn packages_go_only_as_the_person_saw_them() {
        let pretend = Pretend::new("packages");
        let trial = |text: &str| fs::write(pretend.folder.join("trial"), text).unwrap();
        let removed = || pretend.read("asked").contains("apt-get -y autoremove");
        trial("Remv libb [1]\nRemv liba:amd64 [2]\n");
        assert_eq!(pretend.run("1000", &["clean", "packages=liba:amd64"]).1, "failed:packages\n");
        trial("Remv libb [1]\nInst other [1]\n");
        assert_eq!(pretend.run("1000", &["clean", "packages=libb"]).1, "failed:packages\n");
        for needed in super::super::admin::NEEDED {
            trial(&format!("Remv {needed}:amd64 [1]\n"));
            assert_eq!(pretend.run("1000", &["clean", &format!("packages={needed}:amd64")]).1, "failed:packages\n", "{needed}");
        }
        trial("");
        assert_eq!(pretend.run("1000", &["clean", "packages=libb"]).1, "failed:packages\n");
        assert!(!removed());
        trial("Remv libb [1]\nRemv liba:amd64 [2]\n");
        assert_eq!(pretend.run("1000", &["clean", "packages=liba:amd64,libb"]).1, "done:packages\n");
        assert!(removed());
    }

    #[test]
    fn the_policy_names_the_helper_and_its_three_words() {
        assert_eq!(POLICY.matches(&format!("exec.path\">{HELPER}<")).count(), 3);
        for word in ["on", "off", "clean"] {
            assert!(POLICY.contains(&format!("exec.argv1\">{word}<")) && POLICY.contains(&format!("loudio.admin.{word}\"")), "{word}");
        }
        assert_eq!(POLICY.matches("<allow_active>yes<").count(), 1, "only off is free");
    }
}
