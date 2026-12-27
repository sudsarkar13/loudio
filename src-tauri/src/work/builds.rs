//! The build folders of projects, for Chat to clean: what a project's next
//! build makes again. Only two kinds, each known by what stands beside it:
//! Rust's `target`, with `Cargo.toml` next to it and Cargo's own tag inside
//! that says it can be made again, and Next.js's `.next`, with `package.json`
//! and a `next.config` file. Each is offered on its own card, never as part of
//! "everything", and never while a build or a program from it is running.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};

use super::sweep::{measure_all, Measure};

/// Before a path in a cache's id: "build:/home/asha/shop/target".
pub const ID: &str = "build:";
/// Built this recently, it may be in use.
const RECENT_MS: u64 = 10 * 60_000;
/// Smaller ones are not worth a slower next build.
const SMALLEST: u64 = 100_000_000;
/// How deep below the home folder a project is looked for.
const DEEPEST: usize = 5;
/// The first line of a CACHEDIR.TAG, as https://bford.info/cachedir/ sets it.
const CACHE_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55";
/// Never looked in: the system's, the person's media, and installed packages.
const SKIPPED: [&str; 9] = ["Library", "Applications", "Pictures", "Music", "Movies", "Public", "AppData", "node_modules", "snap"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Rust,
    Next,
}

impl Kind {
    fn words(self) -> &'static str {
        match self {
            Kind::Rust => "Rust",
            Kind::Next => "Next.js",
        }
    }
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

/// The build folder a project folder holds, if it is one of the two kinds.
fn build_in(project: &Path) -> Option<(PathBuf, Kind)> {
    let target = project.join("target");
    let tagged = fs::read_to_string(target.join("CACHEDIR.TAG")).is_ok_and(|tag| tag.starts_with(CACHE_TAG));
    if project.join("Cargo.toml").is_file() && is_dir(&target) && tagged {
        return Some((target, Kind::Rust));
    }
    let next = project.join(".next");
    let configured = ["js", "mjs", "cjs", "ts"].iter().any(|end| project.join(format!("next.config.{end}")).is_file());
    if project.join("package.json").is_file() && configured && is_dir(&next) {
        return Some((next, Kind::Next));
    }
    None
}

fn walk(folder: &Path, depth: usize, left_out: &[PathBuf], deadline: Instant, found: &mut Vec<(PathBuf, Kind)>) {
    if depth > DEEPEST || Instant::now() > deadline {
        return;
    }
    if let Some(build) = build_in(folder) {
        found.push(build);
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (name, path) = (entry.file_name().to_string_lossy().into_owned(), entry.path());
        let skipped = name.starts_with('.') || name == "target" || SKIPPED.contains(&name.as_str()) || left_out.contains(&path);
        // A link is not followed: it may lead out of the home folder.
        if !skipped && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(&path, depth + 1, left_out, deadline, found);
        }
    }
}

/// The paths of the running programs, where the system tells them.
fn running_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    return super::computer::output("ps", &["-axo", "comm="])
        .map(|listed| listed.lines().map(|line| PathBuf::from(line.trim())).collect())
        .unwrap_or_default();
    #[cfg(target_os = "linux")]
    return fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|entry| fs::read_link(entry.path().join("exe")).ok()).collect();
    #[allow(unreachable_code)]
    Vec::new()
}

fn is_building(kind: Kind, running: &[String]) -> bool {
    kind == Kind::Rust && running.iter().any(|name| name == "cargo" || name == "rustc")
}

/// Why a build folder may not be cleaned now, if it may not.
fn why_not(path: &Path, kind: Kind, newest_ms: u64, now: u64, running: &[String], paths: &[PathBuf]) -> Option<&'static str> {
    if is_building(kind, running) {
        Some("a build is running")
    } else if paths.iter().any(|program| program.starts_with(path)) {
        Some("a program from it is running")
    } else if now.saturating_sub(newest_ms) < RECENT_MS {
        Some("it was built just now")
    } else {
        None
    }
}

