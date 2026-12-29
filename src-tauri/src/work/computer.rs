//! Chat looks at this computer: its disk and what takes its space, memory,
//! battery, the programs using it most, its system, its drivers and Loudio's own files. It only looks. What the model
//! reads is written here from what was measured, in rounded figures, and a
//! program goes by its short name, never its command line.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

pub const TOOL: &str = "look_at_computer";
const TOPICS: [&str; 7] = ["disk", "memory", "battery", "programs", "system", "drivers", "loudio"];
/// Programs listed, the biggest first.
const MOST_PROGRAMS: usize = 8;
/// Between the two counts of each program's processor time.
#[cfg(any(target_os = "linux", windows))]
const SAMPLE: Duration = Duration::from_millis(800);

pub fn tool() -> Value {
    super::engine::tool(
        TOOL,
        "Look at this computer: its disk space and what takes it, memory, battery, the programs using the most memory and processor, \
         its system and version, its drivers, or Loudio's own files.",
        json!({ "topic": { "type": "string", "enum": TOPICS, "description": "What to look at" } }),
        &["topic"],
    )
}

pub fn label(topic: &str) -> String {
    match topic {
        "disk" => "Look at the disk",
        "memory" => "Look at the memory",
        "battery" => "Look at the battery",
        "programs" => "Look at what is running",
        "system" => "Look at the system",
        "drivers" => "Look at the drivers",
        "loudio" => "Look at Loudio's own files",
        _ => "Look at the computer",
    }
    .into()
}

/// The topics a message plainly asks about, at most three, so Loudio can look
/// before the model answers: a small model may answer without looking.
/// Whether a message asks about the build folders of projects.
pub fn asks_for_builds(text: &str) -> bool {
    let text = format!(" {} ", text.to_lowercase().replace(|c: char| !c.is_alphanumeric() && c != '.', " "));
    [" build folder", " build files", " build cache", " builds ", " target folder", " .next "].iter().any(|phrase| text.contains(phrase))
}

pub fn topics_in(text: &str) -> Vec<&'static str> {
    let builds = asks_for_builds(text);
    let words: Vec<String> = text
        .to_lowercase()
        .replace('’', "'")
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    let text = format!(" {} ", words.join(" "));
    let has = |phrases: &[&str]| phrases.iter().any(|phrase| text.contains(&format!(" {phrase} ")));
    let about_loudio = words.iter().any(|word| word.starts_with("loudio"));
    let mut topics = Vec::new();
    let cleaning = has(&["clean", "cleaned", "cleaning", "clean up", "cleanup", "free up", "cache", "caches", "bin", "trash", "recycle bin", "thumbnails"]);
    let disk = has(&[
                "storage", "disk", "disks", "hard drive", "ssd", "free space", "space left", "how much space", "drive space",
                "my space", "taking space", "taking up", "takes up", "take up", "using space", "uses space", "space is used",
                "biggest files", "big files", "large files", "biggest folders", "disk full", "is full", "feels full", "getting full", "enough room",
                "enough space", "room left",
    ]) || (cleaning && !about_loudio)
        || builds;
    // "Which program takes my space" is about the disk; "which program slows it" is not.
    let which = has(&["which app", "which apps", "which program", "which programs", "what is using", "task manager"]);
    let asked = [
        ("disk", disk),
        (
            "memory",
            has(&[
                "ram", "free memory", "memory left", "memory usage", "memory used", "using memory", "swap", "memory is full",
                "memory is almost full", "out of memory", "running out of memory",
            ]),
        ),
        ("battery", has(&["battery", "charging", "charge left", "plugged in"])),
        (
            "programs",
            (which && !disk)
                || has(&[
                    "slow", "slowing", "sluggish", "lagging", "laggy", "hanging", "freezing", "cpu", "processor", "processes",
                    "is running", "are running", "what's running", "whats running", "running apps", "running programs",
                ]),
        ),
        (
            "system",
            has(&[
                "operating system", "os", "os version", "ubuntu version", "windows version", "macos version", "system version",
                "version of ubuntu", "version of windows", "version of macos",
                "kernel", "uptime", "computer model", "laptop model",
                "what system", "which system", "what computer", "which computer", "what laptop", "which laptop", "what mac", "which mac",
            ]),
        ),
        (
            "drivers",
            has(&[
                "my drivers", "the drivers", "which drivers", "what drivers", "system drivers", "device driver", "device drivers", "graphics driver",
                "graphics drivers", "video driver", "gpu driver", "gpu drivers", "nvidia driver", "nvidia drivers", "audio driver", "audio drivers",
                "sound driver", "network driver", "network drivers", "wifi driver", "bluetooth driver", "printer driver", "driver version",
                "driver versions", "driver information", "driver info", "driver details", "drivers information", "drivers info", "installed drivers",
                "drivers installed", "driver update", "driver updates", "update drivers", "outdated drivers", "missing drivers",
                "kernel extensions", "kernel modules", "system extensions",
            ]),
        ),
        (
            "loudio",
            (about_loudio && has(&["files", "file", "space", "storage", "size", "clean", "models", "folder", "take", "takes", "use", "uses"]))
                || has(&["clean", "cleaned", "cleaning", "clean up", "cleanup", "free up"]),
        ),
    ];
    for (topic, is_asked) in asked {
        if is_asked && topics.len() < 3 {
            topics.push(topic);
        }
    }
    let about_computer = has(&["this system", "my system", "this computer", "my computer", "this laptop", "my laptop", "this machine", "my machine"]);
    let speaks_of_it = about_computer || has(&["the system", "the computer", "the laptop", "this mac", "my mac", "the mac", "this pc", "my pc", "the pc"]);
    // "Scan my system": a look at all of it.
    if speaks_of_it && topics.is_empty() && has(&["scan", "check", "inspect", "examine", "go through", "health", "overview"]) {
        return vec!["system", "disk", "memory", "drivers"];
    }
    if topics.is_empty() && about_computer {
        topics.push("system");
    }
    topics
}

/// Whether a message in Code is about the computer and not about the project:
/// "clean up this function" and "the list is slow" are the project's.
pub fn is_about_it(text: &str) -> bool {
    let text = format!(" {} ", text.to_lowercase().replace('’', "'").replace(|c: char| !c.is_alphanumeric() && c != '\'', " "));
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = format!(" {text} ");
    [
        "my computer", "this computer", "the computer", "my laptop", "this laptop", "the laptop", "my mac", "this mac", "my pc", "this pc",
        "my machine", "this machine", "my system", "this system", "computer's", "laptop's", "mac's", "my disk", "disk space", "disk full",
        "free space", "space left", "free up space", "hard drive", "my battery", "the battery", "my drivers", "drivers installed",
        "installed drivers", "graphics driver", "graphics drivers", "system drivers", "driver information", "system information",
        "system info", "disk information", "memory usage", "free memory", "system caches", "app caches", "my caches", "build folders",
        "loudio's own files", "task manager",
    ]
    .iter()
    .any(|phrase| text.contains(&format!(" {phrase} ")))
}

pub async fn look(app: &AppHandle, topic: &str) -> Result<String> {
    match topic {
        "disk" => {
            let app = app.clone();
            tokio::task::spawn_blocking(move || disk(&app)).await?
        }
        "memory" => read_memory().map(|memory| memory.describe()).ok_or_else(|| anyhow!("The memory could not be read.")),
        "battery" => Ok(read_battery().map_or_else(|| "This computer has no battery: it runs on mains power.".into(), |battery| battery.describe())),
        "programs" => programs().await,
        "system" => Ok(system()),
        "drivers" => tokio::task::spawn_blocking(drivers).await?,
        "loudio" => {
            let app = app.clone();
            tokio::task::spawn_blocking(move || loudio(&app)).await?
        }
        _ => Err(anyhow!("There is no such topic. Choose one of: {}.", TOPICS.join(", "))),
    }
}

pub(super) fn size(bytes: u64) -> String {
    if bytes > 0 && bytes < 500_000 {
        "less than 1 MB".into()
    } else if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", (bytes + 500_000) / 1_000_000)
    }
}

/// Memory as the computer's maker counts it, like the Models page: 8 GB is
/// 8 × 1024³ bytes.
pub(super) fn memory_size(bytes: u64) -> String {
    let gib = bytes as f64 / (1u64 << 30) as f64;
    if gib >= 10.0 {
        format!("{gib:.0} GB")
    } else if gib >= 1.0 {
        format!("{gib:.1} GB").replace(".0 GB", " GB")
    } else {
        format!("{} MB", bytes >> 20)
    }
}

fn percent(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        0
    } else {
        (part * 100 + whole / 2) / whole
    }
}

// --- Disk ----------------------------------------------------------------------------

fn disk(app: &AppHandle) -> Result<String> {
    let home = app.path().home_dir()?;
    let (free, total) = crate::disk::space(&home)?;
    let used = total.saturating_sub(free);
    let free = format!("The disk with the home folder: {} free of {} ({}% used).", size(free), size(total), percent(used, total));
    Ok(format!("{free}\n\n{}", what_takes_space(&home)))
}

