//! Cleanups that need an administrator: a fixed list, for Ubuntu and the Mac.
//! Loudio finds what there is without any rights, the card shows it, and only
//! then the system's own password window is asked for them. Loudio never sees
//! the password, and the commands are built here, never by the model. With
//! Admin mode on, `admin_mode`'s helper does the same jobs without that window.

use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, UNIX_EPOCH},
};

#[cfg(not(target_os = "macos"))]
use anyhow::anyhow;
use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::admin_mode;

const DAY_MS: u64 = 86_400_000;
const KEEP_LOGS_DAYS: u64 = 14;
/// Long enough for the person to find the password and for apt to finish.
const LONGEST: Duration = Duration::from_secs(15 * 60);
const MOST_FILES: usize = 400;
/// What the desktop, the system or Loudio stands on.
pub(super) const NEEDED: [&str; 16] = [
    "ubuntu-desktop", "ubuntu-minimal", "ubuntu-standard", "gnome-shell", "gnome-session", "gdm3", "systemd", "network-manager",
    "sudo", "apt", "dpkg", "snapd", "loudio", "libc6", "xwayland", "grub",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "job", rename_all = "camelCase")]
pub enum Job {
    /// apt's copies of packages that are installed already.
    Downloads,
    /// The journal older than two weeks, with `files`: rotated logs and crash reports.
    Logs { files: Vec<String> },
    /// Versions Snap keeps to go back to.
    Snaps { old: Vec<OldSnap> },
    /// What apt calls autoremove.
    Packages { names: Vec<String> },
    /// A Mac's rotated logs and crash reports. Its helper finds them by its own rules.
    MacLogs,
    /// Caches in a Mac's own Library.
    MacCaches,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OldSnap {
    pub name: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub job: Job,
    pub bytes: u64,
}

impl Job {
    pub fn id(&self) -> &'static str {
        match self {
            Job::Downloads => "downloads",
            Job::Logs { .. } | Job::MacLogs => "logs",
            Job::MacCaches => "caches",
            Job::Snaps { .. } => "snaps",
            Job::Packages { .. } => "packages",
        }
    }

    /// The words a person asks for it by.
    pub fn names(&self) -> &'static [&'static str] {
        match self {
            Job::Downloads => &["apt", "installers"],
            Job::Logs { .. } | Job::MacLogs => &["log", "logs", "crash", "journal"],
            Job::MacCaches => &["shared"],
            Job::Snaps { .. } => &["snap", "snaps"],
            Job::Packages { .. } => &["package", "packages", "autoremove"],
        }
    }

    pub fn words(&self) -> String {
        match self {
            Job::Downloads => "the install files apt has downloaded".into(),
            Job::Logs { .. } | Job::MacLogs => format!("system logs older than {KEEP_LOGS_DAYS} days and old crash reports"),
            Job::MacCaches => format!("shared caches in the Mac's Library unchanged for {KEEP_LOGS_DAYS} days"),
            Job::Snaps { old } => {
                let names: Vec<&str> = old.iter().map(|snap| snap.name.as_str()).collect();
                format!("the old Snap versions of {}", names.join(", "))
            }
            Job::Packages { names } if names.len() == 1 => format!("the package nothing needs any more, {}", names[0]),
            Job::Packages { names } => format!("{} packages nothing needs any more: {}", names.len(), names.join(", ")),
        }
    }

    /// What is run, one command a line, without `sudo`.
    fn commands(&self) -> Vec<String> {
        match self {
            Job::Downloads => vec!["apt-get clean".into()],
            Job::Logs { files } => {
                let mut all = vec![format!("journalctl --vacuum-time={KEEP_LOGS_DAYS}d")];
                if !files.is_empty() {
                    all.push(format!("rm -f -- {}", files.join(" ")));
                }
                all
            }
            Job::Snaps { old } => old.iter().map(|snap| format!("snap remove {} --revision={}", snap.name, snap.revision)).collect(),
            Job::Packages { .. } => vec!["apt-get -y autoremove".into()],
            // Nearly the helper's rules (`admin_helper::jobs`), which a person can read and paste.
            Job::MacLogs => vec![format!(
                "find /private/var/log /Library/Logs -type f -mtime +{KEEP_LOGS_DAYS} ! -name 'wtmp*' ! -name 'BB.*' ! -name 'audit*' \\( -name '*.[0-9]' -o -name '*.gz' \
                 -o -name '*.bz2' -o -name '*.old' -o -name '20*.asl' -o -name '*.ips' -o -name '*.diag' -o -name '*.crash' -o -name '*.panic' \\) -delete"
            )],
            Job::MacCaches => vec![format!(
                "find /Library/Caches -type f -mtime +{KEEP_LOGS_DAYS} -ctime +{KEEP_LOGS_DAYS} -atime +{KEEP_LOGS_DAYS} ! -path '/Library/Caches/com.apple.*' \
                 ! -path '/Library/Caches/.*' ! -path '/Library/Caches/ColorSync/*' ! -path '/Library/Caches/Desktop Pictures/*' -delete"
            )],
        }
    }

    /// The same for the helper, which finds the files and versions by itself.
    fn for_helper(&self) -> String {
        match self {
            Job::Packages { names } => format!("packages={}", names.join(",")),
            _ => self.id().into(),
        }
    }

    /// The same as a step of the script, which says how it went. Packages are
    /// removed only if apt still names the ones on the card.
    fn step(&self) -> String {
        let mut run = self.commands().join(" && ");
        if let Job::Packages { names } = self {
            let mut names = names.clone();
            names.sort();
            run = format!(
                "[ \"$(apt-get -s autoremove | sed -n 's/^Remv \\([^ ]*\\).*/\\1/p' | sort | tr '\\n' ' ')\" = \"{} \" ] && {run}",
                names.join(" ")
            );
        }
        format!("if {run} >/dev/null 2>&1; then echo done:{0}; else echo failed:{0}; fi", self.id())
    }
}