/// A build folder found with enough in it to clean.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub measure: Measure,
    /// In words, as the card says it.
    pub name: String,
}

fn name_of(path: &Path, kind: Kind, home: &Path) -> String {
    let project = path.parent().unwrap_or(path);
    let shown = project.strip_prefix(home).map_or_else(|_| project.display().to_string(), |inner| format!("~/{}", inner.display()));
    format!("the {} build folder of {shown}", kind.words())
}

/// The build folders below the home folder, but those in `left_out`. What is
/// left, and why, is said too.
pub fn find(home: &Path, left_out: &[PathBuf], now: u64, deadline: Instant) -> (Vec<Found>, Vec<String>) {
    let mut builds = Vec::new();
    walk(home, 0, left_out, deadline, &mut builds);
    let (running, paths) = (super::computer::running_names(), running_paths());
    // Side by side: one build folder can hold a great many files.
    let counted: Vec<_> = std::thread::scope(|scope| {
        let counting: Vec<_> = builds
            .iter()
            .map(|(path, kind)| scope.spawn(move || (path, *kind, measure_all(std::slice::from_ref(path), None, deadline))))
            .collect();
        counting.into_iter().filter_map(|one| one.join().ok()).collect()
    });
    let (mut found, mut left) = (Vec::new(), Vec::new());
    for (path, kind, measure) in counted {
        let name = name_of(path, kind, home);
        let Some(measure) = measure else {
            left.push(format!("{name}, too many files to count in time"));
            continue;
        };
        if measure.bytes < SMALLEST {
            continue;
        }
        match why_not(path, kind, measure.newest_ms, now, &running, &paths) {
            Some(why) => left.push(format!("{name} ({}), because {why}", super::computer::size(measure.bytes))),
            None => found.push(Found { path: path.clone(), measure, name }),
        }
    }
    (found, left)
}

/// Empties a build folder, keeping the folder and its CACHEDIR.TAG: Cargo
/// writes the tag only when it makes the folder, and without it the folder
/// would never be offered again, and backups would copy it.
/// Returns the space freed and how many files stayed.
pub fn empty(path: &Path) -> (u64, u64) {
    let tag = path.join("CACHEDIR.TAG");
    let kept = fs::read(&tag).ok();
    let emptied = super::sweep::empty(path, None);
    if let Some(kept) = kept {
        let _ = fs::write(&tag, kept);
    }
    emptied
}