/// How long the folders are counted: a home folder can hold millions of files.
const COUNTING: Duration = Duration::from_secs(8);
/// A finished count is kept this long, so asking again is quick.
const COUNT_KEPT: Duration = Duration::from_secs(600);
static COUNTED: Mutex<Option<(Instant, String)>> = Mutex::new(None);

/// Counts anew at the next look: something was cleaned.
pub(super) fn forget_count() {
    if let Ok(mut counted) = COUNTED.lock() {
        *counted = None;
    }
}

/// A folder's size, as far as it was counted.
#[derive(Debug, Clone, PartialEq)]
struct Counted {
    name: String,
    bytes: u64,
    finished: bool,
}

impl Counted {
    fn words(&self) -> String {
        let more = if self.finished { "" } else { "more than " };
        format!("{}: {more}{}", self.name, size(self.bytes))
    }
}

#[cfg(unix)]
fn device(meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(meta)
}

#[cfg(not(unix))]
fn device(_: &std::fs::Metadata) -> u64 {
    0
}

/// What a file takes on the disk. A disk image can say it is far bigger than
/// what it holds.
#[cfg(unix)]
pub(super) fn taken(meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(meta) * 512
}

#[cfg(not(unix))]
pub(super) fn taken(meta: &std::fs::Metadata) -> u64 {
    meta.len()
}

/// Bytes under `path` on the same disk, counted until `deadline`. Links are not followed.
fn bytes_until(path: &Path, disk: u64, deadline: Instant) -> (u64, bool) {
    let mut total = 0;
    let mut left = vec![path.to_path_buf()];
    while let Some(path) = left.pop() {
        if Instant::now() >= deadline {
            return (total, false);
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() {
            if device(&meta) == disk {
                left.extend(std::fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path()));
            }
        } else if meta.is_file() {
            total += taken(&meta);
        }
    }
    (total, true)
}

/// Each folder in `folder` counted but those left out, the biggest first.
fn count_in(folder: &Path, disk: u64, deadline: Instant, left_out: &[LeftOut]) -> Vec<Counted> {
    let mut counted: Vec<Counted> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| !left_out.iter().any(|out| out.path == entry.path()))
        .map(|entry| {
            let (bytes, finished) = bytes_until(&entry.path(), disk, deadline);
            Counted { name: entry.file_name().to_string_lossy().into_owned(), bytes, finished }
        })
        .collect();
    counted.sort_by_key(|counted| std::cmp::Reverse(counted.bytes));
    counted
}

/// The biggest folders of the home folder, each with what takes most within
/// it, and the apps installed for everyone. Counted side by side, for a while.
fn what_takes_space(home: &Path) -> String {
    if let Ok(counted) = COUNTED.lock() {
        if let Some((at, text)) = counted.as_ref().filter(|(at, _)| at.elapsed() < COUNT_KEPT) {
            let _ = at;
            return text.clone();
        }
    }
    let Ok(disk) = std::fs::metadata(home).map(|meta| device(&meta)) else {
        return "What takes the space could not be counted.".into();
    };
    let deadline = Instant::now() + COUNTING;
    let left_out = Arc::new(left_out_on_a_mac(home));
    let tops: Vec<PathBuf> = std::fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !left_out.iter().any(|out| out.path == *path))
        .collect();
    let mut waiting: Vec<String> = tops.iter().map(|path| last_name(path)).collect();
    // On threads of their own, never joined: a folder of a network drive that
    // is gone, or one the system asks the person about, may never answer.
    let (send, counted) = std::sync::mpsc::channel();
    for path in tops {
        let (send, left_out) = (send.clone(), left_out.clone());
        std::thread::spawn(move || {
            let is_folder = std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir());
            let inner = if is_folder { count_in(&path, disk, deadline, &left_out) } else { Vec::new() };
            let (bytes, finished) = if is_folder {
                (inner.iter().map(|counted| counted.bytes).sum(), inner.iter().all(|counted| counted.finished))
            } else {
                bytes_until(&path, disk, deadline)
            };
            let _ = send.send(Part::Folder(Counted { name: last_name(&path), bytes, finished }, inner));
        });
    }
    for (kind, folder) in app_folders(home) {
        let send = send.clone();
        std::thread::spawn(move || {
            let _ = send.send(Part::Apps(kind, count_apps(&folder, deadline)));
        });
    }
    drop(send);
    let (mut folders, mut apps) = (Vec::new(), Vec::new());
    while let Ok(part) = counted.recv_timeout((deadline + Duration::from_secs(1)).saturating_duration_since(Instant::now())) {
        match part {
            Part::Folder(folder, inner) => {
                waiting.retain(|name| *name != folder.name);
                folders.push((folder, inner));
            }
            Part::Apps(kind, counted) => apps.push((kind, counted)),
        }
    }
    apps.sort_by(|(one, _), (other, _)| one.cmp(other));
    folders.sort_by_key(|(folder, _)| std::cmp::Reverse(folder.bytes));
    let mut text = space_words(&folders, &apps);
    text.push_str(&left_out_words(&left_out));
    if !waiting.is_empty() {
        text.push_str(&format!("\nNot counted, because the system gave no answer in time: {}.", waiting.join(", ")));
    }
    let finished = waiting.is_empty()
        && folders.iter().all(|(folder, _)| folder.finished)
        && apps.iter().all(|(_, apps)| apps.iter().all(|app| app.finished));
    if let (true, Ok(mut counted)) = (finished, COUNTED.lock()) {
        *counted = Some((Instant::now(), text.clone()));
    }
    text
}

/// What a thread of `what_takes_space` counted.
enum Part {
    Folder(Counted, Vec<Counted>),
    Apps(String, Vec<Counted>),
}

fn last_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A folder in the home folder, or in one of its folders, that is not counted.
pub(super) struct LeftOut {
    pub(super) path: PathBuf,
    called: &'static str,
}

impl LeftOut {
    /// A cloud drive's: left out even with Full Disk Access.
    pub(super) fn is_cloud(&self) -> bool {
        self.path.ends_with("Library/CloudStorage") || self.path.ends_with("Library/Mobile Documents")
    }
}

/// Whether a Mac lets Loudio read every folder: Full Disk Access. This file
/// is readable only with it, and reading it never asks. Trying it also puts
/// Loudio on the list in System Settings, for the person to switch on.
pub(super) fn has_full_access(home: &Path) -> bool {
    std::fs::File::open(home.join("Library/Application Support/com.apple.TCC/TCC.db")).is_ok()
}

/// Folders a Mac asks the person about before a program may look in them: one
/// question each, for something as small as "how much space is free". None of
/// those where Loudio has Full Disk Access, which covers them. A cloud drive's
/// folders are always left out: to list them, macOS may fetch them.
pub(super) fn left_out_on_a_mac(home: &Path) -> Vec<LeftOut> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let has_full_access = has_full_access(home);
    const CLOUD: [(&str, &str); 2] = [("Library/CloudStorage", "cloud drives"), ("Library/Mobile Documents", "iCloud Drive")];
    const ASKED: [(&str, &str); 8] = [
        ("Documents", "Documents"),
        ("Desktop", "Desktop"),
        ("Downloads", "Downloads"),
        ("Music", "Music"),
        ("Movies/TV", "films in the TV app"),
        ("Library/Containers", "what App Store apps keep"),
        ("Library/Group Containers", "what App Store apps keep"),
        ("Library/Daemon Containers", "what App Store apps keep"),
    ];
    let asked = if has_full_access { &[] } else { &ASKED[..] };
    asked
        .iter()
        .chain(&CLOUD)
        .map(|(folder, called)| LeftOut { path: home.join(folder), called })
        .filter(|out| std::fs::symlink_metadata(&out.path).is_ok_and(|meta| meta.is_dir()))
        .collect()
}

fn left_out_words(left_out: &[LeftOut]) -> String {
    let mut names: Vec<&str> = left_out.iter().map(|out| out.called).collect();
    names.dedup();
    if names.is_empty() {
        return String::new();
    }
    format!(
        "\nNot counted, because macOS would ask about each: {}. They can be large. With Full Disk Access for Loudio, in \
         System Settings, Privacy & Security, all but the cloud drives are counted too.",
        names.join(", ")
    )
}

/// Where apps installed for everyone are kept, by how they were installed.
fn app_folders(home: &Path) -> Vec<(String, PathBuf)> {
    let mut folders = Vec::new();
    if cfg!(target_os = "linux") {
        folders.push(("Snap".to_string(), PathBuf::from("/var/lib/snapd/snaps")));
        folders.push(("Flatpak".to_string(), PathBuf::from("/var/lib/flatpak/app")));
        folders.push(("Flatpak (yours)".to_string(), home.join(".local/share/flatpak/app")));
    } else if cfg!(target_os = "macos") {
        folders.push(("Applications".to_string(), PathBuf::from("/Applications")));
    } else if cfg!(windows) {
        for name in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(folder) = std::env::var_os(name) {
                folders.push(("Program Files".to_string(), PathBuf::from(folder)));
            }
        }
    }
    folders.into_iter().filter(|(_, folder)| folder.is_dir()).collect()
}

