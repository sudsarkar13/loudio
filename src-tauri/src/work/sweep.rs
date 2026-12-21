//! The computer's caches and the Bin, for Chat to clean. Only folders on a
//! known list per system are offered, each with its own rule: a browser's
//! cache only while that browser is closed, logs and temporary files only when
//! old. Nothing changed in the last 10 minutes is offered, links are never
//! followed, and what is cleaned is deleted for good.

use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{Instant, UNIX_EPOCH},
};

use anyhow::{anyhow, Result};

use super::computer::{running_names, taken};

const DAY_MS: u64 = 86_400_000;
/// Anything changed this recently may be in use.
const RECENT_MS: u64 = 10 * 60_000;

/// A folder that only holds what programs can make again.
pub struct Known {
    pub id: &'static str,
    /// In words, as the card says it.
    pub name: &'static str,
    /// From the home folder (`~/`) or, on Windows, `%LOCALAPPDATA%/` and
    /// `%APPDATA%/`. A `*` stands for any one folder, such as a browser profile,
    /// and `*.ShipIt` for one whose name ends so.
    places: &'static [&'static str],
    /// Programs that use the folder: while one runs, it is left alone. A running
    /// program matches by its whole name, or the start of it before a space or a
    /// dash ("google chrome helper", "firefox-bin"), in any case. Helpers other
    /// programs bring along, such as Electron's `chrome_crashpad_handler`, are
    /// not the program.
    closed: &'static [&'static str],
    /// Only files older than this many days are cleaned; 0 means all of it.
    older_days: u64,
}

const fn known(id: &'static str, name: &'static str, places: &'static [&'static str], closed: &'static [&'static str], older_days: u64) -> Known {
    Known { id, name, places, closed, older_days }
}

#[cfg(target_os = "linux")]
pub const KNOWN: &[Known] = &[
    known("thumbnails", "the picture previews (thumbnails)", &["~/.cache/thumbnails"], &[], 0),
    known(
        "chrome",
        "Google Chrome's caches and crash reports",
        &[
            "~/.cache/google-chrome",
            "~/.config/google-chrome/*/GPUCache",
            "~/.config/google-chrome/*/DawnGraphiteCache",
            "~/.config/google-chrome/*/DawnWebGPUCache",
            "~/.config/google-chrome/GrShaderCache",
            "~/.config/google-chrome/ShaderCache",
            "~/.config/google-chrome/GraphiteDawnCache",
            "~/.config/google-chrome/GPUPersistentCache",
            "~/.config/google-chrome/component_crx_cache",
            "~/.config/google-chrome/Crash Reports/completed",
            "~/.config/google-chrome/Crash Reports/pending",
            "~/.config/google-chrome/Crash Reports/new",
            "~/.config/google-chrome/Crash Reports/attachments",
        ],
        &["chrome"],
        0,
    ),
    known("chromium", "Chromium's cache", &["~/.cache/chromium", "~/snap/chromium/common/.cache/chromium"], &["chromium", "chrome"], 0),
    known("firefox", "Firefox's cache", &["~/.cache/mozilla/firefox", "~/snap/firefox/common/.cache/mozilla/firefox"], &["firefox"], 0),
    known("brave", "Brave's cache", &["~/.cache/BraveSoftware"], &["brave"], 0),
    known("edge", "Microsoft Edge's cache", &["~/.cache/microsoft-edge"], &["msedge"], 0),
    known(
        "vscode",
        "VS Code's caches",
        &[
            "~/.config/Code/Cache",
            "~/.config/Code/CachedData",
            "~/.config/Code/Code Cache",
            "~/.config/Code/GPUCache",
            "~/.config/Code/CachedExtensionVSIXs",
        ],
        &["code"],
        0,
    ),
    known("pip", "pip's download cache", &["~/.cache/pip"], &["pip"], 0),
    known("npm", "npm's download cache", &["~/.npm/_cacache"], &["npm"], 0),
    known("yarn", "Yarn's download cache", &["~/.cache/yarn"], &["yarn"], 0),
    known("go", "Go's build cache", &["~/.cache/go-build"], &["go"], 0),
    known("uv", "uv's download cache (Python)", &["~/.cache/uv"], &["uv", "uvx"], 0),
    known("cargo", "Rust's download cache", &["~/.cargo/registry/cache", "~/.cargo/registry/src"], &["cargo", "rustc"], 0),
    known("gradle", "Gradle's download cache", &["~/.gradle/caches"], &["gradle", "java"], 0),
];