/// What a person can paste into a terminal to do the same.
pub fn by_hand(jobs: &[&Job]) -> String {
    let lines: Vec<String> = jobs.iter().flat_map(|job| job.commands()).map(|command| format!("sudo {}", command.replace(" -y ", " "))).collect();
    lines.join("\n")
}

fn script(jobs: &[&Job]) -> String {
    let steps: Vec<String> = jobs.iter().map(|job| job.step()).collect();
    format!("export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive\n{}", steps.join("\n"))
}

/// A job that went through, by its id, and what it freed where that is known.
pub type Done = (String, Option<u64>);

/// Has the Mac's helper do the jobs, after one password window or, with Admin mode on, none.
#[cfg(target_os = "macos")]
pub async fn run(jobs: &[&Job]) -> Result<Vec<Done>> {
    let jobs = jobs.iter().filter_map(|job| crate::admin_helper::jobs::Job::from_id(job.id())).collect();
    let done = admin_mode::mac::clean(jobs).await?;
    Ok(done.into_iter().map(|(id, bytes)| (id, Some(bytes))).collect())
}

/// Runs the jobs after one password window, or none with Admin mode on.
#[cfg(not(target_os = "macos"))]
pub async fn run(jobs: &[&Job]) -> Result<Vec<Done>> {
    let arguments: Vec<String> = if tokio::task::spawn_blocking(admin_mode::is_on).await? {
        [admin_mode::HELPER.into(), "clean".into()].into_iter().chain(jobs.iter().map(|job| job.for_helper())).collect()
    } else {
        vec!["/bin/sh".into(), "-c".into(), script(jobs)]
    };
    let child = tokio::process::Command::new("/usr/bin/pkexec")
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    let ended = tokio::time::timeout(LONGEST, child)
        .await
        .map_err(|_| anyhow!("it took more than 15 minutes, so Loudio stopped waiting"))?
        .map_err(|_| anyhow!("the system's password window could not be opened"))?;
    match ended.status.code() {
        Some(126) => Err(anyhow!("the password window was closed")),
        Some(127) => Err(anyhow!("the system did not give its permission")),
        _ => Ok(went_through(&String::from_utf8_lossy(&ended.stdout)).into_iter().map(|id| (id, None)).collect()),
    }
}

fn went_through(said: &str) -> Vec<String> {
    said.lines().filter_map(|line| line.trim().strip_prefix("done:")).map(str::to_string).collect()
}