/// Apps in a folder, the biggest first. A snap is kept as one file per
/// version, "firefox_1234.snap", and its versions are counted together.
fn count_apps(folder: &Path, deadline: Instant) -> Vec<Counted> {
    let disk = std::fs::metadata(folder).map(|meta| device(&meta)).unwrap_or_default();
    let mut apps: Vec<Counted> = Vec::new();
    for counted in count_in(folder, disk, deadline, &[]) {
        let name = match counted.name.strip_suffix(".snap") {
            Some(snap) => snap.rsplit_once('_').map_or(snap, |(name, _)| name).to_string(),
            None => counted.name.trim_end_matches(".app").to_string(),
        };
        match apps.iter_mut().find(|app| app.name == name) {
            Some(app) => {
                app.bytes += counted.bytes;
                app.finished &= counted.finished;
            }
            None => apps.push(Counted { name, ..counted }),
        }
    }
    apps.sort_by_key(|app| std::cmp::Reverse(app.bytes));
    apps
}

/// Folders shown, the biggest first, and what is shown within each of the biggest.
const MOST_FOLDERS: usize = 8;
const OPENED: usize = 3;
const MOST_WITHIN: usize = 4;
const MOST_APPS: usize = 5;

fn space_words(folders: &[(Counted, Vec<Counted>)], apps: &[(String, Vec<Counted>)]) -> String {
    let big = |counted: &&Counted| counted.bytes >= 100_000_000;
    let mut text = String::from("What takes the most space in the home folder:");
    let shown: Vec<&(Counted, Vec<Counted>)> = folders.iter().filter(|(folder, _)| big(&folder)).take(MOST_FOLDERS).collect();
    if shown.is_empty() {
        text.push_str(" nothing over 100 MB.");
    }
    for (at, (folder, inner)) in shown.into_iter().enumerate() {
        text.push_str(&format!("\n- {}", folder.words()));
        let within: Vec<String> = inner.iter().filter(big).take(MOST_WITHIN).map(Counted::words).collect();
        if at < OPENED && !within.is_empty() {
            text.push_str(&format!(" (within it: {})", within.join(", ")));
        }
    }
    for (kind, apps) in apps {
        let biggest: Vec<String> = apps.iter().filter(big).take(MOST_APPS).map(Counted::words).collect();
        if !biggest.is_empty() {
            text.push_str(&format!("\nApps installed with {kind}, the biggest: {}", biggest.join(", ")));
        }
    }
    if folders.iter().any(|(folder, _)| !folder.finished) || apps.iter().any(|(_, apps)| apps.iter().any(|app| !app.finished)) {
        text.push_str("\n\"More than\" means counting stopped there: there was too much to count in time.");
    }
    text
}

// --- Memory --------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
pub(super) struct Memory {
    pub total: u64,
    pub available: u64,
    swap_total: u64,
    swap_used: u64,
}

impl Memory {
    fn describe(&self) -> String {
        let used = self.total.saturating_sub(self.available);
        let mut text = format!(
            "Memory: {} in all, {} available ({}% in use).",
            memory_size(self.total),
            memory_size(self.available),
            percent(used, self.total)
        );
        if self.swap_total > 0 {
            text.push_str(&format!(
                " Swap, used when memory runs short: {} of {} in use.",
                memory_size(self.swap_used),
                memory_size(self.swap_total)
            ));
        }
        text
    }
}

/// From Linux's `/proc/meminfo`.
#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(text: &str) -> Option<Memory> {
    let field = |name: &str| -> Option<u64> {
        let line = text.lines().find(|line| line.starts_with(name))?;
        Some(line[name.len()..].split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    let (swap_total, swap_free) = (field("SwapTotal:").unwrap_or(0), field("SwapFree:").unwrap_or(0));
    Some(Memory {
        total: field("MemTotal:")?,
        available: field("MemAvailable:")?,
        swap_total,
        swap_used: swap_total.saturating_sub(swap_free),
    })
}

/// Free pages from the Mac's `vm_stat`, in bytes: those it can hand out at once.
#[cfg(any(target_os = "macos", test))]
fn parse_vm_stat(text: &str) -> Option<u64> {
    let page: u64 = text.split("page size of ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    let pages = |name: &str| -> u64 {
        text.lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split(':').nth(1))
            .and_then(|count| count.trim().trim_end_matches('.').parse().ok())
            .unwrap_or(0)
    };
    let free = pages("Pages free") + pages("Pages inactive") + pages("Pages speculative") + pages("Pages purgeable");
    Some(free * page)
}

/// `total = 2048.00M  used = 1186.25M  free = 861.75M  (encrypted)`, from the
/// Mac's `sysctl vm.swapusage`.
#[cfg(any(target_os = "macos", test))]
fn parse_swap_usage(text: &str) -> Option<(u64, u64)> {
    let value = |name: &str| -> Option<u64> {
        let figure = text.split(&format!("{name} = ")).nth(1)?.split_whitespace().next()?;
        let (number, unit) = figure.split_at(figure.len() - 1);
        let scale = match unit {
            "K" => 1e3,
            "M" => 1e6,
            "G" => 1e9,
            _ => return None,
        };
        Some((number.parse::<f64>().ok()? * scale) as u64)
    };
    Some((value("total")?, value("used")?))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) fn output(program: &str, args: &[&str]) -> Option<String> {
    let done = std::process::Command::new(program).args(args).output().ok()?;
    done.status.success().then(|| String::from_utf8_lossy(&done.stdout).into_owned())
}

pub(super) fn read_memory() -> Option<Memory> {
    #[cfg(target_os = "linux")]
    return parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?);
    #[cfg(target_os = "macos")]
    {
        let (swap_total, swap_used) = output("sysctl", &["-n", "vm.swapusage"]).and_then(|text| parse_swap_usage(&text)).unwrap_or((0, 0));
        return Some(Memory {
            total: crate::model_info::memory_bytes()?,
            available: parse_vm_stat(&output("vm_stat", &[])?)?,
            swap_total,
            swap_used,
        });
    }
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut memory = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: the struct says its own size.
        unsafe { GlobalMemoryStatusEx(&mut memory) }.ok()?;
        return Some(Memory { total: memory.ullTotalPhys, available: memory.ullAvailPhys, swap_total: 0, swap_used: 0 });
    }
    #[allow(unreachable_code)]
    None
}

// --- Battery -------------------------------------------------------------------------

#[derive(Debug, Default, PartialEq)]
struct Battery {
    percent: Option<u8>,
    charging: bool,
    full: bool,
    on_power: bool,
    /// As the system says it: "1:23".
    left: Option<String>,
}

impl Battery {
    fn describe(&self) -> String {
        let charge = self.percent.map_or_else(|| "charge unknown".to_string(), |percent| format!("{percent}%"));
        let state = if self.full {
            "full, plugged in"
        } else if self.charging {
            "charging"
        } else if self.on_power {
            "plugged in, not charging"
        } else {
            "running on battery"
        };
        let left = match &self.left {
            Some(left) if !self.on_power => format!(", about {left} left"),
            _ => String::new(),
        };
        format!("Battery: {charge}, {state}{left}.")
    }
}

/// From the folder Linux describes power supplies in: `/sys/class/power_supply`.
#[cfg(any(target_os = "linux", test))]
fn read_power_supplies(folder: &Path) -> Option<Battery> {
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).map(|text| text.trim().to_string()).ok();
    let mut battery = None;
    let mut on_power = false;
    for supply in std::fs::read_dir(folder).ok()?.flatten() {
        let path = supply.path();
        match read(path.join("type")).as_deref() {
            Some("Battery") if battery.is_none() => {
                let status = read(path.join("status")).unwrap_or_default();
                battery = Some(Battery {
                    percent: read(path.join("capacity")).and_then(|capacity| capacity.parse().ok()),
                    charging: status == "Charging",
                    full: status == "Full",
                    on_power: status != "Discharging",
                    left: None,
                });
            }
            Some("Mains" | "USB") => on_power |= read(path.join("online")).as_deref() == Some("1"),
            _ => {}
        }
    }
    battery.map(|battery| Battery { on_power: battery.on_power || on_power, ..battery })
}