#[cfg(target_os = "macos")]
pub const KNOWN: &[Known] = &[
    known(
        "chrome",
        "Google Chrome's caches and crash reports",
        &[
            "~/Library/Caches/Google/Chrome",
            "~/Library/Application Support/Google/Chrome/*/GPUCache",
            "~/Library/Application Support/Google/Chrome/*/DawnGraphiteCache",
            "~/Library/Application Support/Google/Chrome/*/DawnWebGPUCache",
            "~/Library/Application Support/Google/Chrome/GrShaderCache",
            "~/Library/Application Support/Google/Chrome/ShaderCache",
            "~/Library/Application Support/Google/Chrome/GraphiteDawnCache",
            "~/Library/Application Support/Google/Chrome/component_crx_cache",
            "~/Library/Application Support/Google/Chrome/Crashpad/completed",
            "~/Library/Application Support/Google/Chrome/Crashpad/pending",
            "~/Library/Application Support/Google/Chrome/Crashpad/new",
        ],
        &["google chrome"],
        0,
    ),
    known("firefox", "Firefox's cache", &["~/Library/Caches/Firefox"], &["firefox"], 0),
    known("brave", "Brave's cache", &["~/Library/Caches/BraveSoftware"], &["brave browser"], 0),
    known("edge", "Microsoft Edge's cache", &["~/Library/Caches/Microsoft Edge"], &["microsoft edge"], 0),
    known(
        "vscode",
        "VS Code's caches",
        &[
            "~/Library/Application Support/Code/Cache",
            "~/Library/Application Support/Code/CachedData",
            "~/Library/Application Support/Code/Code Cache",
            "~/Library/Application Support/Code/GPUCache",
            "~/Library/Application Support/Code/CachedExtensionVSIXs",
        ],
        &["code", "electron"],
        0,
    ),
    known("pip", "pip's download cache", &["~/Library/Caches/pip"], &[], 0),
    known("npm", "npm's download cache", &["~/.npm/_cacache"], &["npm"], 0),
    known("yarn", "Yarn's download cache", &["~/Library/Caches/Yarn"], &[], 0),
    known("uv", "uv's download cache (Python)", &["~/.cache/uv"], &["uv", "uvx"], 0),
    known("cargo", "Rust's download cache", &["~/.cargo/registry/cache", "~/.cargo/registry/src"], &["cargo", "rustc"], 0),
    known("gradle", "Gradle's download cache", &["~/.gradle/caches"], &["gradle", "java"], 0),
    known("go", "Go's build cache", &["~/Library/Caches/go-build"], &["go"], 0),
    known("deno", "Deno's download cache", &["~/Library/Caches/deno"], &["deno"], 0),
    known("cocoapods", "CocoaPods' download cache", &["~/Library/Caches/CocoaPods"], &["pod"], 0),
    known("xcode", "Xcode's build files", &["~/Library/Developer/Xcode/DerivedData"], &["xcode", "xcodebuild"], 0),
    // Apps built on Electron keep each update they downloaded, long after it
    // was installed: 1.4 GB of VS Code's on the first Mac this was tried on.
    known("updates", "updates that apps downloaded and already installed", &["~/Library/Caches/*.ShipIt"], &["shipit"], 1),
    known("homebrew", "Homebrew's download cache", &["~/Library/Caches/Homebrew"], &["brew"], 0),
    known("logs", "app logs older than 30 days", &["~/Library/Logs"], &[], 30),
];

