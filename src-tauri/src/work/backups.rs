//! Time Machine's copies on this Mac itself, older than a day. macOS lets the
//! person delete them without an administrator, but they are backups: they always
//! have a card. Nothing on other systems.

use std::process::{Command, Stdio};

use anyhow::{anyhow, Result};

/// The names macOS gives them, "2026-12-26-101112", in order of age.
pub fn find() -> Vec<String> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    old_in(&said(&["listlocalsnapshotdates", "/"]).unwrap_or_default(), &chrono::Local::now().naive_local())
}

fn said(arguments: &[&str]) -> Option<String> {
    let ended = Command::new("/usr/bin/tmutil").args(arguments).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    ended.status.success().then(|| String::from_utf8_lossy(&ended.stdout).into_owned())
}

fn old_in(listed: &str, now: &chrono::NaiveDateTime) -> Vec<String> {
    let is_old = |date: &&str| {
        chrono::NaiveDateTime::parse_from_str(date, "%Y-%m-%d-%H%M%S").is_ok_and(|at| *now - at > chrono::Duration::days(1))
    };
    let mut old: Vec<String> = listed.lines().map(str::trim).filter(is_old).map(str::to_string).collect();
    old.sort();
    old
}

pub fn words(dates: &[String]) -> String {
    let day = |date: &String| date.chars().take(10).collect::<String>();
    match dates {
        [one] => format!("the Time Machine copy of {} on this Mac", day(one)),
        [first, .., last] => format!("{} Time Machine copies on this Mac, from {} to {}", dates.len(), day(first), day(last)),
        [] => "no Time Machine copies".into(),
    }
}

/// Deletes those of `dates` that are still there. Returns the ones that went.
pub fn delete(dates: &[String]) -> Result<Vec<String>> {
    let now = find();
    let gone: Vec<String> =
        dates.iter().filter(|date| now.contains(date) && said(&["deletelocalsnapshots", date]).is_some()).cloned().collect();
    if gone.is_empty() { Err(anyhow!("already gone, or macOS keeps them")) } else { Ok(gone) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_copies_older_than_a_day_are_offered() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap().and_hms_opt(12, 0, 0).unwrap();
        let listed = "Snapshot dates for disk /:\n2026-12-28-080537\n2026-12-27-110000\n2026-12-25-090000\n2026-12-25; rm\n";
        let old = old_in(listed, &now);
        assert_eq!(old, ["2026-12-25-090000", "2026-12-27-110000"]);
        assert_eq!(words(&old), "2 Time Machine copies on this Mac, from 2026-12-25 to 2026-12-27");
        assert_eq!(words(&old[..1]), "the Time Machine copy of 2026-12-25 on this Mac");
    }
}