/// From the Mac's `pmset -g batt`.
#[cfg(any(target_os = "macos", test))]
fn parse_pmset(text: &str) -> Option<Battery> {
    let line = text.lines().find(|line| line.contains("InternalBattery"))?;
    let details = line.split('\t').nth(1).unwrap_or(line);
    let parts: Vec<&str> = details.split(';').map(str::trim).collect();
    let percent = parts.first()?.trim_end_matches('%').parse().ok();
    let state = parts.get(1).copied().unwrap_or_default();
    let left = parts
        .get(2)
        .and_then(|rest| rest.split_whitespace().next())
        .filter(|time| time.contains(':') && *time != "0:00")
        .map(str::to_string);
    Some(Battery {
        percent,
        charging: state == "charging" || state == "finishing charge",
        full: state == "charged",
        on_power: text.contains("'AC Power'"),
        left,
    })
}

fn read_battery() -> Option<Battery> {
    #[cfg(target_os = "linux")]
    return read_power_supplies(Path::new("/sys/class/power_supply"));
    #[cfg(target_os = "macos")]
    return parse_pmset(&output("pmset", &["-g", "batt"])?);
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct PowerStatus {
            ac_line: u8,
            flag: u8,
            percent: u8,
            saver: u8,
            seconds_left: u32,
            seconds_full: u32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32;
        }
        let mut status = PowerStatus::default();
        // SAFETY: the call fills the struct it is given.
        if unsafe { GetSystemPowerStatus(&mut status) } == 0 || status.flag & 128 != 0 || status.flag == 255 {
            return None;
        }
        let left = (status.seconds_left != u32::MAX)
            .then(|| format!("{}:{:02}", status.seconds_left / 3600, status.seconds_left / 60 % 60));
        return Some(Battery {
            percent: (status.percent <= 100).then_some(status.percent),
            charging: status.flag & 8 != 0,
            full: status.ac_line == 1 && status.percent == 100,
            on_power: status.ac_line == 1,
            left,
        });
    }
    #[allow(unreachable_code)]
    None
}

// --- Programs ------------------------------------------------------------------------

#[derive(Debug, Default, PartialEq)]
struct Program {
    name: String,
    processes: usize,
    memory: u64,
    /// Of the whole processor, all its cores together.
    cpu: f64,
}

/// One running process, as read.
struct Process {
    name: String,
    memory: u64,
    cpu: f64,
}

/// Processes of the same program together: a browser runs dozens.
fn by_program(processes: Vec<Process>) -> Vec<Program> {
    let mut programs: HashMap<String, Program> = HashMap::new();
    for process in processes {
        let program = programs.entry(process.name.clone()).or_insert_with(|| Program { name: process.name, ..Program::default() });
        program.processes += 1;
        program.memory += process.memory;
        program.cpu += process.cpu;
    }
    programs.into_values().collect()
}

fn describe_programs(mut programs: Vec<Program>, count: usize) -> String {
    let name = |program: &Program| {
        if program.processes > 1 {
            format!("{} ({} processes)", program.name, program.processes)
        } else {
            program.name.clone()
        }
    };
    let mut text = format!("{count} processes are running.\nUsing the most memory:\n");
    programs.sort_by(|a, b| b.memory.cmp(&a.memory));
    // Dashes, not numbers: the only numbers to pick by are Loudio's own, like [4].
    for program in programs.iter().take(MOST_PROGRAMS) {
        text.push_str(&format!("- {}: {}\n", name(program), size(program.memory)));
    }
    programs.retain(|program| program.cpu >= 1.0);
    programs.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    if programs.is_empty() {
        text.push_str("Nothing is using the processor much right now.");
    } else {
        text.push_str("Using the most of the processor, all cores together, just now:\n");
        for program in programs.iter().take(MOST_PROGRAMS) {
            text.push_str(&format!("- {}: {:.0}%\n", name(program), program.cpu));
        }
    }
    text.trim_end().to_string()
}

async fn programs() -> Result<String> {
    #[cfg(any(target_os = "linux", windows))]
    {
        let first = tokio::task::spawn_blocking(cpu_times).await?;
        let started = std::time::Instant::now();
        tokio::time::sleep(SAMPLE).await;
        let processes = tokio::task::spawn_blocking(move || processes(&first, started.elapsed())).await?;
        let count = processes.len();
        return Ok(describe_programs(by_program(processes), count));
    }
    #[cfg(target_os = "macos")]
    {
        let listed = output("ps", &["-axo", "pid=,pcpu=,rss=,comm="]).ok_or_else(|| anyhow!("The running programs could not be listed."))?;
        let processes = parse_ps(&listed, cores(), mac_memory);
        let count = processes.len();
        return Ok(describe_programs(by_program(processes), count));
    }
    #[allow(unreachable_code)]
    Err(anyhow!("Running programs cannot be listed on this system."))
}

/// The short names of the programs running now, in small letters, for rules
/// such as "only while the browser is closed".
pub(super) fn running_names() -> Vec<String> {
    #[cfg(target_os = "linux")]
    return linux_processes().map(|(_, _, name)| name.to_lowercase()).collect();
    #[cfg(windows)]
    return windows_processes().into_iter().map(|(_, _, name)| name.to_lowercase().trim_end_matches(".exe").to_string()).collect();
    #[cfg(target_os = "macos")]
    return output("ps", &["-axo", "comm="])
        .map(|listed| listed.lines().filter_map(|line| line.rsplit('/').next()).map(str::to_lowercase).collect())
        .unwrap_or_default();
    #[allow(unreachable_code)]
    Vec::new()
}

fn cores() -> f64 {
    std::thread::available_parallelism().map_or(1, |cores| cores.get()) as f64
}

/// The program a Mac's process belongs to. An app keeps its helpers inside
/// itself: "…/Google Chrome.app/…/Google Chrome Helper" is Google Chrome.
#[cfg(any(target_os = "macos", test))]
pub(super) fn program_of(path: &str) -> Option<String> {
    let app = path.split('/').find_map(|part| part.strip_suffix(".app"));
    app.or_else(|| path.rsplit('/').next()).map(str::to_string)
}

/// The memory of a process as Activity Monitor gives it. What `ps` calls `rss`
/// leaves out what the Mac has compressed or moved to the disk: of 5.5 GB for
/// Chrome on a full Mac, 0.2. None for another user's process.
#[cfg(target_os = "macos")]
pub(super) fn mac_memory(pid: u32) -> Option<u64> {
    // SAFETY: the system fills the struct of the version asked for.
    unsafe {
        let mut usage: libc::rusage_info_v0 = std::mem::zeroed();
        let read = libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V0, (&mut usage as *mut libc::rusage_info_v0).cast());
        (read == 0).then_some(usage.ri_phys_footprint)
    }
}

/// From the Mac's `ps -axo pid=,pcpu=,rss=,comm=`: its processor share is of
/// one core, and its memory in kilobytes, used where `memory_of` has none.
#[cfg(any(target_os = "macos", test))]
fn parse_ps(text: &str, cores: f64, memory_of: impl Fn(u32) -> Option<u64>) -> Vec<Process> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid: u32 = fields.next()?.parse().ok()?;
            let cpu: f64 = fields.next()?.parse().ok()?;
            let kilobytes: u64 = fields.next()?.parse().ok()?;
            let name = program_of(&fields.collect::<Vec<_>>().join(" ")).filter(|name| !name.is_empty())?;
            Some(Process { name, memory: memory_of(pid).unwrap_or(kilobytes * 1024), cpu: cpu / cores })
        })
        .collect()
}

/// Processor time used so far by each process: Linux clock ticks.
#[cfg(target_os = "linux")]
fn cpu_times() -> HashMap<u32, u64> {
    linux_processes().map(|(pid, stat, _)| (pid, stat.ticks)).collect()
}

#[cfg(target_os = "linux")]
fn processes(before: &HashMap<u32, u64>, passed: Duration) -> Vec<Process> {
    // SAFETY: plain queries of the system's constants.
    let (page, tick) = unsafe { (libc::sysconf(libc::_SC_PAGESIZE) as u64, libc::sysconf(libc::_SC_CLK_TCK) as f64) };
    let spent = passed.as_secs_f64() * tick * cores();
    linux_processes()
        .map(|(pid, stat, name)| Process {
            name,
            memory: stat.pages * page,
            cpu: before.get(&pid).map_or(0.0, |&then| stat.ticks.saturating_sub(then) as f64 / spent * 100.0),
        })
        .collect()
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq)]
pub(super) struct Stat {
    pub ticks: u64,
    pub pages: u64,
    pub parent: u32,
    /// Ticks after the computer started: with the number, it tells one process from a later one.
    pub start: u64,
}

/// Processor ticks and memory pages from a line of `/proc/<pid>/stat`.
#[cfg(any(target_os = "linux", test))]
pub(super) fn parse_stat(line: &str) -> Option<Stat> {
    // The name is in brackets and may hold spaces or brackets itself.
    let fields: Vec<&str> = line.get(line.rfind(')')? + 2..)?.split_whitespace().collect();
    let number = |at: usize| fields.get(at)?.parse::<u64>().ok();
    Some(Stat { ticks: number(11)? + number(12)?, pages: number(21)?, parent: number(1)? as u32, start: number(19)? })
}

