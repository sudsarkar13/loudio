//! The build folders of projects, for Chat to clean: what a project's next
//! build makes again. Only two kinds, each known by what stands beside it:
//! Rust's `target`, with `Cargo.toml` next to it and Cargo's own tag inside
//! that says it can be made again, and Next.js's `.next`, with `package.json`
//! and a `next.config` file. Each is offered on its own card, never as part of
//! "everything", never while a build or a program from it is running, and
//! never when git keeps a file in it: that is someone's work.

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

/// What runs now, as the checks need it.
#[derive(Default)]
struct Running {
    names: Vec<String>,
    paths: Vec<PathBuf>,
    /// Whole command lines: Next.js runs as `node`, and only these tell it apart.
    commands: Vec<String>,
}

impl Running {
    fn now() -> Self {
        Self { names: super::computer::running_names(), paths: running_paths(), commands: running_commands() }
    }
}

/// The command lines of the running programs, where the system tells them.
fn running_commands() -> Vec<String> {
    #[cfg(target_os = "macos")]
    return super::computer::output("ps", &["-axo", "args="]).map(|listed| listed.lines().map(str::to_string).collect()).unwrap_or_default();
    #[cfg(target_os = "linux")]
    return fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| fs::read(entry.path().join("cmdline")).ok())
        .map(|line| String::from_utf8_lossy(&line).replace('\0', " "))
        .collect();
    #[cfg(windows)]
    return super::computer::windows_processes()
        .into_iter()
        .filter(|(_, _, name)| ["node.exe", "bun.exe"].contains(&name.to_lowercase().as_str()))
        .filter_map(|(pid, _, _)| super::computer::windows_command(pid))
        .collect();
    #[allow(unreachable_code)]
    Vec::new()
}

/// Next.js at work: under the name it gives itself, or as it was started,
/// "node …/bin/next dev". Only as the program or by its path: "next build" is
/// also what a sentence given to another program can say.
fn is_next(command: &str) -> bool {
    // Windows puts quotes around a path.
    let words: Vec<&str> = command.split_whitespace().map(|word| word.trim_matches('"')).collect();
    words.first().is_some_and(|first| ["next-server", "next-build"].contains(first))
        || words.windows(2).enumerate().any(|(place, pair)| {
            let is_program = place == 0 || pair[0].contains(['/', '\\']);
            is_program && pair[0].rsplit(['/', '\\']).next() == Some("next") && ["dev", "build", "start"].contains(&pair[1])
        })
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

/// Whether this kind is being built or used, in whichever project: the system
/// does not always tell which.
fn why_busy(kind: Kind, running: &Running) -> Option<&'static str> {
    match kind {
        Kind::Rust => running.names.iter().any(|name| name == "cargo" || name == "rustc").then_some("a build is running"),
        Kind::Next => running.commands.iter().any(|command| is_next(command)).then_some("Next.js is running"),
    }
}

/// Why a build folder may not be cleaned now, if it may not.
fn why_not(path: &Path, kind: Kind, newest_ms: u64, now: u64, running: &Running) -> Option<&'static str> {
    if let Some(why) = why_busy(kind, running) {
        Some(why)
    } else if running.paths.iter().any(|program| program.starts_with(path)) {
        Some("a program from it is running")
    } else if now.saturating_sub(newest_ms) < RECENT_MS {
        Some("it was built just now")
    } else {
        why_git(path)
    }
}