#[cfg(target_os = "windows")]
pub const KNOWN: &[Known] = &[
    known(
        "chrome",
        "Google Chrome's caches and crash reports",
        &[
            "%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/*/Code Cache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/*/GPUCache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/*/DawnGraphiteCache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/*/DawnWebGPUCache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/GrShaderCache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/ShaderCache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/GraphiteDawnCache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/component_crx_cache",
            "%LOCALAPPDATA%/Google/Chrome/User Data/Crashpad/reports",
            "%LOCALAPPDATA%/Google/Chrome/User Data/Crashpad/attachments",
        ],
        &["chrome"],
        0,
    ),
    known(
        "edge",
        "Microsoft Edge's cache",
        &[
            "%LOCALAPPDATA%/Microsoft/Edge/User Data/*/Cache",
            "%LOCALAPPDATA%/Microsoft/Edge/User Data/*/Code Cache",
            "%LOCALAPPDATA%/Microsoft/Edge/User Data/*/GPUCache",
        ],
        &["msedge"],
        0,
    ),
    known("firefox", "Firefox's cache", &["%LOCALAPPDATA%/Mozilla/Firefox/Profiles/*/cache2"], &["firefox"], 0),
    known("brave", "Brave's cache", &["%LOCALAPPDATA%/BraveSoftware/Brave-Browser/User Data/*/Cache"], &["brave"], 0),
    known(
        "vscode",
        "VS Code's caches",
        &["%APPDATA%/Code/Cache", "%APPDATA%/Code/CachedData", "%APPDATA%/Code/Code Cache", "%APPDATA%/Code/GPUCache", "%APPDATA%/Code/CachedExtensionVSIXs"],
        &["code"],
        0,
    ),
    known("pip", "pip's download cache", &["%LOCALAPPDATA%/pip/Cache"], &["pip"], 0),
    known("npm", "npm's download cache", &["%LOCALAPPDATA%/npm-cache/_cacache"], &["npm"], 0),
    known("yarn", "Yarn's download cache", &["%LOCALAPPDATA%/Yarn/Cache"], &["yarn"], 0),
    known("temp", "temporary files older than 7 days", &["%LOCALAPPDATA%/Temp"], &[], 7),
    known("crashdumps", "crash reports", &["%LOCALAPPDATA%/CrashDumps"], &[], 0),
    known("uv", "uv's download cache (Python)", &["%LOCALAPPDATA%/uv/cache"], &["uv", "uvx"], 0),
    known("cargo", "Rust's download cache", &["~/.cargo/registry/cache", "~/.cargo/registry/src"], &["cargo", "rustc"], 0),
    known("gradle", "Gradle's download cache", &["~/.gradle/caches"], &["gradle", "java"], 0),
];

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub const KNOWN: &[Known] = &[];

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

fn modified_ms(meta: &fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_millis() as u64)
}

/// The folder a place names, before any `*` is filled in.
fn place_path(place: &str, home: &Path) -> Option<PathBuf> {
    if let Some(rest) = place.strip_prefix("~/") {
        return Some(home.join(rest));
    }
    ["LOCALAPPDATA", "APPDATA"].iter().find_map(|var| {
        let rest = place.strip_prefix(&format!("%{var}%/"))?;
        std::env::var_os(var).map(|base| PathBuf::from(base).join(rest))
    })
}

/// The real folders a place stands for: each `*` filled with the folders
/// there, links left out.
fn folders(place: &Path) -> Vec<PathBuf> {
    let mut found = vec![PathBuf::new()];
    for part in place.components() {
        let ending = match part {
            Component::Normal(name) => name.to_str().and_then(|name| name.strip_prefix('*')),
            _ => None,
        };
        if let Some(ending) = ending {
            found = found
                .iter()
                .flat_map(|folder| fs::read_dir(folder).into_iter().flatten().flatten())
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .filter(|entry| entry.file_name().to_string_lossy().ends_with(ending))
                .map(|entry| entry.path())
                .collect();
        } else {
            found.iter_mut().for_each(|folder| folder.push(part));
        }
    }
    found.retain(|folder| fs::symlink_metadata(folder).is_ok_and(|meta| meta.is_dir()));
    found
}

pub fn paths_of(known: &Known, home: &Path) -> Vec<PathBuf> {
    known.places.iter().filter_map(|place| place_path(place, home)).flat_map(|place| folders(&place)).collect()
}

/// Programs named like a browser that belong to others.
const NOT_THE_BROWSER: [&str; 2] = ["chrome-devtools", "chrome-devtools-mcp"];

fn is_running(known: &Known, running: &[String]) -> bool {
    running.iter().filter(|name| !NOT_THE_BROWSER.contains(&name.as_str())).any(|name| {
        known.closed.iter().any(|closed| name.strip_prefix(closed).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '-'])))
    })
}