/// Every process with its numbers and short name, from `/proc`. The name is
/// from `comm`, never the command line, which can hold anything.
#[cfg(target_os = "linux")]
pub(super) fn linux_processes() -> impl Iterator<Item = (u32, Stat, String)> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|entry| {
        let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
        let stat = parse_stat(&std::fs::read_to_string(entry.path().join("stat")).ok()?)?;
        let name = std::fs::read_to_string(entry.path().join("comm")).ok()?.trim().to_string();
        Some((pid, stat, name))
    })
}

/// Windows: the processor time of each process, in units of 100 ns.
#[cfg(windows)]
fn cpu_times() -> HashMap<u32, u64> {
    windows_processes().into_iter().filter_map(|(pid, _, _)| Some((pid, windows_usage(pid)?.0))).collect()
}

#[cfg(windows)]
fn processes(before: &HashMap<u32, u64>, passed: Duration) -> Vec<Process> {
    let spent = passed.as_secs_f64() * 10_000_000.0 * cores();
    windows_processes()
        .into_iter()
        .map(|(pid, _, name)| {
            let (time, memory) = windows_usage(pid).unwrap_or((0, 0));
            let cpu = before.get(&pid).map_or(0.0, |&then| time.saturating_sub(then) as f64 / spent * 100.0);
            Process { name: name.trim_end_matches(".exe").to_string(), memory, cpu }
        })
        .collect()
}

/// Each process: its number, its parent's number and its file name.
#[cfg(windows)]
pub(super) fn windows_processes() -> Vec<(u32, u32, String)> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
    };
    let mut programs = Vec::new();
    // SAFETY: the entry says its own size, and the list is closed after use.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return programs;
        };
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = Process32FirstW(list, &mut entry);
        while found.is_ok() {
            let end = entry.szExeFile.iter().position(|&unit| unit == 0).unwrap_or(entry.szExeFile.len());
            programs.push((entry.th32ProcessID, entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            found = Process32NextW(list, &mut entry);
        }
        let _ = CloseHandle(list);
    }
    programs
}

/// The whole command line of a process, where Windows lets a program of this
/// user look.
#[cfg(windows)]
pub(super) fn windows_command(pid: u32) -> Option<String> {
    use windows::Win32::{
        Foundation::{CloseHandle, UNICODE_STRING},
        System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    /// ProcessCommandLineInformation, from Windows 8.1 on.
    const COMMAND_LINE: u32 = 60;
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQueryInformationProcess(process: *mut std::ffi::c_void, what: u32, into: *mut std::ffi::c_void, room: u32, needed: *mut u32) -> i32;
    }
    // A command line has at most 32767 letters. In u64, so that the text's own
    // description, which comes first, is aligned.
    let mut room = vec![0u64; 8200];
    let bytes = std::mem::size_of_val(room.as_slice()) as u32;
    // SAFETY: Windows writes at most `bytes`, and the process is closed after use.
    let status = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let status = NtQueryInformationProcess(process.0, COMMAND_LINE, room.as_mut_ptr().cast(), bytes, &mut 0);
        let _ = CloseHandle(process);
        status
    };
    if status < 0 {
        return None;
    }
    // SAFETY: on success the description is there, and its text is in `room` too.
    unsafe {
        let text = &*room.as_ptr().cast::<UNICODE_STRING>();
        if text.Buffer.is_null() {
            return None;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(text.Buffer.0, usize::from(text.Length) / 2)))
    }
}

/// A process's processor time and memory in use, where Windows lets a
/// program of this user look.
#[cfg(windows)]
pub(super) fn windows_usage(pid: u32) -> Option<(u64, u64)> {
    use windows::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        size: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged_pool: usize,
        quota_paged_pool: usize,
        quota_peak_non_paged_pool: usize,
        quota_non_paged_pool: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn K32GetProcessMemoryInfo(process: *mut std::ffi::c_void, counters: *mut Counters, size: u32) -> i32;
    }
    let ticks = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    // SAFETY: the handle is closed after use, and each struct is the size the
    // call is told.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut created, mut ended, mut kernel, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let timed = GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user).is_ok();
        let size = std::mem::size_of::<Counters>() as u32;
        let mut counters = Counters { size, ..Default::default() };
        let measured = K32GetProcessMemoryInfo(process.0, &mut counters, size) != 0;
        let _ = CloseHandle(process);
        timed.then(|| (ticks(kernel) + ticks(user), if measured { counters.working_set as u64 } else { 0 }))
    }
}

// --- System --------------------------------------------------------------------------

fn uptime(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3_600 % 24, seconds / 60 % 60);
    match days {
        0 => format!("{hours} h {minutes} min"),
        1 => format!("1 day {hours} h"),
        _ => format!("{days} days {hours} h"),
    }
}

/// `PRETTY_NAME` from `/etc/os-release`.
#[cfg(any(target_os = "linux", test))]
fn parse_os_release(text: &str) -> Option<String> {
    let line = text.lines().find(|line| line.starts_with("PRETTY_NAME="))?;
    Some(line["PRETTY_NAME=".len()..].trim_matches('"').to_string())
}

#[cfg(target_os = "linux")]
fn system() -> String {
    let read = |path: &str| std::fs::read_to_string(path).map(|text| text.trim().to_string()).ok();
    let name = read("/etc/os-release").and_then(|text| parse_os_release(&text)).unwrap_or_else(|| "Linux".into());
    let kernel = read("/proc/sys/kernel/osrelease").unwrap_or_default();
    let mut text = format!("System: {name}, Linux {kernel}");
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktop.contains("GNOME") {
        let version = std::process::Command::new("gnome-shell")
            .arg("--version")
            .output()
            .ok()
            .map(|done| String::from_utf8_lossy(&done.stdout).trim().trim_start_matches("GNOME Shell ").to_string())
            .filter(|version| !version.is_empty());
        text.push_str(&format!(", GNOME {}", version.unwrap_or_default()).trim_end().to_string());
    } else if !desktop.is_empty() {
        text.push_str(&format!(", {desktop}"));
    }
    if let Ok(session) = std::env::var("XDG_SESSION_TYPE") {
        text.push_str(&format!(" on {}", if session == "wayland" { "Wayland" } else { "X11" }));
    }
    let vendor = read("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    // Lenovo keeps the name people know in the version, and a part number in the name.
    let model = read("/sys/class/dmi/id/product_version")
        .filter(|version| version.chars().any(char::is_alphabetic) && !version.eq_ignore_ascii_case("none"))
        .or_else(|| read("/sys/class/dmi/id/product_name"))
        .unwrap_or_default();
    let processor = read("/proc/cpuinfo")
        .and_then(|info| info.lines().find(|line| line.starts_with("model name"))?.split(':').nth(1).map(|name| name.trim().to_string()))
        .unwrap_or_default();
    text.push_str(&format!(".\nComputer: {vendor} {model}, {processor}, {} threads.", cores()));
    if let Some(seconds) = read("/proc/uptime").and_then(|up| up.split('.').next()?.parse().ok()) {
        text.push_str(&format!("\nOn for {} since it was started.", uptime(seconds)));
    }
    text
}

/// `ProductName`, `ProductVersion` and `BuildVersion` from the Mac's `sw_vers`.
#[cfg(any(target_os = "macos", test))]
fn parse_sw_vers(text: &str) -> String {
    let value = |name: &str| {
        text.lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split(':').nth(1))
            .map(|value| value.trim().to_string())
            .unwrap_or_default()
    };
    format!("{} {} ({})", value("ProductName"), value("ProductVersion"), value("BuildVersion"))
}

#[cfg(target_os = "macos")]
fn system() -> String {
    let mut text = format!("System: {}", output("sw_vers", &[]).map(|text| parse_sw_vers(&text)).unwrap_or_else(|| "macOS".into()));
    let model = output("sysctl", &["-n", "hw.model"]).unwrap_or_default();
    let processor = output("sysctl", &["-n", "machdep.cpu.brand_string"]).unwrap_or_default();
    text.push_str(&format!(".\nComputer: {}, {}, {} cores.", model.trim(), processor.trim(), cores()));
    let booted = output("sysctl", &["-n", "kern.boottime"])
        .and_then(|text| text.split("sec = ").nth(1)?.split(',').next()?.trim().parse::<u64>().ok());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| now.as_secs());
    if let Some(booted) = booted.filter(|&booted| booted <= now) {
        text.push_str(&format!("\nOn for {} since it was started.", uptime(now - booted)));
    }
    text
}