/// Files in a build folder that git keeps are someone's work, not a build's.
/// Where git can't say, the folder is left.
fn why_git(path: &Path) -> Option<&'static str> {
    const UNSURE: &str = "git could not say whether it keeps files in it";
    let (project, name) = (path.parent()?, path.file_name()?);
    if !project.ancestors().any(|folder| folder.join(".git").exists()) {
        return None;
    }
    // Without Apple's tools, a Mac's own `git` only opens a window to install them.
    #[cfg(target_os = "macos")]
    if super::computer::output("xcode-select", &["-p"]).is_none() {
        return Some(UNSURE);
    }
    let mut git = std::process::Command::new("git");
    // A repository can name a program for git to run here: not in this look.
    git.args(["-c", "core.fsmonitor=false", "ls-files", "-z", "--"]).arg(name).current_dir(project);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut git, 0x0800_0000);
    match git.output() {
        Ok(said) if said.status.success() => (!said.stdout.is_empty()).then_some("git keeps files in it"),
        _ => Some(UNSURE),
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
    let running = Running::now();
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
        match why_not(path, kind, measure.newest_ms, now, &running) {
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
/// folder, nothing running from it, no file of git's in it, and nothing in it changed since it was listed.
pub fn check_again(path: &Path, newest_ms: u64, home: &Path) -> Result<()> {
    let project = path.parent().filter(|project| project.starts_with(home)).ok_or_else(|| anyhow!("not a build folder"))?;
    let Some((build, kind)) = build_in(project).filter(|(build, _)| build == path) else {
        return Err(anyhow!("no longer a build folder"));
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    match measure_all(&[build], None, deadline) {
        Some(measure) if measure.newest_ms == newest_ms => {
            match why_not(path, kind, newest_ms, super::sweep::now_ms(), &Running::now()) {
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
        let none = Running::default();
        let cargo = Running { names: vec!["cargo".into()], ..Running::default() };
        let site = Running { commands: vec!["next-server (v16.3.4)".into()], ..Running::default() };
        let shop = Running { paths: vec![path.join("debug/shop")], ..Running::default() };
        assert_eq!(why_not(path, Kind::Rust, 0, now, &cargo), Some("a build is running"));
        assert_eq!(why_not(path, Kind::Next, 0, now, &cargo), None);
        assert_eq!(why_not(path, Kind::Next, 0, now, &site), Some("Next.js is running"));
        assert_eq!(why_not(path, Kind::Rust, 0, now, &site), None);
        assert_eq!(why_not(path, Kind::Rust, 0, now, &shop), Some("a program from it is running"));
        assert_eq!(why_not(path, Kind::Rust, now - 1000, now, &none), Some("it was built just now"));
        assert_eq!(name_of(path, Kind::Rust, Path::new("/home/a")), "the Rust build folder of ~/shop");
    }

    #[test]
    fn next_js_is_known_by_how_it_runs() {
        for command in [
            "next-server (v16.3.4)",
            "next-build (v16.3.4)",
            "node /home/asha/shop/node_modules/.bin/next dev -p 3000",
            "next start",
            r#""C:\Program Files\nodejs\node.exe" "C:\Users\asha\my shop\node_modules\.bin\\..\next\dist\bin\next" dev"#,
        ] {
            assert!(is_next(command), "{command}");
        }
        for command in ["node server.js", "npm exec next-devtools-mcp@latest", "assistant -p fix the next build please", "node /home/asha/next/index.js", ""] {
            assert!(!is_next(command), "{command}");
        }
    }

    /// This test's own command line, as Windows tells it.
    #[cfg(windows)]
    #[test]
    fn windows_tells_a_program_s_command_line() {
        let own = super::super::computer::windows_command(std::process::id()).unwrap();
        let program = std::env::current_exe().unwrap();
        assert!(own.contains(&*program.file_stem().unwrap().to_string_lossy()), "{own}");
    }

    #[test]
    fn a_folder_with_a_file_of_git_s_is_left() {
        let rust = project("git");
        let target = rust.join("target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("made.rlib"), "").unwrap();
        // Outside a repository there is nothing to ask.
        assert_eq!(why_git(&target), None);
        let git = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(&rust).output().unwrap().status.success());
        git(&["init", "-q"]);
        assert_eq!(why_git(&target), None);
        fs::write(target.join("notes.md"), "kept").unwrap();
        git(&["add", "-f", "target/notes.md"]);
        assert_eq!(why_git(&target), Some("git keeps files in it"));
        fs::write(rust.join(".git/index"), "broken").unwrap();
        assert_eq!(why_git(&target), Some("git could not say whether it keeps files in it"));
        let _ = fs::remove_dir_all(&rust);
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