/// What a folder holds, counting only files older than `cutoff_ms` when given.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Measure {
    pub bytes: u64,
    pub files: u64,
    pub newest_ms: u64,
}

/// Adds up a folder without following links. False when out of time.
fn measure(folder: &Path, cutoff_ms: Option<u64>, deadline: Instant, into: &mut Measure) -> bool {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if Instant::now() > deadline {
            return false;
        }
        let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
        if meta.is_dir() {
            if !measure(&entry.path(), cutoff_ms, deadline, into) {
                return false;
            }
        } else if meta.is_file() {
            let modified = modified_ms(&meta);
            if cutoff_ms.is_some_and(|cutoff| modified > cutoff) {
                continue;
            }
            into.bytes += taken(&meta);
            into.files += 1;
            into.newest_ms = into.newest_ms.max(modified);
        }
    }
    true
}

pub fn measure_all(paths: &[PathBuf], cutoff_ms: Option<u64>, deadline: Instant) -> Option<Measure> {
    let mut total = Measure::default();
    paths.iter().all(|path| measure(path, cutoff_ms, deadline, &mut total)).then_some(total)
}

/// A known folder found with something in it to clean.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub id: &'static str,
    pub name: &'static str,
    pub paths: Vec<PathBuf>,
    pub measure: Measure,
    pub cutoff_ms: Option<u64>,
}

/// The known folders, as they are now. What is left, and why, is said too, so
/// the person knows, for example, to close a browser first.
pub fn find(home: &Path, now: u64, running: &[String], deadline: Instant) -> (Vec<Found>, Vec<String>) {
    let (mut found, mut left) = (Vec::new(), Vec::new());
    // Side by side: one with a great many files would leave no time for the rest.
    let counted: Vec<_> = std::thread::scope(|scope| {
        let counting: Vec<_> = KNOWN
            .iter()
            .map(|known| {
                scope.spawn(move || {
                    let paths = paths_of(known, home);
                    let cutoff_ms = (known.older_days > 0).then(|| now.saturating_sub(known.older_days * DAY_MS));
                    let measure = (!paths.is_empty()).then(|| measure_all(&paths, cutoff_ms, deadline));
                    (known, paths, cutoff_ms, measure)
                })
            })
            .collect();
        counting.into_iter().filter_map(|one| one.join().ok()).collect()
    });
    for (known, paths, cutoff_ms, measure) in counted {
        let Some(measure) = measure else { continue };
        let Some(measure) = measure else {
            let why = if is_running(known, running) { "because its program is open: close it first" } else { "too many files to count in time" };
            left.push(format!("{}, {why}", known.name));
            continue;
        };
        if measure.files == 0 || measure.bytes < 1_000_000 {
            continue;
        }
        if is_running(known, running) {
            left.push(format!("{} ({}), because its program is open: close it first", known.name, super::computer::size(measure.bytes)));
        } else if now.saturating_sub(measure.newest_ms) < RECENT_MS {
            left.push(format!("{} (in use just now)", known.name));
        } else {
            found.push(Found { id: known.id, name: known.name, paths, measure, cutoff_ms });
        }
    }
    (found, left)
}

/// Checks a folder again at Allow: still on the list, its program closed, and
/// nothing in it changed since it was listed.
pub fn check_again(id: &str, paths: &[PathBuf], newest_ms: u64, cutoff_ms: Option<u64>, home: &Path) -> Result<()> {
    let known = KNOWN.iter().find(|known| known.id == id).ok_or_else(|| anyhow!("not on Loudio's list"))?;
    let allowed = paths_of(known, home);
    if paths.iter().any(|path| !allowed.contains(path)) {
        return Err(anyhow!("not on Loudio's list"));
    }
    if is_running(known, &running_names()) {
        return Err(anyhow!("its program is open now"));
    }
    let deadline = Instant::now() + std::time::Duration::from_secs(20);
    match measure_all(paths, cutoff_ms, deadline) {
        Some(measure) if measure.newest_ms == newest_ms => Ok(()),
        Some(_) => Err(anyhow!("changed since it was listed")),
        None => Err(anyhow!("too big to check in time")),
    }
}

