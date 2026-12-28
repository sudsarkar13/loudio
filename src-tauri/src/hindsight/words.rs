//! A reason as it may be written down: without what tells about the person.

/// How `process` starts what it says of a tool that failed.
const COMMAND_FAILED: &str = "Command failed:";

/// Kept of a reason.
const MOST: usize = 160;

/// A failure's own words, without places on the disk, addresses, what stands in
/// quotation marks, and long numbers. Two times that differ in nothing else are
/// then the same matter.
pub fn plain(reason: &str) -> String {
    let mut lines = reason.lines().map(str::trim).filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    // A tool that failed says why at the very end, after all it was started with.
    let line = match first.split_once(COMMAND_FAILED) {
        Some((before, _)) => format!("{before}{COMMAND_FAILED} {}", lines.last().unwrap_or_default()),
        None => first.to_string(),
    };
    let line = without_quoted(&line);
    let mut kept: Vec<String> = Vec::new();
    let mut in_path = false;
    for word in line.split_whitespace() {
        // A path may have spaces in it, so it lasts until something ends it.
        if in_path {
            in_path = !word.ends_with([':', ';', ')', ',']);
            continue;
        }
        let bare = word.trim_start_matches(['(', '[', '<']);
        let starts_path = bare.starts_with(['/', '~', '\\']) || bare.chars().nth(1).is_some_and(|second| second == ':' && bare.len() > 2);
        if starts_path {
            in_path = !word.ends_with([':', ';', ')', ',']);
            kept.push("…".into());
        } else if tells(bare) {
            kept.push("…".into());
        } else {
            kept.push(short_numbers(word));
        }
    }
    kept.dedup_by(|next, last| next == "…" && last == "…");
    kept.join(" ").chars().take(MOST).collect()
}

/// A file, an address, or a number made up for one use.
fn tells(word: &str) -> bool {
    let word = word.trim_end_matches([':', ';', ')', ']', '>', ',', '.', '!', '?', '"']);
    let has_digit = word.chars().any(|c| c.is_ascii_digit());
    let is_file = word.rsplit_once('.').is_some_and(|(name, kind)| {
        !name.is_empty() && (1..=5).contains(&kind.len()) && kind.chars().all(|c| c.is_ascii_alphanumeric()) && kind.chars().any(|c| c.is_ascii_alphabetic())
    });
    word.contains(['/', '\\', '@']) || is_file || (has_digit && word.len() >= 8 && word.chars().any(|c| c.is_ascii_alphabetic()))
}

/// "404" says something, "1734612345" does not.
fn short_numbers(word: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    for c in word.chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        out.push_str(if digits.len() > 3 { "#" } else { &digits });
        digits.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

fn without_quoted(line: &str) -> String {
    let mut out = String::new();
    let mut until = None;
    for c in line.chars() {
        match until {
            Some(end) => {
                if c == end {
                    until = None;
                }
            }
            None => {
                until = match c {
                    '“' => Some('”'),
                    '"' => Some('"'),
                    '`' => Some('`'),
                    '«' => Some('»'),
                    _ => None,
                };
                out.push(if until.is_some() { '…' } else { c });
            }
        }
    }
    out
}

/// Whether the reason is not Loudio's: no internet, or a full disk.
pub fn is_outside(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    [
        "could not resolve", "couldn't resolve", "dns error", "network is unreachable", "network is down", "no internet", "internet connection",
        "error sending request", "failed to lookup address", "connection timed out", "operation timed out", "not enough disk space",
        "no space left on device", "not enough space on the disk",
    ]
    .iter()
    .any(|words| reason.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_keeps_nothing_of_the_person() {
        for (reason, expected) in [
            ("Failed to open /Users/asha/My Secret Plan.txt: No such file (os error 2)", "Failed to open … No such file (os error 2)"),
            (r"Could not read C:\Users\Asha\Notes\plan.docx", "Could not read …"),
            ("There is no src/cart.js. Make it with write_file.", "There is no … Make it with write_file."),
            ("“Book for Asha” is not on the page", "… is not on the page"),
            ("asha@example.com was refused", "… was refused"),
            ("HTTP 404 from port 51234", "HTTP 404 from port #"),
            ("dictation-3f2a9c81.wav: Invalid data", "… Invalid data"),
            ("\n  First line\nSecond line", "First line"),
            (
                "Failed to convert with ffmpeg at /opt/bin/ffmpeg: Command failed: /opt/bin/ffmpeg -i /Users/asha/a b.webm\nffmpeg version 8\n[in#0] Bad\nError opening input files: Invalid data found",
                "Failed to convert with ffmpeg at … Command failed: Error opening input files: Invalid data found",
            ),
            ("It didn't answer in time", "It didn't answer in time"),
        ] {
            assert_eq!(plain(reason), expected);
        }
        assert_eq!(plain(&"long ".repeat(100)).chars().count(), 160);
    }

    #[test]
    fn no_internet_is_nobodys_fault() {
        assert!(is_outside("error sending request for url (https://example.com)"));
        assert!(is_outside("curl: (6) Could not resolve host: example.com"));
        assert!(is_outside("Not enough disk space for the model. It needs about 3 GB"));
        assert!(!is_outside("The update file could not be read"));
    }
}
