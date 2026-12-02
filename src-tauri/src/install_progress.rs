//! Reads a package manager's own output to say how far an install has got.
//!
//! A percentage is only reported when the output states how many packages will
//! be installed; otherwise the install is shown as ongoing, with the latest
//! line, and no number is made up.

/// Counts packages as a package manager reports them.
#[derive(Debug, Default)]
pub struct InstallProgress {
    total: Option<usize>,
    done: usize,
}

impl InstallProgress {
    /// Takes one line of output. Returns the overall percentage once it is
    /// known, never 100: only the command finishing means done.
    pub fn observe(&mut self, line: &str) -> Option<u8> {
        let line = line.trim();

        // Homebrew: "==> Fetching dependencies for ffmpeg: aom, dav1d and x264".
        // The list is the dependencies; the package itself makes one more.
        if self.total.is_none() {
            if let Some(list) = line
                .strip_prefix("==> ")
                .and_then(|rest| rest.split_once(" dependencies for "))
                .and_then(|(_, rest)| rest.split_once(": "))
                .map(|(_, list)| list)
            {
                self.total = Some(count_listed(list) + 1);
            }
        }
        // Homebrew pours one bottle per package it installs.
        if line.starts_with("==> Pouring ") {
            self.done += 1;
        }

        // apt: "0 upgraded, 12 newly installed, 0 to remove and 3 not upgraded."
        if self.total.is_none() {
            if let Some(count) = apt_package_count(line) {
                self.total = Some(count);
            }
        }
        // apt configures each package once, after unpacking it.
        if line.starts_with("Setting up ") {
            self.done += 1;
        }

        self.percent()
    }

    pub fn percent(&self) -> Option<u8> {
        let total = self.total.filter(|&total| total > 0)?;
        let share = (self.done.min(total) * 100 / total).min(99);
        Some(share as u8)
    }
}

fn count_listed(list: &str) -> usize {
    list.split(", ")
        .flat_map(|part| part.split(" and "))
        .filter(|name| !name.trim().is_empty())
        .count()
}

fn apt_package_count(line: &str) -> Option<usize> {
    if !line.contains(" newly installed") {
        return None;
    }
    let number = |label: &str| -> usize {
        line.split(", ")
            .find_map(|part| part.trim().strip_suffix(label))
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(0)
    };
    let count = number(" upgraded") + number(" newly installed");
    (count > 0).then_some(count)
}

/// A short form of a line for display: long download URLs are cut down to the
/// file name, so the message stays readable.
pub fn summarize_line(line: &str) -> String {
    let line = line.trim().trim_start_matches("==> ");
    let shortened: String = line
        .split_whitespace()
        .map(|word| {
            if word.starts_with("http://") || word.starts_with("https://") {
                word.rsplit('/').next().unwrap_or(word).to_string()
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = shortened.chars();
    let cut: String = chars.by_ref().take(120).collect();
    if chars.next().is_some() {
        format!("{cut}…")
    } else {
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homebrew_progress_counts_poured_packages() {
        let mut progress = InstallProgress::default();
        assert_eq!(progress.observe("==> Fetching ffmpeg"), None);
        assert_eq!(
            progress.observe("==> Fetching dependencies for ffmpeg: aom, dav1d and x264"),
            Some(0)
        );
        assert_eq!(progress.observe("==> Pouring aom--3.11.0.arm64_sequoia.bottle.tar.gz"), Some(25));
        progress.observe("==> Pouring dav1d--1.5.bottle.tar.gz");
        progress.observe("==> Pouring x264--r3108.bottle.tar.gz");
        // All four poured is still not "done": the command has not finished.
        assert_eq!(progress.observe("==> Pouring ffmpeg--7.1.bottle.tar.gz"), Some(99));
    }

    #[test]
    fn apt_progress_counts_configured_packages() {
        let mut progress = InstallProgress::default();
        assert_eq!(
            progress.observe("1 upgraded, 3 newly installed, 0 to remove and 7 not upgraded."),
            Some(0)
        );
        assert_eq!(progress.observe("Setting up libfoo (1.0) ..."), Some(25));
        assert_eq!(progress.observe("Setting up ffmpeg (7:6.1) ..."), Some(50));
    }

    #[test]
    fn nothing_is_guessed_without_a_package_count() {
        let mut progress = InstallProgress::default();
        assert_eq!(progress.observe("Collecting openai-whisper"), None);
        assert_eq!(progress.observe("==> Pouring whisper-cpp--1.7.bottle.tar.gz"), None);
        assert_eq!(progress.observe("0 upgraded, 0 newly installed, 0 to remove"), None);
    }

    #[test]
    fn lines_are_shortened_for_display() {
        assert_eq!(
            summarize_line("==> Downloading https://ghcr.io/v2/homebrew/core/ffmpeg/blobs/sha256:abc"),
            "Downloading sha256:abc"
        );
        assert!(summarize_line(&"x".repeat(300)).ends_with('…'));
    }
}