/// Deletes what a folder holds, keeping the folder. Files in use are left.
/// Where only older files go, everything else stays: the folders in it too,
/// which an app may expect to find.
/// Returns the space freed and how many files stayed.
pub fn empty(folder: &Path, cutoff_ms: Option<u64>) -> (u64, u64) {
    let (mut freed, mut left) = (0, 0);
    let is_kept = |meta: &fs::Metadata| cutoff_ms.is_some_and(|cutoff| modified_ms(meta) > cutoff);
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() {
            let (more, stayed) = empty(&path, cutoff_ms);
            freed += more;
            left += stayed;
            if cutoff_ms.is_none() {
                let _ = fs::remove_dir(&path);
            }
        } else if meta.file_type().is_symlink() {
            if !is_kept(&meta) {
                let _ = fs::remove_file(&path);
            }
        } else if !is_kept(&meta) {
            match fs::remove_file(&path) {
                Ok(()) => freed += taken(&meta),
                Err(_) => left += 1,
            }
        }
    }
    (freed, left)
}

// --- The Bin -------------------------------------------------------------------------

/// What is in the Bin. `entries` are the names at its top, where the system
/// lets Loudio read it; where not, only Windows can still count it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bin {
    pub entries: Vec<String>,
    pub items: u64,
    pub bytes: Option<u64>,
}

/// Where the Bin keeps the files, and on Ubuntu where it keeps what it knows of them.
#[cfg(target_os = "linux")]
fn bin_folders(home: &Path) -> (PathBuf, Option<PathBuf>) {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    (data.join("Trash/files"), Some(data.join("Trash/info")))
}

#[cfg(target_os = "macos")]
fn bin_folders(home: &Path) -> (PathBuf, Option<PathBuf>) {
    (home.join(".Trash"), None)
}

/// A name read from the Bin, kept in the chat: never a path.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\'])
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn read_bin(home: &Path, deadline: Instant) -> Option<Bin> {
    let (files, _) = bin_folders(home);
    let entries = match fs::read_dir(&files) {
        Ok(entries) => entries,
        // The Mac keeps its Bin from apps unless given Full Disk Access; it is
        // emptied through the Finder then, and Loudio cannot say how much is in it.
        Err(error) if cfg!(target_os = "macos") && error.kind() == std::io::ErrorKind::PermissionDenied => {
            return Some(Bin::default());
        }
        Err(_) => return None,
    };
    let entries: Vec<String> =
        entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name != ".DS_Store").collect();
    if entries.is_empty() {
        return None;
    }
    let mut measure = Measure::default();
    let counted = self::measure(&files, None, deadline, &mut measure);
    Some(Bin { items: entries.len() as u64, entries, bytes: counted.then_some(measure.bytes) })
}

#[cfg(target_os = "windows")]
pub fn read_bin(_: &Path, _: Instant) -> Option<Bin> {
    let (items, bytes) = windows_bin()?;
    (items > 0).then_some(Bin { entries: Vec::new(), items, bytes: Some(bytes) })
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn read_bin(_: &Path, _: Instant) -> Option<Bin> {
    None
}

#[cfg(target_os = "windows")]
fn windows_bin() -> Option<(u64, u64)> {
    use windows::{
        core::PCWSTR,
        Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO},
    };
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    // SAFETY: the record says its own size; no path means every drive's Bin.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.ok()?;
    Some((info.i64NumItems.max(0) as u64, info.i64Size.max(0) as u64))
}

/// Empties what was listed. Something put in the Bin since is left, except on
/// Windows, where the Bin is emptied whole only if it holds what was listed,
/// and on a Mac that keeps its Bin from Loudio, where the card said "everything".
/// Returns how many items stayed.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn empty_bin(home: &Path, bin: &Bin) -> Result<u64> {
    if bin.entries.is_empty() {
        #[cfg(target_os = "macos")]
        {
            let done = std::process::Command::new("osascript").args(["-e", "tell application \"Finder\" to empty trash"]).status()?;
            return if done.success() { Ok(0) } else { Err(anyhow!("the Finder did not empty it")) };
        }
        #[allow(unreachable_code)]
        return Ok(0);
    }
    let (files, info) = bin_folders(home);
    let mut left = 0;
    for name in bin.entries.iter().filter(|name| is_plain_name(name)) {
        let path = files.join(name);
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        let removed = if meta.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        match removed {
            Ok(()) => {
                if let Some(info) = &info {
                    let _ = fs::remove_file(info.join(format!("{name}.trashinfo")));
                }
            }
            Err(_) => left += 1,
        }
    }
    Ok(left)
}