#[cfg(windows)]
fn system() -> String {
    use windows::Win32::System::SystemInformation::GetTickCount64;
    use windows_registry::LOCAL_MACHINE;
    let value = |key: &str, name: &str| LOCAL_MACHINE.open(key).ok()?.get_string(name).ok();
    const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = value(VERSION, "CurrentBuild").unwrap_or_default();
    let mut name = value(VERSION, "ProductName").unwrap_or_else(|| "Windows".into());
    // Windows 11 still calls itself Windows 10 there.
    if build.parse::<u32>().is_ok_and(|build| build >= 22_000) {
        name = name.replace("Windows 10", "Windows 11");
    }
    let release = value(VERSION, "DisplayVersion").unwrap_or_default();
    let mut text = format!("System: {name} {release} (build {build})");
    const BIOS: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
    let computer = format!(
        "{} {}",
        value(BIOS, "SystemManufacturer").unwrap_or_default(),
        value(BIOS, "SystemProductName").unwrap_or_default()
    );
    let processor = value(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default();
    text.push_str(&format!(".\nComputer: {}, {}, {} threads.", computer.trim(), processor.trim(), cores()));
    // SAFETY: an argument-free query.
    let up = unsafe { GetTickCount64() } / 1000;
    text.push_str(&format!("\nOn for {} since it was started.", uptime(up)));
    text
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn system() -> String {
    std::env::consts::OS.to_string()
}

// --- Drivers -------------------------------------------------------------------------

/// A Mac's added drivers and system extensions, from `systemextensionsctl list`.
#[cfg(any(target_os = "macos", test))]
fn parse_system_extensions(text: &str) -> Vec<String> {
    let mut kind = "extension";
    let mut found = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("--- ") {
            kind = match name.split_whitespace().next().unwrap_or_default() {
                "com.apple.system_extension.driver_extension" => "driver",
                "com.apple.system_extension.cmio" => "camera",
                "com.apple.system_extension.network_extension" => "network",
                "com.apple.system_extension.endpoint_security" => "security",
                _ => "extension",
            };
            continue;
        }
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        let [.., id, name, state] = fields[..] else { continue };
        // The line that names the columns.
        if state == "[state]" {
            continue;
        }
        let Some(state) = state.strip_prefix('[').and_then(|state| state.strip_suffix(']')) else { continue };
        // "32.0.4/20197751539": the version people know, then the build.
        let version = id.split_once('(').map(|(_, version)| version.trim_end_matches(')').split('/').next().unwrap_or_default()).unwrap_or_default();
        let state = match state {
            "activated enabled" => "on",
            "activated waiting for user" => "waiting for the person to allow it in System Settings",
            "activated disabled" => "switched off",
            state if state.starts_with("terminated") => "removed at the next restart",
            state => state,
        };
        found.push(format!("{name} {version} ({kind}, {state})"));
    }
    found
}

/// Kernel extensions that are not Apple's, from `kmutil showloaded --list-only`.
#[cfg(any(target_os = "macos", test))]
fn parse_kernel_extensions(text: &str) -> Vec<String> {
    let named = text.lines().filter_map(|line| {
        let (before, after) = line.split_once(" (")?;
        let id = before.split_whitespace().last()?;
        (id.contains('.') && !id.starts_with("com.apple.")).then(|| format!("{id} {}", after.split(')').next().unwrap_or_default()))
    });
    named.collect()
}

#[cfg(target_os = "macos")]
fn drivers() -> Result<String> {
    let version = output("sw_vers", &["-productVersion"]).unwrap_or_default();
    let mut text = format!(
        "Drivers for this Mac's own parts come with macOS and are updated with it (macOS {} now); there are none to update one by one.",
        version.trim()
    );
    let graphics = output("system_profiler", &["SPDisplaysDataType", "-detailLevel", "mini"]).unwrap_or_default();
    let value = |name: &str| graphics.lines().find_map(|line| line.trim().strip_prefix(name)).map(str::trim);
    if let Some(chip) = value("Chipset Model:") {
        text.push_str(&format!("\nGraphics: {chip}{}.", value("Metal Support:").map(|metal| format!(", {metal}")).unwrap_or_default()));
    }
    // Either can be missing on some Mac, which is not the same as none added.
    let extensions = output("systemextensionsctl", &["list"]).map(|text| parse_system_extensions(&text));
    let kernel = output("kmutil", &["showloaded", "--list-only"]).map(|text| parse_kernel_extensions(&text));
    let mut unread = Vec::new();
    let mut added = Vec::new();
    for (list, called) in [(extensions, "system extensions"), (kernel, "kernel extensions")] {
        match list {
            Some(list) => added.extend(list),
            None => unread.push(called),
        }
    }
    let names_in = |folder: &str, end: &str| -> Vec<String> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries.filter_map(|entry| entry.file_name().to_string_lossy().strip_suffix(end).map(str::to_string)).collect()
    };
    added.extend(names_in("/Library/Audio/Plug-Ins/HAL", ".driver").into_iter().map(|name| format!("{name} (sound)")));
    text.push_str(&if added.is_empty() { "\nAdded by other makers: none.".to_string() } else { format!("\nAdded by other makers: {}.", added.join("; ")) });
    if !unread.is_empty() {
        text.push_str(&format!("\nCould not be read: {}.", unread.join(", ")));
    }
    Ok(text)
}

/// The parts people ask about, each with its driver, from `lspci -k`.
#[cfg(any(target_os = "linux", test))]
fn parse_lspci(text: &str) -> Vec<String> {
    let kinds = [
        ("VGA compatible controller", "Graphics"),
        ("3D controller", "Graphics"),
        ("Display controller", "Graphics"),
        ("Audio device", "Sound"),
        ("Multimedia audio controller", "Sound"),
        ("Ethernet controller", "Network cable"),
        ("Network controller", "Wi-Fi"),
        ("Non-Volatile memory controller", "SSD"),
        ("SD Host controller", "Card reader"),
    ];
    let mut found: Vec<(String, Option<String>)> = Vec::new();
    let mut is_shown = false;
    for line in text.lines() {
        if line.starts_with(char::is_whitespace) {
            if let (true, Some(driver), Some(last)) = (is_shown, line.trim().strip_prefix("Kernel driver in use:"), found.last_mut()) {
                last.1 = Some(driver.trim().to_string());
            }
            continue;
        }
        // "00:02.0 VGA compatible controller: Intel Corporation UHD Graphics (rev 02)"
        let part = line.split_once(' ').and_then(|(_, rest)| rest.split_once(": "));
        let kind = part.and_then(|(class, _)| kinds.iter().find(|(name, _)| class.starts_with(name)));
        is_shown = kind.is_some();
        if let (Some((_, kind)), Some((_, name))) = (kind, part) {
            found.push((format!("{kind}: {}", name.split(" (rev").next().unwrap_or(name)), None));
        }
    }
    let said = found.into_iter().map(|(name, driver)| match driver {
        Some(driver) => format!("{name}, driver {driver}"),
        None => format!("{name}, NO driver in use"),
    });
    said.collect()
}

#[cfg(target_os = "linux")]
fn drivers() -> Result<String> {
    let read = |path: &str| std::fs::read_to_string(path).map(|text| text.trim().to_string()).ok();
    let kernel = read("/proc/sys/kernel/osrelease").unwrap_or_default();
    let mut text = format!("Most drivers come with the Linux kernel and are updated with it (kernel {kernel} now).");
    if let Some(version) = read("/sys/module/nvidia/version") {
        text.push_str(&format!("\nNVIDIA's own driver: {version}."));
    }
    match output("lspci", &["-k"]) {
        Some(listed) => text.extend(parse_lspci(&listed).iter().map(|part| format!("\n{part}."))),
        None => text.push_str("\nThe parts and their drivers could not be read: the lspci program is missing."),
    }
    Ok(text)
}

