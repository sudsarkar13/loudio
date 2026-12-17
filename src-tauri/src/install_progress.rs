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

/// How far pip has got with one `pip install --progress-bar raw`, which is the
/// part of an install between two percentages.
///
/// pip tells the size of a file when it starts on it, never of all of them. So
/// `expected` is about what they come to; where it is too little, what has been
/// told so far counts instead.
#[derive(Debug)]
pub struct PipProgress {
    from: u8,
    to: u8,
    expected: u64,
    /// The files that have arrived whole.
    arrived: u64,
    file: String,
    received: u64,
    size: u64,
    /// How many packages are being unpacked; 0 until then.
    packages: usize,
    unpacked: usize,
    shown: u8,
}

impl PipProgress {
    pub fn new(from: u8, to: u8, expected: u64) -> Self {
        Self {
            from,
            to,
            expected,
            arrived: 0,
            file: String::new(),
            received: 0,
            size: 0,
            packages: 0,
            unpacked: 0,
            shown: from,
        }
    }

    /// Takes one line of output and returns what to show for it.
    pub fn observe(&mut self, line: &str) -> String {
        let line = line.trim();
        if let Some((received, size)) = line.strip_prefix("Progress ").and_then(|rest| rest.split_once(" of ")) {
            self.received = received.parse().unwrap_or(self.received);
            self.size = size.parse().unwrap_or(self.size);
            return format!("Downloading {}: {} of {} MB", self.file, self.received / 1_000_000, self.size / 1_000_000);
        }
        if let Some(file) = line.strip_prefix("Downloading ").and_then(|rest| rest.split_whitespace().next()) {
            if !file.ends_with(".metadata") {
                self.file_arrived();
                let name = file.rsplit('/').next().unwrap_or(file);
                self.file = name.split('-').next().unwrap_or(name).replace('_', "-");
                return format!("Downloading {}", self.file);
            }
        }
        if let Some(names) = line.strip_prefix("Installing collected packages: ") {
            self.file_arrived();
            self.packages = names.split(", ").count();
            return self.unpacked(0);
        }
        summarize_line(line)
    }

    /// The same once `count` packages are unpacked.
    pub fn unpacked(&mut self, count: usize) -> String {
        self.unpacked = count.min(self.packages);
        format!("Unpacking: {} of {} packages", self.unpacked, self.packages)
    }

    pub fn is_unpacking(&self) -> bool {
        self.packages > 0
    }

    /// Never goes back, and leaves a fifth for unpacking.
    pub fn percent(&mut self) -> u8 {
        let share = if self.packages > 0 {
            80 + 20 * self.unpacked as u64 / self.packages as u64
        } else {
            80 * (self.arrived + self.received) / self.expected.max(self.arrived + self.size).max(1)
        };
        let percent = u64::from(self.from) + share * u64::from(self.to - self.from) / 100;
        self.shown = self.shown.max(percent.min(99) as u8);
        self.shown
    }

    fn file_arrived(&mut self) {
        self.arrived += self.size;
        (self.received, self.size) = (0, 0);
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
    fn pip_progress_goes_by_bytes_and_then_by_packages() {
        let mut progress = PipProgress::new(10, 60, 200_000_000);
        progress.observe("Collecting torch");
        progress.observe("  Downloading https://example.org/torch-2.0-cp312.whl.metadata (29 kB)");
        assert_eq!(progress.percent(), 10);
        assert_eq!(progress.observe("Downloading torch-2.0-cp312.whl (100.0 MB)"), "Downloading torch");
        assert_eq!(progress.observe("Progress 50000000 of 100000000"), "Downloading torch: 50 of 100 MB");
        assert_eq!(progress.percent(), 20);
        // The last line of a file may be missing: the next one says it is whole.
        progress.observe("Downloading more_itertools-11.2.1-py3-none-any.whl (74 kB)");
        assert_eq!(progress.percent(), 30);
        assert!(!progress.is_unpacking());
        assert_eq!(progress.observe("Installing collected packages: a, b, c, d"), "Unpacking: 0 of 4 packages");
        assert_eq!(progress.percent(), 50);
        progress.unpacked(2);
        assert_eq!(progress.percent(), 55);
        progress.unpacked(9);
        assert_eq!(progress.percent(), 60);
    }

    #[test]
    fn pip_progress_holds_where_more_comes_than_expected() {
        let mut progress = PipProgress::new(0, 100, 10);
        progress.observe("Downloading one-1.whl (1 MB)");
        progress.observe("Progress 1000000 of 1000000");
        assert_eq!(progress.percent(), 80);
        progress.observe("Downloading two-1.whl (3 MB)");
        progress.observe("Progress 1000000 of 3000000");
        assert_eq!(progress.percent(), 80);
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