#[cfg(target_os = "windows")]
pub fn empty_bin(_: &Path, bin: &Bin) -> Result<u64> {
    use windows::{
        core::PCWSTR,
        Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND},
    };
    if windows_bin().map(|(items, bytes)| (items, Some(bytes))) != Some((bin.items, bin.bytes)) {
        return Err(anyhow!("something was put in or taken out of the Bin since"));
    }
    // SAFETY: no window and no path: every drive's Bin, without the system's own question.
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) }?;
    Ok(0)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn empty_bin(_: &Path, _: &Bin) -> Result<u64> {
    Err(anyhow!("the Bin cannot be emptied on this system"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_s_signed_in_data_is_never_listed() {
        let kept = ["Cookies", "Login Data", "Local Storage", "IndexedDB", "Session Storage", "CacheStorage", "Preferences", "History", "Bookmarks", "Web Data"];
        for known in KNOWN {
            for place in known.places {
                assert!(!kept.iter().any(|name| place.contains(name)), "{place}");
            }
        }
    }
    use std::time::Duration;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("loudio-sweep-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn write(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; bytes]).unwrap();
    }

    fn make_old(path: &Path, days: u64) {
        let at = std::time::SystemTime::now() - Duration::from_millis(days * DAY_MS);
        fs::File::options().write(true).open(path).unwrap().set_modified(at).unwrap();
    }

    /// What this computer could clean: `cargo test shows_what_can_be_cleaned -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn shows_what_can_be_cleaned() {
        let home = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap());
        let deadline = Instant::now() + Duration::from_secs(6);
        let (found, left) = find(&home, now_ms(), &running_names(), deadline);
        for found in found {
            println!("{}: {} in {} files", found.name, super::super::computer::size(found.measure.bytes), found.measure.files);
        }
        println!("Left: {left:?}");
        println!("Bin: {:?}", read_bin(&home, deadline).map(|bin| (bin.items, bin.bytes)));
    }

    #[test]
    fn a_star_stands_for_each_profile_and_links_are_left_out() {
        let home = folder("star");
        fs::create_dir_all(home.join("Data/Default/Cache")).unwrap();
        fs::create_dir_all(home.join("Data/Profile 1/Cache")).unwrap();
        fs::create_dir_all(home.join("Data/Empty")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(home.join("Data/Default"), home.join("Data/Linked")).unwrap();
        let mut found = folders(&home.join("Data/*/Cache"));
        found.sort();
        assert_eq!(found, vec![home.join("Data/Default/Cache"), home.join("Data/Profile 1/Cache")]);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn only_old_files_are_counted_and_cleaned_when_the_rule_says_so() {
        let logs = folder("logs");
        write(&logs.join("old.log"), 4096);
        write(&logs.join("app/old.log"), 4096);
        write(&logs.join("new.log"), 4096);
        fs::create_dir_all(logs.join("quiet-app")).unwrap();
        make_old(&logs.join("old.log"), 40);
        make_old(&logs.join("app/old.log"), 40);
        let cutoff = Some(now_ms() - 30 * DAY_MS);
        let measure = measure_all(&[logs.clone()], cutoff, Instant::now() + Duration::from_secs(5)).unwrap();
        assert_eq!(measure.files, 2);
        let (freed, left) = empty(&logs, cutoff);
        assert!(freed >= 8192 && left == 0, "{freed} {left}");
        assert!(logs.join("new.log").exists() && !logs.join("app/old.log").exists());
        // An app's folder stays, though nothing is in it.
        assert!(logs.join("app").exists() && logs.join("quiet-app").exists());
        let _ = fs::remove_dir_all(&logs);
    }

    #[test]
    fn a_program_that_is_open_keeps_its_cache() {
        let chrome = known("chrome", "Chrome's cache", &[], &["chrome"], 0);
        assert!(is_running(&chrome, &["chrome".into(), "bash".into()]));
        assert!(!is_running(&chrome, &["firefox".into()]));
        assert!(is_running(&chrome, &["chrome-sandbox".into()]));
        // Electron apps and tools named after Chrome are not Chrome.
        assert!(!is_running(&chrome, &["chrome_crashpad".into(), "chrome_crashpad_handler".into(), "chrome-devtools".into()]));
        // PipeWire is not pip.
        let pip = known("pip", "pip's cache", &[], &["pip"], 0);
        assert!(!is_running(&pip, &["pipewire".into(), "pipewire-pulse".into()]));
        assert!(is_running(&known("npm", "", &[], &["npm"], 0), &["npm exec chrome".into()]));
        assert!(!is_running(&known("thumbnails", "", &[], &[], 0), &["chrome".into()]));
    }

    /// Learned from cleaning real computers. Each of these looks like a cache by
    /// its name or its size, and is not one.
    #[test]
    fn what_only_looks_like_a_cache_is_never_on_the_list() {
        let never = [
            "docker",       // Its disk image can be the only copy of a database.
            "node_modules", // A project does not start without it.
            "_npx",         // Programs run from here, such as Claude's own tools.
            "whisper", "huggingface", "models", // Models, not downloads that come back by themselves.
            "hermes",       // Two programs have this name; one keeps `node` in it.
            "pnpm",         // Shared with every project by links: cleaning frees next to nothing.
            "cookies", "login data", "local storage", "indexeddb", "history", "bookmarks",
            "documents", "desktop", "downloads",
        ];
        for known in KNOWN {
            assert!(!known.places.is_empty() && known.places.iter().all(|place| place.starts_with(['~', '%'])), "{}", known.id);
            for place in known.places {
                let place = place.to_lowercase();
                assert!(!never.iter().any(|word| place.contains(word)), "{place}");
            }
        }
        let ids: std::collections::HashSet<_> = KNOWN.iter().map(|known| known.id).collect();
        assert_eq!(ids.len(), KNOWN.len(), "an id is there twice");
    }

    #[test]
    fn a_star_with_an_ending_finds_only_those_folders() {
        let home = folder("ending");
        for name in ["com.example.ShipIt", "com.example", "other.ShipIt"] {
            write(&home.join("caches").join(name).join("a"), 10);
        }
        write(&home.join("caches/file.ShipIt"), 10);
        let mut names: Vec<_> = folders(&home.join("caches/*.ShipIt")).iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["com.example.ShipIt", "other.ShipIt"]);
        assert_eq!(folders(&home.join("caches/*")).len(), 3);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_folder_changed_since_the_list_is_left() {
        let home = folder("again");
        // One whose program is closed on this computer: Chrome may well be open.
        let names = running_names();
        let Some(known) = KNOWN.iter().find(|known| !known.places.is_empty() && !is_running(known, &names)) else { return };
        let place = place_path(known.places[0], &home);
        // Only where the first known place is under the home folder.
        let Some(place) = place.filter(|place| place.starts_with(&home)) else { return };
        write(&place.join("a"), 4096);
        make_old(&place.join("a"), 1);
        let paths = paths_of(known, &home);
        let measure = measure_all(&paths, None, Instant::now() + Duration::from_secs(5)).unwrap();
        assert!(check_again(known.id, &paths, measure.newest_ms, None, &home).is_ok());
        assert!(check_again(known.id, &[home.join("elsewhere")], measure.newest_ms, None, &home).is_err());
        write(&place.join("b"), 4096);
        assert!(check_again(known.id, &paths, measure.newest_ms, None, &home).is_err());
        let _ = fs::remove_dir_all(&home);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_bin_empties_only_what_was_listed() {
        if std::env::var_os("XDG_DATA_HOME").is_some() {
            return;
        }
        let home = folder("bin");
        let (files, info) = bin_folders(&home);
        let info = info.unwrap();
        for name in ["old.txt", "later.txt"] {
            write(&files.join(name), 10);
            write(&info.join(format!("{name}.trashinfo")), 10);
        }
        let bin = Bin { entries: vec!["old.txt".into(), "../outside".into()], items: 2, bytes: None };
        assert!(!is_plain_name("../outside") && !is_plain_name("a/b"));
        assert_eq!(empty_bin(&home, &bin).unwrap(), 0);
        assert!(!files.join("old.txt").exists() && !info.join("old.txt.trashinfo").exists());
        assert!(files.join("later.txt").exists());
        let _ = fs::remove_dir_all(&home);
    }
}