/// What an administrator could clean now. Nothing where Loudio cannot ask for
/// the rights: inside a Snap, or without the password window.
#[cfg(target_os = "linux")]
pub fn find(now_ms: u64) -> Vec<Found> {
    let can_ask = Path::new("/usr/bin/pkexec").exists() && Path::new("/usr/bin/apt-get").exists();
    if !can_ask || std::env::var_os("SNAP").is_some() {
        return Vec::new();
    }
    [downloads(Path::new("/var/cache/apt/archives")), logs(now_ms), snaps(), packages()].into_iter().flatten().collect()
}

/// Nothing where this copy of Loudio has no helper to do it.
#[cfg(target_os = "macos")]
pub fn find(_now_ms: u64) -> Vec<Found> {
    use crate::admin_helper::jobs;
    if !admin_mode::mac::is_possible() {
        return Vec::new();
    }
    // SAFETY: only reads a number.
    let person = unsafe { libc::getuid() };
    [(Job::MacLogs, jobs::Job::Logs), (Job::MacCaches, jobs::Job::Caches)]
        .into_iter()
        .map(|(job, helpers)| Found { job, bytes: jobs::look(helpers, person).bytes })
        .filter(|found| found.bytes >= 1_000_000)
        .collect()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn find(_now_ms: u64) -> Vec<Found> {
    Vec::new()
}

/// Whether what the card showed is still what there is.
pub fn is_same(shown: &Job, now: &[Found]) -> bool {
    let Some(now) = now.iter().map(|found| &found.job).find(|job| job.id() == shown.id()) else { return false };
    match (shown, now) {
        // One that is gone since does no harm; one that is new was not shown.
        (Job::Logs { files }, Job::Logs { files: now }) => files.iter().all(|file| now.contains(file) || !Path::new(file).exists()),
        _ => shown == now,
    }
}

fn downloads(folder: &Path) -> Option<Found> {
    let bytes = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".deb"))
        .filter_map(|entry| entry.metadata().ok())
        .map(|meta| meta.len())
        .sum::<u64>();
    (bytes >= 1_000_000).then_some(Found { job: Job::Downloads, bytes })
}

fn logs(now_ms: u64) -> Option<Found> {
    let mut old = Vec::new();
    gather(Path::new("/var/log"), 0, now_ms, KEEP_LOGS_DAYS, &is_rotated, &mut old);
    gather(Path::new("/var/crash"), 0, now_ms, 1, &is_crash, &mut old);
    let mut journal = Vec::new();
    gather(Path::new("/var/log/journal"), 0, now_ms, KEEP_LOGS_DAYS, &is_archived_journal, &mut journal);
    let bytes = old.iter().chain(&journal).map(|(_, bytes)| bytes).sum::<u64>();
    old.sort();
    old.truncate(MOST_FILES);
    let files = old.into_iter().map(|(path, _)| path).collect();
    (bytes >= 1_000_000).then_some(Found { job: Job::Logs { files }, bytes })
}

/// Files under `folder` that `wanted` names and that are older than `days`.
/// Links are not followed, and a path that would need quoting is left out.
fn gather(folder: &Path, depth: usize, now_ms: u64, days: u64, wanted: &dyn Fn(&str) -> bool, into: &mut Vec<(String, u64)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() && depth < 2 {
            gather(&path, depth + 1, now_ms, days, wanted, into);
            continue;
        }
        let modified = meta.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(now_ms, |since| since.as_millis() as u64);
        let is_old = now_ms.saturating_sub(modified) > days * DAY_MS;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(path) = path.to_str().filter(|path| meta.is_file() && is_old && wanted(&name) && is_plain(path)) {
            into.push((path.to_string(), meta.len()));
        }
    }
}

fn is_plain(path: &str) -> bool {
    path.starts_with('/') && !path.contains("..") && path.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+@:".contains(c))
}

/// "syslog.2.gz", "dpkg.log.1": never a log still written to, nor who signed in.
fn is_rotated(name: &str) -> bool {
    let kept = ["wtmp", "btmp", "lastlog", "audit", "faillog"];
    let last = name.rsplit('.').next().unwrap_or_default();
    let is_number = !last.is_empty() && last.len() <= 3 && last.chars().all(|c| c.is_ascii_digit());
    !kept.iter().any(|start| name.starts_with(start)) && name.contains('.') && (is_number || last == "gz" || last == "xz" || last == "old")
}