/// Checks a build folder again at Allow: still a build folder in the home
/// folder, nothing running from it, and nothing in it changed since it was listed.
pub fn check_again(path: &Path, newest_ms: u64, home: &Path) -> Result<()> {
    let project = path.parent().filter(|project| project.starts_with(home)).ok_or_else(|| anyhow!("not a build folder"))?;
    let Some((build, kind)) = build_in(project).filter(|(build, _)| build == path) else {
        return Err(anyhow!("no longer a build folder"));
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    match measure_all(&[build], None, deadline) {
        Some(measure) if measure.newest_ms == newest_ms => {
            match why_not(path, kind, newest_ms, super::sweep::now_ms(), &super::computer::running_names(), &running_paths()) {
                Some(why) => Err(anyhow!("{why} now")),
                None => Ok(()),
            }
        }
        Some(_) => Err(anyhow!("it was built again since it was listed")),
        None => Err(anyhow!("too big to check in time")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("loudio-builds-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn only_a_marked_build_folder_beside_its_project_file_is_one() {
        let rust = project("rust");
        fs::create_dir_all(rust.join("target/debug")).unwrap();
        fs::write(rust.join("Cargo.toml"), "[package]").unwrap();
        // Without Cargo's tag, a folder called target is anyone's.
        assert_eq!(build_in(&rust), None);
        fs::write(rust.join("target/CACHEDIR.TAG"), format!("{CACHE_TAG}\n# made by cargo")).unwrap();
        assert_eq!(build_in(&rust), Some((rust.join("target"), Kind::Rust)));
        fs::remove_file(rust.join("Cargo.toml")).unwrap();
        assert_eq!(build_in(&rust), None);

        let next = project("next");
        fs::create_dir_all(next.join(".next/cache")).unwrap();
        fs::write(next.join("package.json"), "{}").unwrap();
        assert_eq!(build_in(&next), None);
        fs::write(next.join("next.config.ts"), "export default {}").unwrap();
        assert_eq!(build_in(&next), Some((next.join(".next"), Kind::Next)));
        let _ = (fs::remove_dir_all(&rust), fs::remove_dir_all(&next));
    }

    #[test]
    fn builds_are_found_below_home_but_not_in_what_is_left_out() {
        let home = project("home");
        for (place, cargo) in [("code/shop", true), ("Documents/app", true), ("Library/tool", true), ("code/.hidden/x", true), ("code/notes", false)] {
            let folder = home.join(place);
            fs::create_dir_all(folder.join("target")).unwrap();
            fs::write(folder.join("target/CACHEDIR.TAG"), CACHE_TAG).unwrap();
            if cargo {
                fs::write(folder.join("Cargo.toml"), "").unwrap();
            }
        }
        let mut found = Vec::new();
        walk(&home, 0, &[home.join("Documents")], Instant::now() + Duration::from_secs(5), &mut found);
        assert_eq!(found, [(home.join("code/shop/target"), Kind::Rust)]);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn a_build_is_left_while_it_runs_or_was_just_made() {
        let path = Path::new("/home/a/shop/target");
        let now = 100 * RECENT_MS;
        let none: [PathBuf; 0] = [];
        assert_eq!(why_not(path, Kind::Rust, 0, now, &["cargo".into()], &none), Some("a build is running"));
        assert_eq!(why_not(path, Kind::Next, 0, now, &["cargo".into()], &none), None);
        assert_eq!(why_not(path, Kind::Rust, 0, now, &[], &[path.join("debug/shop")]), Some("a program from it is running"));
        assert_eq!(why_not(path, Kind::Rust, now - 1000, now, &[], &none), Some("it was built just now"));
        assert_eq!(name_of(path, Kind::Rust, Path::new("/home/a")), "the Rust build folder of ~/shop");
    }

    /// `cargo test --lib shows_the_build_folders -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn shows_the_build_folders() {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
        let started = Instant::now();
        let (found, left) = find(&home, &[], super::super::sweep::now_ms(), Instant::now() + Duration::from_secs(6));
        for build in &found {
            println!("{} ({}, {} files)", build.name, super::super::computer::size(build.measure.bytes), build.measure.files);
        }
        println!("left: {left:?}\nin {:.1} s", started.elapsed().as_secs_f64());
    }

    #[test]
    fn an_emptied_build_folder_keeps_its_tag() {
        let rust = project("emptied");
        fs::create_dir_all(rust.join("target/debug/deps")).unwrap();
        fs::write(rust.join("Cargo.toml"), "").unwrap();
        fs::write(rust.join("target/CACHEDIR.TAG"), CACHE_TAG).unwrap();
        fs::write(rust.join("target/debug/deps/a.rlib"), [1; 50_000]).unwrap();
        let (freed, left) = empty(&rust.join("target"));
        assert!(freed >= 50_000 && left == 0);
        assert!(!rust.join("target/debug").exists() && build_in(&rust).is_some());
        let _ = fs::remove_dir_all(&rust);
    }

    #[test]
    fn a_folder_that_is_no_longer_a_build_is_not_cleaned() {
        let home = project("again");
        let target = home.join("shop/target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("CACHEDIR.TAG"), CACHE_TAG).unwrap();
        assert!(check_again(&target, 0, &home).is_err());
        assert!(check_again(Path::new("/etc/target"), 0, &home).is_err());
        let _ = fs::remove_dir_all(&home);
    }
}