/// Windows keeps each driver's name, maker, version and date in the registry,
/// under the class of its device.
#[cfg(windows)]
fn drivers() -> Result<String> {
    use windows_registry::LOCAL_MACHINE;
    const CLASSES: [(&str, &str); 6] = [
        ("Graphics", "{4d36e968-e325-11ce-bfc1-08002be10318}"),
        ("Sound", "{4d36e96c-e325-11ce-bfc1-08002be10318}"),
        ("Network", "{4d36e972-e325-11ce-bfc1-08002be10318}"),
        ("Bluetooth", "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}"),
        ("Camera", "{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}"),
        ("Printer", "{4d36e979-e325-11ce-bfc1-08002be10318}"),
    ];
    let mut lines: Vec<String> = Vec::new();
    for (kind, class) in CLASSES {
        let Ok(class) = LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Control\Class\{class}")) else { continue };
        let Ok(names) = class.keys() else { continue };
        for name in names.filter(|name| name.chars().all(|c| c.is_ascii_digit())) {
            let Ok(driver) = class.open(&name) else { continue };
            let value = |name: &str| driver.get_string(name).unwrap_or_default();
            let (what, maker) = (value("DriverDesc"), value("ProviderName"));
            // Windows' own network parts are not devices: "WAN Miniport (IP)".
            if what.is_empty() || (maker == "Microsoft" && ["Network", "Bluetooth"].contains(&kind)) {
                continue;
            }
            let line = format!("{kind}: {what}, driver {} of {} ({maker})", value("DriverVersion"), value("DriverDate"));
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    if lines.is_empty() {
        return Err(anyhow!("The drivers could not be read."));
    }
    Ok(format!("The drivers Windows has installed, dates as month-day-year. Some may be for devices no longer connected.\n{}", lines.join("\n")))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn drivers() -> Result<String> {
    Err(anyhow!("The drivers can't be read on this system."))
}

// --- Loudio's own files --------------------------------------------------------------

/// What a folder of Loudio's holds, in words.
fn what_it_is(name: &str) -> Option<&'static str> {
    Some(match name {
        "runtime/models" => "Speech, rewriting and translation models",
        "runtime/python-venv" => "Python tools for the older speech engine",
        "runtime/voice" => "The read-aloud voice",
        "runtime/llama" => "The rewrite engine (llama.cpp)",
        "runtime/speakers" => "The speaker-labels model",
        "runtime/tools" => "Speech tools Loudio downloaded",
        "notes" => "Meeting notes and their recordings",
        "history" => "History",
        "logs" => "Logs",
        "chats" => "Chats",
        "documents" => "Documents made in Chat",
        "projects" => "Code's projects",
        "examples" => "Training examples",
        _ => return None,
    })
}

/// Bytes in a folder and all within it. Links are not followed.
pub(super) fn bytes_in(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|entry| bytes_in(&entry.path())).sum()
}

fn loudio(app: &AppHandle) -> Result<String> {
    let data = crate::paths::app_data_dir(app)?;
    let mut parts: Vec<(String, u64)> = Vec::new();
    let mut add = |name: String, bytes: u64| {
        let named = what_it_is(&name).map_or_else(|| "The window's own data and other small files".to_string(), str::to_string);
        match parts.iter_mut().find(|(was, _)| *was == named) {
            Some((_, total)) => *total += bytes,
            None => parts.push((named, bytes)),
        }
    };
    for entry in std::fs::read_dir(&data)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "runtime" {
            for inner in std::fs::read_dir(entry.path())?.flatten() {
                add(format!("runtime/{}", inner.file_name().to_string_lossy()), bytes_in(&inner.path()));
            }
        } else {
            add(name, bytes_in(&entry.path()));
        }
    }
    if let Ok(cache) = app.path().app_cache_dir() {
        add("cache".into(), bytes_in(&cache));
    }
    parts.retain(|(_, bytes)| *bytes >= 1_000_000);
    parts.sort_by(|a, b| b.1.cmp(&a.1));
    let total: u64 = parts.iter().map(|(_, bytes)| bytes).sum();
    let mut text = format!("Loudio's own files take {} in all:\n", size(total));
    for (name, bytes) in parts {
        text.push_str(&format!("- {name}: {}\n", size(bytes)));
    }
    Ok(text.trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_what_the_computer_is_looks_at_it() {
        for asked in ["What system is this?", "Which Mac is this?", "what computer do I have"] {
            assert_eq!(topics_in(asked), ["system"], "{asked}");
        }
        assert!(topics_in("What is a good filing system?").is_empty());
        for asked in ["Can you clean my build folders?", "How big are my Rust builds?", "Delete the .next folder"] {
            assert!(asks_for_builds(asked) && topics_in(asked).contains(&"disk"), "{asked}");
        }
        assert!(!asks_for_builds("Help me build a shelf") && !asks_for_builds("What should I build next?"));
    }

    #[test]
    fn a_folder_left_out_is_not_counted() {
        let home = std::env::temp_dir().join(format!("loudio-left-out-{}", std::process::id()));
        std::fs::create_dir_all(home.join("cloud")).unwrap();
        std::fs::create_dir_all(home.join("own")).unwrap();
        std::fs::write(home.join("cloud/a"), [1; 10_000]).unwrap();
        std::fs::write(home.join("own/b"), [1; 10_000]).unwrap();
        let disk = device(&std::fs::metadata(&home).unwrap());
        let out = [LeftOut { path: home.join("cloud"), called: "cloud drives" }];
        let counted = count_in(&home, disk, Instant::now() + Duration::from_secs(5), &out);
        std::fs::remove_dir_all(&home).unwrap();
        assert_eq!(counted.iter().map(|counted| counted.name.as_str()).collect::<Vec<_>>(), ["own"]);
    }

    #[test]
    fn folders_the_mac_would_ask_about_are_named_and_not_counted() {
        assert_eq!(left_out_words(&[]), "");
        let out = |path: &str, called| LeftOut { path: path.into(), called };
        let said = left_out_words(&[out("/Users/a/Documents", "Documents"), out("/Users/a/Desktop", "Desktop")]);
        assert!(said.contains("Documents, Desktop"), "{said}");
    }

    #[test]
    fn figures_are_rounded_for_people() {
        assert_eq!(size(6_340_000_000), "6.3 GB");
        assert_eq!(size(820_400_000), "820 MB");
        assert_eq!(size(8_192), "less than 1 MB");
        assert_eq!(size(0), "0 MB");
        assert_eq!(percent(3, 4), 75);
        assert_eq!(memory_size(8 << 30), "8 GB");
        assert_eq!(memory_size(6_450 << 20), "6.3 GB");
        assert_eq!(memory_size(512 << 20), "512 MB");
        assert_eq!(percent(1, 0), 0);
        assert_eq!(uptime(3 * 3_600 + 12 * 60), "3 h 12 min");
        assert_eq!(uptime(2 * 86_400 + 5 * 3_600), "2 days 5 h");
    }

    #[test]
    fn linux_memory_is_read() {
        let info = "MemTotal:       15528000 kB\nMemFree:          444000 kB\nMemAvailable:    6300000 kB\n\
                    SwapTotal:      11800000 kB\nSwapFree:        8700000 kB\n";
        let memory = parse_meminfo(info).unwrap();
        assert_eq!(memory.swap_used, 3_100_000 * 1024);
        assert_eq!(
            memory.describe(),
            "Memory: 15 GB in all, 6 GB available (59% in use). Swap, used when memory runs short: 3 GB of 11 GB in use."
        );
    }

    #[test]
    fn mac_memory_is_read() {
        let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:      10000.\n\
                  Pages active:    50000.\nPages inactive:  20000.\nPages speculative:  1000.\nPages purgeable:  500.\n";
        assert_eq!(parse_vm_stat(vm), Some(31_500 * 16_384));
        assert_eq!(parse_swap_usage("total = 2048.00M  used = 1186.25M  free = 861.75M  (encrypted)"), Some((2_048_000_000, 1_186_250_000)));
    }

    #[test]
    fn a_linux_battery_is_read() {
        let folder = std::env::temp_dir().join(format!("loudio-power-{}", std::process::id()));
        let write = |supply: &str, file: &str, text: &str| {
            std::fs::create_dir_all(folder.join(supply)).unwrap();
            std::fs::write(folder.join(supply).join(file), text).unwrap();
        };
        write("BAT0", "type", "Battery\n");
        write("BAT0", "capacity", "82\n");
        write("BAT0", "status", "Charging\n");
        write("ACAD", "type", "Mains\n");
        write("ACAD", "online", "1\n");
        let battery = read_power_supplies(&folder).unwrap();
        assert_eq!(battery.describe(), "Battery: 82%, charging.");
        write("BAT0", "status", "Discharging\n");
        write("ACAD", "online", "0\n");
        assert_eq!(read_power_supplies(&folder).unwrap().describe(), "Battery: 82%, running on battery.");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_mac_battery_is_read() {
        let on_battery = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=4653155)\t64%; discharging; 3:12 remaining present: true\n";
        assert_eq!(parse_pmset(on_battery).unwrap().describe(), "Battery: 64%, running on battery, about 3:12 left.");
        let full = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=4653155)\t100%; charged; 0:00 remaining present: true\n";
        assert_eq!(parse_pmset(full).unwrap().describe(), "Battery: 100%, full, plugged in.");
    }

    #[test]
    fn a_process_line_is_read_whatever_its_name() {
        let line = "1234 (Web Content (2)) S 1 1234 1234 0 -1 4194560 100 0 0 0 250 50 0 0 20 0 30 0 5000 900000000 20000 18446744073709551615";
        assert_eq!(parse_stat(line), Some(Stat { ticks: 300, pages: 20_000, parent: 1, start: 5000 }));
        let processes = parse_ps("  412  12.0  204800 /Applications/Google Chrome.app/Contents/MacOS/Google Chrome\n   88   0.0    1024 /usr/sbin/cfprefsd\n", 8.0, |_| None);
        assert_eq!(processes[0].name, "Google Chrome");
        assert_eq!((processes[0].memory, processes[0].cpu), (204_800 * 1024, 1.5));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_macs_memory_is_what_activity_monitor_gives() {
        let before = mac_memory(std::process::id()).unwrap();
        let held = std::hint::black_box(vec![1u8; 80_000_000]);
        let now = mac_memory(std::process::id()).unwrap();
        assert!(held.len() == 80_000_000 && now > before + 60_000_000, "{before} {now}");
        assert_eq!(mac_memory(1), None);
    }

    #[test]
    fn processes_of_a_program_are_counted_together() {
        let process = |name: &str, memory: u64, cpu: f64| Process { name: name.into(), memory, cpu };
        let programs = by_program(vec![
            process("chrome", 1_000_000_000, 2.0),
            process("chrome", 1_500_000_000, 1.6),
            process("rustc", 1_300_000_000, 60.0),
            process("bash", 5_000_000, 0.0),
        ]);
        let text = describe_programs(programs, 4);
        assert_eq!(
            text,
            "4 processes are running.\nUsing the most memory:\n- chrome (2 processes): 2.5 GB\n- rustc: 1.3 GB\n- bash: 5 MB\n\
             Using the most of the processor, all cores together, just now:\n- rustc: 60%\n- chrome (2 processes): 4%"
        );
    }

    #[test]
    fn system_names_are_read() {
        assert_eq!(parse_os_release("NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\n").as_deref(), Some("Ubuntu 26.04.1 LTS"));
        assert_eq!(parse_sw_vers("ProductName:\t\tmacOS\nProductVersion:\t\t15.2\nBuildVersion:\t\t24C101\n"), "macOS 15.2 (24C101)");
    }

    /// What Chat is told about this computer: `cargo test shows_this_computer -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn shows_this_computer() {
        println!("{}", read_memory().map(|memory| memory.describe()).unwrap_or_default());
        println!("{}", read_battery().map(|battery| battery.describe()).unwrap_or_else(|| "No battery.".into()));
        println!("{}", system());
        println!("{}", programs().await.unwrap());
        let started = Instant::now();
        println!("{}", what_takes_space(&dirs_home()));
        println!("Counted in {:.1} s", started.elapsed().as_secs_f64());
    }

    fn dirs_home() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap())
    }

    #[test]
    fn loudio_folders_have_names() {
        assert_eq!(what_it_is("runtime/voice"), Some("The read-aloud voice"));
        assert_eq!(what_it_is("WebKitCache"), None);
    }

    #[test]
    fn what_takes_space_is_counted_and_told() {
        let home = std::env::temp_dir().join(format!("loudio-space-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for (file, bytes) in [("Videos/trip/a.mp4", 3 * 4096), ("Videos/b.mp4", 2 * 4096), ("Music/c.mp3", 4096)] {
            let path = home.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![1u8; bytes]).unwrap();
        }
        // A disk image that says it is big and holds nothing takes nothing. Windows
        // writes out such a file in full, so it is tried only where it stays empty.
        #[cfg(unix)]
        std::fs::File::create(home.join("disk.img")).unwrap().set_len(50_000_000_000).unwrap();
        let disk = device(&std::fs::metadata(&home).unwrap());
        let deadline = Instant::now() + COUNTING;
        let (bytes, finished) = bytes_until(&home, disk, deadline);
        assert!(finished && (6 * 4096..1_000_000).contains(&bytes), "{bytes}");
        let counted = count_in(&home, disk, deadline, &[]);
        assert_eq!(counted[0].name, "Videos");
        #[cfg(unix)]
        assert!(counted.iter().any(|counted| counted.name == "disk.img" && counted.bytes < 1_000_000));
        // Out of time, a count says so.
        assert!(!bytes_until(&home, disk, Instant::now()).1);
        let _ = std::fs::remove_dir_all(&home);
        let counted = |name: &str, bytes: u64, finished: bool| Counted { name: name.into(), bytes, finished };
        let folders = vec![
            (counted("Videos", 500_000_000, true), vec![counted("trip", 300_000_000, true), counted("b.mp4", 200_000_000, true)]),
            (counted("Music", 150_000_000, false), Vec::new()),
        ];
        let apps = vec![("Snap".to_string(), vec![counted("firefox", 250_000_000, true)])];
        assert_eq!(
            space_words(&folders, &apps),
            "What takes the most space in the home folder:\n- Videos: 500 MB (within it: trip: 300 MB, b.mp4: 200 MB)\n\
             - Music: more than 150 MB\nApps installed with Snap, the biggest: firefox: 250 MB\n\
             \"More than\" means counting stopped there: there was too much to count in time."
        );
    }

    #[test]
    fn snap_versions_are_counted_together() {
        let folder = std::env::temp_dir().join(format!("loudio-snaps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for (file, bytes) in [("firefox_10.snap", 3 * 4096), ("firefox_11.snap", 4 * 4096), ("core22_9.snap", 5 * 4096)] {
            std::fs::write(folder.join(file), vec![1u8; bytes]).unwrap();
        }
        let apps = count_apps(&folder, Instant::now() + COUNTING);
        assert_eq!(apps.iter().map(|app| app.name.as_str()).collect::<Vec<_>>(), ["firefox", "core22"]);
        assert!(apps[0].bytes >= 7 * 4096);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn questions_about_the_computer_are_spotted() {
        let asked = |text: &str| topics_in(text);
        assert_eq!(
            asked("You can tell me about this system. What is its operating system? And how much storage is left?"),
            ["disk", "system"]
        );
        assert_eq!(asked("Can you tell me about this system? What is it?"), ["system"]);
        assert_eq!(asked("Why is my laptop so slow?"), ["programs"]);
        assert_eq!(asked("How much RAM is free, and is the battery charging?"), ["memory", "battery"]);
        assert_eq!(asked("How much space do Loudio’s files take?"), ["disk", "loudio"]);
        assert_eq!(asked("Please clean up what you can"), ["disk", "loudio"]);
        assert_eq!(asked("Empty the trash and clear the browser cache"), ["disk"]);
        assert_eq!(asked("Clean Loudio's files"), ["loudio"]);
        assert_eq!(asked("Which version of Ubuntu am I running?"), ["system"]);
        assert_eq!(asked("Do I have enough room to download a 20 GB game?"), ["disk"]);
        assert_eq!(asked("My computer feels full, can you check?"), ["disk"]);
        assert_eq!(asked("What can be cleaned on my computer?"), ["disk", "loudio"]);
        assert_eq!(asked("Can you tell me which program is taking up my space so I can at least fix that?"), ["disk"]);
        assert_eq!(asked("Which program is using the most?"), ["programs"]);
        // Nothing about the computer, or words that only look like it.
        for text in ["Hi there, tell me about yourself.", "What is in your memory about me?", "I'm running late", "Close the door"] {
            assert!(asked(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn asked_about_drivers_or_to_scan_all_of_it() {
        assert_eq!(topics_in("Which graphics driver do I have?"), ["drivers"]);
        assert_eq!(topics_in("Show me the driver information"), ["drivers"]);
        assert_eq!(topics_in("Scan my system"), ["system", "disk", "memory", "drivers"]);
        assert_eq!(topics_in("Please check the computer"), ["system", "disk", "memory", "drivers"]);
        for text in ["The taxi driver was late", "Who was the best racing driver?", "Check my spelling", "How do I get a driver's licence?"] {
            assert!(topics_in(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn reads_what_a_mac_says_of_extensions() {
        let text = "2 extension(s)\n--- com.apple.system_extension.cmio (Go to 'System Settings')\nenabled\tactive\tteamID\tbundleID (version)\tname\t[state]\n\
            *\t*\tAAAA\tcom.example.camera (32.0.4/2019)\tExample Camera\t[activated enabled]\n\
            --- com.apple.system_extension.driver_extension\n\t*\tBBBB\tcom.example.disk (2.6/460)\tExample Disk\t[activated waiting for user]\n";
        assert_eq!(
            parse_system_extensions(text),
            ["Example Camera 32.0.4 (camera, on)", "Example Disk 2.6 (driver, waiting for the person to allow it in System Settings)"]
        );
        let kernel = "Index Refs Address Size Wired Name (Version) UUID <Linked Against>\n\
            1 9 0 0x1 0x1 com.apple.kpi.bsd (27.2.0) A <>\n  2 0 0 0x1 0x1 com.example.driver (1.2) B <1>\n";
        assert_eq!(parse_kernel_extensions(kernel), ["com.example.driver 1.2"]);
    }

    #[test]
    fn reads_each_part_and_its_driver_on_linux() {
        let text = "00:00.0 Host bridge: Intel Corporation Device 9a14\n\
            00:02.0 VGA compatible controller: Intel Corporation Iris Xe (rev 01)\n\tSubsystem: Lenovo\n\tKernel driver in use: i915\n\tKernel modules: i915, xe\n\
            00:14.3 Network controller: Intel Corporation Wi-Fi 6 (rev 20)\n\tKernel modules: iwlwifi\n\
            00:1f.0 ISA bridge: Intel Corporation Device a082\n\tKernel driver in use: lpc\n";
        assert_eq!(parse_lspci(text), ["Graphics: Intel Corporation Iris Xe, driver i915", "Wi-Fi: Intel Corporation Wi-Fi 6, NO driver in use"]);
    }

}