fn is_crash(name: &str) -> bool {
    [".crash", ".upload", ".uploaded"].iter().any(|end| name.ends_with(end))
}

fn is_archived_journal(name: &str) -> bool {
    name.contains('@') && name.ends_with(".journal")
}

fn said(program: &str, arguments: &[&str]) -> Option<String> {
    let ended = Command::new(program).args(arguments).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    ended.status.success().then(|| String::from_utf8_lossy(&ended.stdout).into_owned())
}

fn snaps() -> Option<Found> {
    let old = old_snaps(&said("/usr/bin/snap", &["list", "--all"])?);
    let bytes = old
        .iter()
        .filter_map(|snap| fs::metadata(format!("/var/lib/snapd/snaps/{}_{}.snap", snap.name, snap.revision)).ok())
        .map(|meta| meta.len())
        .sum();
    (!old.is_empty()).then_some(Found { job: Job::Snaps { old }, bytes })
}

/// The versions in `snap list --all` that are not in use. A Snap the person
/// turned off is "disabled" too, so another version of it must be in use.
fn old_snaps(listed: &str) -> Vec<OldSnap> {
    let rows: Vec<(&str, &str, bool)> = listed
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [name, _, revision, .., notes] = fields.as_slice() else { return None };
            Some((*name, *revision, notes.split(',').any(|note| note == "disabled")))
        })
        .collect();
    let is_name = |name: &str| name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    let is_revision = |revision: &str| {
        let digits = revision.strip_prefix('x').unwrap_or(revision);
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
    };
    rows.iter()
        .filter(|(name, revision, is_off)| *is_off && is_name(name) && is_revision(revision))
        .filter(|(name, _, _)| rows.iter().any(|(other, _, is_off)| other == name && !is_off))
        .map(|(name, revision, _)| OldSnap { name: name.to_string(), revision: revision.to_string() })
        .collect()
}

fn packages() -> Option<Found> {
    let names = unneeded(&said("/usr/bin/apt-get", &["-s", "autoremove"])?)?;
    let mut asked = vec!["-W", "-f", "${Installed-Size}\n"];
    asked.extend(names.iter().map(String::as_str));
    let kilobytes: u64 = said("/usr/bin/dpkg-query", &asked).unwrap_or_default().lines().filter_map(|line| line.trim().parse::<u64>().ok()).sum();
    Some(Found { job: Job::Packages { names }, bytes: kilobytes * 1024 })
}

/// The packages in apt's own trial run. Nothing if it would also install
/// something, or take away what the desktop, the system or Loudio stands on.
fn unneeded(trial: &str) -> Option<Vec<String>> {
    if trial.lines().any(|line| line.starts_with("Inst ")) {
        return None;
    }
    let names: Vec<String> = trial.lines().filter_map(|line| line.strip_prefix("Remv ")?.split_whitespace().next()).map(str::to_string).collect();
    let is_name = |name: &String| name.chars().all(|c| c.is_ascii_alphanumeric() || ".+-:".contains(c));
    let is_needed = |name: &String| NEEDED.iter().any(|needed| name == needed || name.strip_prefix(needed).is_some_and(|rest| rest.starts_with([':', '-'])));
    (!names.is_empty() && names.iter().all(is_name) && !names.iter().any(is_needed)).then_some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_versions_with_a_newer_one_in_use_are_old() {
        let listed = "Name         Version  Rev    Tracking       Publisher   Notes\n\
                      core20       2024     2922   latest/stable  canonical   base,disabled\n\
                      core20       2025     2999   latest/stable  canonical   base\n\
                      painter      1.0      12     latest/stable  someone     disabled\n\
                      player       2.0      x3     -              -           disabled\n\
                      player       2.1      x4     -              -           -\n";
        let old: Vec<String> = old_snaps(listed).iter().map(|snap| format!("{} {}", snap.name, snap.revision)).collect();
        // The painter was turned off by the person: it has no other version.
        assert_eq!(old, ["core20 2922", "player x3"]);
    }

    #[test]
    fn packages_are_offered_only_when_nothing_else_changes() {
        let trial = "Reading package lists...\nRemv libjcat1 [0.2.5-1build1]\nRemv libftdi1-2 [1.6~rc1-1build1]\n";
        assert_eq!(unneeded(trial).unwrap(), ["libjcat1", "libftdi1-2"]);
        assert!(unneeded(&format!("{trial}Inst other [1] (2 Ubuntu)\n")).is_none());
        assert!(unneeded("Remv ubuntu-desktop [1]\n").is_none() && unneeded("Remv libc6:amd64 [2]\n").is_none());
        assert!(unneeded("0 upgraded, 0 newly installed\n").is_none());
        assert!(unneeded("Remv bad;name [1]\n").is_none());
    }

    #[test]
    fn logs_in_use_and_sign_ins_are_never_named() {
        assert!(is_rotated("syslog.2.gz") && is_rotated("dpkg.log.1") && is_rotated("Xorg.0.log.old"));
        for kept in ["syslog", "auth.log", "wtmp.1", "btmp.1", "audit.log.1", "boot.log"] {
            assert!(!is_rotated(kept), "{kept}");
        }
        assert!(is_archived_journal("system@0123-abc.journal") && !is_archived_journal("system.journal"));
        assert!(is_plain("/var/crash/_usr_bin_app.1000.crash"));
        assert!(!is_plain("/var/crash/a b.crash") && !is_plain("/var/crash/$(id).crash") && !is_plain("/var/../etc/x.1") && !is_plain("/var/crash/a'b.crash"));
    }

    #[test]
    fn the_script_says_how_each_step_went() {
        let snaps = Job::Snaps { old: vec![OldSnap { name: "core20".into(), revision: "2922".into() }] };
        let packages = Job::Packages { names: vec!["b".into(), "a".into()] };
        let all = script(&[&Job::Downloads, &snaps, &packages]);
        assert!(all.contains("if apt-get clean >/dev/null 2>&1; then echo done:downloads; else echo failed:downloads; fi"));
        assert!(all.contains("snap remove core20 --revision=2922"));
        // Checked again as an administrator, in one order.
        assert!(all.contains("= \"a b \" ] && apt-get -y autoremove"));
        assert_eq!(went_through("done:downloads\nfailed:snaps\ndone:packages\n"), ["downloads", "packages"]);
        assert_eq!([&Job::Downloads, &snaps, &packages].map(|job| job.for_helper()), ["downloads", "snaps", "packages=b,a"]);
        assert_eq!(by_hand(&[&Job::Downloads, &snaps]), "sudo apt-get clean\nsudo snap remove core20 --revision=2922");
    }

    /// The script itself, with the commands made harmless.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_failed_step_does_not_stop_the_next() {
        let folder = std::env::temp_dir().join(format!("loudio-admin-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("old.crash");
        fs::write(&file, "x").unwrap();
        let logs = Job::Logs { files: vec![file.to_str().unwrap().into()] };
        let made_harmless = script(&[&Job::Downloads, &logs]).replace("apt-get clean", "false").replace("journalctl --vacuum-time=14d", "true");
        let ended = Command::new("/bin/sh").args(["-c", &made_harmless]).output().unwrap();
        assert_eq!(went_through(&String::from_utf8_lossy(&ended.stdout)), ["logs"]);
        assert!(!file.exists());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn what_changed_since_the_card_is_refused() {
        let packages = |names: &[&str]| Job::Packages { names: names.iter().map(|name| name.to_string()).collect() };
        let now = [Found { job: packages(&["a", "b"]), bytes: 1 }];
        assert!(is_same(&packages(&["a", "b"]), &now) && !is_same(&packages(&["a"]), &now) && !is_same(&Job::Downloads, &now));
    }

    /// What this computer has: `cargo test shows_what_an_administrator_could_clean -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn shows_what_an_administrator_could_clean() {
        let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        for found in find(now) {
            println!("{} ({:.1} MB)\n{}\n", found.job.words(), found.bytes as f64 / 1e6, by_hand(&[&found.job]).chars().take(400).collect::<String>());
        }
    }
}
