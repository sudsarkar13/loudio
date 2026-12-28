//! What Loudio can do: for each feature its rows in the Feature guide, how it
//! is known that it worked, and a fixed code for each way it can fail.
//!
//! Both are lines of the log, by where they come from and how they start, so a
//! failure that is logged is noticed. A new row in the guide's table needs an
//! entry here: a test says so.

/// Section 2 of the Feature guide, written by `build.rs`.
const ROWS: &str = include_str!(concat!(env!("OUT_DIR"), "/feature_rows.tsv"));

/// A line of the log: its scope, and how its message starts.
type Line = (&'static str, &'static str);

pub struct Failure {
    pub line: Line,
    /// Never changed once released: reports are matched by it.
    pub code: &'static str,
    pub title: &'static str,
}

pub struct Feature {
    pub id: &'static str,
    /// As the page calls it.
    pub name: &'static str,
    pub part: &'static str,
    /// Its rows in the guide's table. The first says where it works.
    pub rows: &'static [&'static str],
    /// Its code, in `src-tauri/src`: a file, or a folder.
    pub files: &'static [&'static str],
    pub worked: &'static [Line],
    pub failures: &'static [Failure],
}

const fn failure(scope: &'static str, start: &'static str, code: &'static str, title: &'static str) -> Failure {
    Failure { line: (scope, start), code, title }
}

pub const VOICE: &str = "Voice";
pub const CHAT: &str = "Chat";
pub const CODE: &str = "Code";
pub const LOUDIO: &str = "Loudio";

pub const FEATURES: &[Feature] = &[
    Feature {
        id: "dictation",
        name: "Dictation",
        part: VOICE,
        rows: &[
            "Dictation, hold and hands-free",
            "Cancel with Escape or another key",
            "A second dictation key",
            "Any key, or two or three together, as the dictation key",
            "Continue the text around the cursor",
        ],
        files: &["dictation", "transcription.rs", "speech.rs", "phrases.rs", "wav.rs"],
        worked: &[("dictation", "Typed ")],
        failures: &[
            failure("dictation", "The microphone could not be opened", "voice.no-microphone", "The microphone could not be opened"),
            failure("dictation", "Nothing typed", "voice.no-text", "A dictation gave no text"),
            failure("transcribe", "Microphone transcription finished", "voice.no-text", "A dictation gave no text"),
            failure("transcribe", "ffmpeg conversion failed", "voice.not-converted", "The recording could not be converted"),
            failure("transcribe", "The speech engine failed", "voice.engine-failed", "The speech engine failed, and the slower one was used"),
            failure("dictation", "Could not type", "voice.not-typed", "The words could not be typed into the app"),
            failure("dictation", "A dictation took too long", "voice.given-up", "A dictation took so long that it was given up"),
            failure("learn", "Saved a fix to the Dictionary", "voice.heard-wrong", "Words were heard wrongly and corrected"),
        ],
    },
    Feature {
        id: "words",
        name: "Dictionary and learning",
        part: VOICE,
        rows: &["Learning from fixes, learned card", "Dictionary, Snippets, spoken punctuation"],
        files: &["learned.rs", "vocabulary.rs", "spelling.rs"],
        worked: &[("learn", "Saved a fix to the Dictionary")],
        failures: &[failure("learn", "Could not save a fix", "words.not-saved", "A corrected word could not be saved")],
    },
    Feature {
        id: "editing",
        name: "Editing by voice",
        part: VOICE,
        rows: &["Editing selected text by voice, \"fix spelling\""],
        files: &["dictation/fixes.rs"],
        worked: &[("dictation", "Edited the selection")],
        failures: &[failure("dictation", "Could not edit the selection", "editing.failed", "Selected text could not be edited by voice")],
    },
    Feature {
        id: "tones",
        name: "Tones",
        part: VOICE,
        rows: &["Tones: Clearer, Shorter", "Tones: Exact, Light"],
        files: &["rewrite.rs", "rewrite"],
        worked: &[("rewrite", "Rewrote a dictation")],
        failures: &[
            failure("rewrite", "A rewrite failed", "tones.failed", "A dictation could not be reworded"),
            failure("rewrite", "A rewrite was thrown away", "tones.refused", "A rewording was thrown away, as it changed what was said"),
            failure("rewrite", "The model did not start", "tones.no-model", "The rewriting model did not start"),
        ],
    },
    Feature {
        id: "bar",
        name: "The Bar",
        part: VOICE,
        rows: &["The Bar"],
        files: &["dictation/bar.rs", "dictation/bar", "dictation/linux/bar.rs"],
        // It shows each dictation.
        worked: &[("dictation", "Typed ")],
        failures: &[
            failure("bar", "The Bar stays a window", "bar.is-window", "The Bar could take clicks from the app in use"),
            failure("bar", "The Bar's service could not start", "bar.not-started", "The Bar could not be shown"),
        ],
    },
    Feature {
        id: "languages",
        name: "Translation",
        part: VOICE,
        rows: &["Languages and translation"],
        files: &["translation.rs"],
        worked: &[("translate", "Translated transcript")],
        failures: &[
            failure("translate", "Translation failed", "languages.not-translated", "A text could not be translated"),
            failure("translate", "No source language", "languages.not-translated", "A text could not be translated"),
        ],
    },
    Feature {
        id: "files",
        name: "Files and History",
        part: VOICE,
        rows: &["Transcribe a file", "History"],
        files: &["history.rs", "recordings.rs"],
        worked: &[("files", "Transcribed a file")],
        failures: &[
            failure("files", "A file could not be transcribed", "files.not-transcribed", "A file could not be turned into text"),
            failure("history", "A dictation was not saved", "files.not-in-history", "A dictation could not be saved in History"),
        ],
    },
    Feature {
        id: "notes",
        name: "Notes of calls",
        part: VOICE,
        rows: &[
            "Notes: microphone and call sound",
            "Correct a note's lines, learn from them",
            "Correct a note's lines by voice",
            "Names from Google Meet",
            "Offer to take notes in a call",
        ],
        files: &["notes"],
        worked: &[("notes", "A note was finished")],
        failures: &[
            failure("notes", "Notes could not start", "notes.not-started", "Notes could not start"),
            failure("notes", "Recording you", "notes.sound-stopped", "The microphone stopped while notes were taken"),
            failure("notes", "Recording others", "notes.sound-stopped", "The call's sound stopped while notes were taken"),
            failure("notes", "Keeping the call's sound failed", "notes.recording-not-kept", "A note's recording could not be kept"),
            failure("notes", "The recording was not saved", "notes.recording-not-kept", "A note's recording could not be kept"),
            failure("notes", "A note was not saved", "notes.not-saved", "A note could not be saved"),
            failure("notes", "A note piece was not transcribed", "notes.piece-lost", "Part of a call was not written down"),
            failure("notes", "Names from a call cannot be received", "notes.no-names", "Names from a call could not be received"),
        ],
    },
    Feature {
        id: "import",
        name: "Importing a recording",
        part: VOICE,
        rows: &["Import a recording"],
        files: &["notes/import.rs"],
        worked: &[("notes", "A recording was read")],
        failures: &[
            failure("notes", "A recording could not be read", "import.not-read", "A recording could not be imported"),
            failure("notes", "Reading a recording stopped", "import.not-read", "A recording could not be imported"),
        ],
    },
    Feature {
        id: "speakers",
        name: "Speaker labels",
        part: VOICE,
        rows: &["Speaker labels"],
        files: &["notes/speakers.rs", "notes/relabel.rs"],
        worked: &[("notes", "Speakers were told apart")],
        failures: &[failure("notes", "Speakers were not told apart", "speakers.failed", "The speakers in a note could not be told apart")],
    },
    Feature {
        id: "summaries",
        name: "Summaries",
        part: VOICE,
        rows: &["Summaries"],
        files: &["notes/summarize.rs"],
        worked: &[("notes", "A summary was written")],
        failures: &[
            failure("notes", "The model's notes could not be read", "summaries.unreadable", "The model's summary could not be read, and was asked for again"),
            failure("notes", "No summary was written", "summaries.failed", "A note got no summary"),
        ],
    },
    Feature {
        id: "examples",
        name: "Training examples",
        part: VOICE,
        rows: &["Training examples"],
        files: &["examples.rs"],
        worked: &[("examples", "Kept an example")],
        failures: &[failure("examples", "Could not keep the example", "examples.not-kept", "A training example could not be kept")],
    },
    Feature {
        id: "chat",
        name: "Answers in Chat",
        part: CHAT,
        rows: &["Chat, with documents"],
        files: &["work"],
        worked: &[("chat", "Answered")],
        failures: &answers("chat"),
    },
    Feature {
        id: "code",
        name: "Tasks in Code",
        part: CODE,
        rows: &["Code: projects, files, changes with your OK, undo"],
        files: &["work/projects.rs", "work/files.rs", "work/diff.rs"],
        worked: &[("code", "Answered")],
        failures: &answers("code"),
    },
    Feature {
        id: "browser",
        name: "Browser",
        part: CODE,
        rows: &["Browser in Code, with notes on pages"],
        files: &["browser", "work/browsing.rs"],
        worked: &[("browser", "A step worked")],
        failures: &steps("browser"),
    },
    Feature {
        id: "servers",
        name: "Dev servers",
        part: CODE,
        rows: &["Dev servers"],
        files: &["work/servers.rs"],
        worked: &[("servers", "A server started")],
        failures: &[failure("servers", "A server did not start", "servers.not-started", "A project's server did not start")],
    },
    Feature {
        id: "computer",
        name: "Looking after the computer",
        part: CHAT,
        rows: &["The computer: looking, cleaning, closing programs", "Admin mode"],
        files: &[
            "work/computer.rs", "work/clean.rs", "work/sweep.rs", "work/builds.rs", "work/stop.rs", "work/warn.rs",
            "work/admin.rs", "work/admin_mode.rs", "work/admin_mode", "admin_helper",
        ],
        worked: &[("computer", "A step worked")],
        failures: &steps("computer"),
    },
    Feature {
        id: "memory",
        name: "Memory",
        part: CHAT,
        rows: &["Memory"],
        files: &["work/memory.rs"],
        worked: &[("memory", "A step worked")],
        failures: &steps("memory"),
    },
    Feature {
        id: "read-aloud",
        name: "Read aloud",
        part: CHAT,
        rows: &["Read aloud"],
        files: &["work/voice.rs", "work/aloud.rs", "work/spoken.rs"],
        worked: &[("read-aloud", "Read an answer")],
        failures: &[failure("read-aloud", "An answer was not read", "read-aloud.failed", "An answer could not be read aloud")],
    },
    Feature {
        id: "models",
        name: "Downloading models",
        part: LOUDIO,
        rows: &["Models, in Settings"],
        files: &["model_info.rs", "download.rs", "download", "disk.rs"],
        worked: &[("download", "Downloaded")],
        failures: &[failure("download", "A download failed", "models.not-downloaded", "A download failed")],
    },
    Feature {
        id: "setup",
        name: "Setup",
        part: LOUDIO,
        rows: &["Package", "System Readiness"],
        files: &["system_readiness.rs", "binaries.rs", "bootstrap.rs", "own_tools.rs", "windows_tools.rs", "install_flavor.rs"],
        worked: &[("setup", "Installed")],
        failures: &[failure("setup", "A part was not installed", "setup.not-installed", "A part Loudio needs could not be installed")],
    },
    Feature {
        id: "updates",
        name: "Updates",
        part: LOUDIO,
        rows: &["Updates from inside the app"],
        files: &["versions.rs"],
        worked: &[("update", "No update available"), ("update", "Update installed"), ("update", "Update downloaded")],
        failures: &[
            failure("update", "Automatic update failed", "updates.failed", "Loudio could not update itself"),
            failure("update", "Update install failed", "updates.failed", "Loudio could not update itself"),
            failure("update", "Update check failed", "updates.not-checked", "Loudio could not look for updates"),
        ],
    },
    Feature {
        id: "hindsight",
        name: "Hindsight",
        part: LOUDIO,
        rows: &["Hindsight"],
        files: &["hindsight", "diagnostics.rs"],
        // Its notes say of themselves that they were written.
        worked: &[("app", "Loudio started")],
        failures: &[
            failure("hindsight", "The notes could not be read", "hindsight.unreadable", "Hindsight's notes could not be read and were begun anew"),
            failure("hindsight", "Feedback was not kept", "hindsight.not-kept", "Feedback could not be kept"),
            failure("hindsight", "An issue was not kept", "hindsight.issue-not-kept", "A change to an issue could not be kept"),
            failure("hindsight", "Signing in to GitHub failed", "hindsight.not-signed-in", "Signing in to GitHub failed"),
            failure("hindsight", "An issue was not posted", "hindsight.not-posted", "An approved issue could not be posted"),
            failure("hindsight", "An issue was not taken back", "hindsight.not-taken-back", "An issue could not be taken back from GitHub"),
        ],
    },
    // Last: what belongs to no other feature is put here.
    Feature {
        id: "window",
        name: "The app window",
        part: LOUDIO,
        rows: &["App window", "The window's own top row, back and forward", "Tray icon and menu", "Open at login"],
        files: &["lib.rs", "tray.rs", "commands.rs", "models.rs", "mac_window.rs"],
        worked: &[("window", "Opened")],
        failures: &[
            failure("app", "Loudio closed without being quit", "app.closed", "Loudio closed without being quit"),
            failure("app", "Part of Loudio stopped", "app.panic", "A part of Loudio stopped"),
            failure("ui", "", "window.error", "Something in the window failed"),
            failure("settings", "The settings could not be saved", "window.settings-not-saved", "The settings could not be saved"),
        ],
    },
];

/// What can go wrong with a step of Chat or Code.
const fn steps(scope: &'static str) -> [Failure; 2] {
    [
        failure(scope, "A step failed", "work.step-failed", "A step failed"),
        failure(scope, "A step was undone", "work.undone", "A change was undone soon after it was made"),
    ]
}

const fn answers(scope: &'static str) -> [Failure; 5] {
    let [failed, undone] = steps(scope);
    [
        failed,
        undone,
        failure(scope, "Nothing was done", "work.not-done", "Loudio had to say that nothing was done"),
        failure(scope, "No answer", "work.no-answer", "A message got no proper answer"),
        failure(scope, "The chat was not saved", "work.not-saved", "A chat or task could not be saved"),
    ]
}

/// Lines that warn of nothing that failed: a slip of the key.
const NO_FAILURE: &[Line] = &[
    ("dictation", "Nothing typed: That was too short"),
    ("dictation", "Nothing typed: Nothing was heard"),
];

pub fn is_no_failure(scope: &str, message: &str) -> bool {
    NO_FAILURE.iter().any(|line| starts(*line, scope, message))
}

pub fn starts((scope, start): Line, of: &str, message: &str) -> bool {
    scope == of && message.starts_with(start)
}

pub fn get(id: &str) -> &'static Feature {
    FEATURES.iter().find(|feature| feature.id == id).unwrap_or(&FEATURES[FEATURES.len() - 1])
}

/// The feature a source file belongs to, by the longest path that fits.
pub fn of_file(file: &str) -> &'static Feature {
    let file = file.replace('\\', "/");
    let file = file.trim_start_matches("src/");
    let fits = |of: &str| file == of || file.strip_prefix(of).is_some_and(|rest| rest.starts_with('/'));
    FEATURES
        .iter()
        .flat_map(|feature| feature.files.iter().filter(|of| fits(of)).map(move |of| (of.len(), feature)))
        .max_by_key(|(length, _)| *length)
        .map_or(get("window"), |(_, feature)| feature)
}

fn cells(row: &str) -> Option<Vec<&'static str>> {
    ROWS.lines().map(|line| line.split('\t').collect::<Vec<_>>()).find(|cells| cells[0] == row)
}

/// Whether the guide says that this system does not have it yet.
pub fn is_missing_here(feature: &Feature) -> bool {
    let system = if cfg!(target_os = "macos") { 1 } else if cfg!(target_os = "linux") { 2 } else { 3 };
    feature.rows.first().and_then(|row| cells(row)).and_then(|cells| cells.get(system).copied()).is_some_and(|cell| cell.starts_with("Not built"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_of_the_guide_is_watched_once() {
        for line in ROWS.lines() {
            let row = line.split('\t').next().unwrap();
            let count = FEATURES.iter().flat_map(|feature| feature.rows).filter(|known| **known == row).count();
            assert_eq!(count, 1, "“{row}” is in the Feature guide, section 2. Add it to one feature in hindsight/features.rs.");
        }
        for row in FEATURES.iter().flat_map(|feature| feature.rows) {
            assert!(cells(row).is_some_and(|cells| cells.len() >= 4), "“{row}” is not a row of section 2 of the Feature guide.");
        }
    }

    #[test]
    fn every_feature_says_how_it_works_and_fails() {
        let mut codes = std::collections::HashMap::new();
        for feature in FEATURES {
            assert!(!feature.worked.is_empty() && !feature.failures.is_empty() && !feature.files.is_empty(), "{}", feature.id);
            for file in feature.files {
                assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file).exists(), "{file}");
            }
            for failure in feature.failures {
                // One code may have two lines, never two meanings.
                let start = failure.code.split('.').next().unwrap();
                assert_eq!(*codes.entry(failure.code).or_insert(start), start);
            }
        }
    }

    /// A line renamed in the code would no longer be noticed.
    #[test]
    fn every_line_is_written_somewhere() {
        fn read(dir: &std::path::Path, text: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() && path.file_name().unwrap() != "hindsight" {
                    read(&path, text);
                } else if path.extension().is_some_and(|kind| ["rs", "ts", "tsx"].iter().any(|known| kind == *known)) {
                    text.push_str(&std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut code = String::new();
        read(&root.join("src"), &mut code);
        read(&root.join("../components"), &mut code);
        code.push_str(include_str!("mod.rs").split("#[cfg(test)]").next().unwrap());
        for feature in FEATURES {
            for (scope, start) in feature.worked.iter().copied().chain(feature.failures.iter().map(|failure| failure.line)) {
                // “Recording you” is put together from two words, and these two are Hindsight's own.
                if start.starts_with("Recording ") || scope == "app" || scope == "hindsight" {
                    continue;
                }
                assert!(code.contains(&format!("\"{start}")), "{scope}: “{start}” is written nowhere");
            }
        }
    }

    /// Or no picture could be taken for its issues.
    #[test]
    fn every_feature_is_on_a_page() {
        let pages = include_str!("../../../components/home/hindsight/shotPages.ts");
        for feature in FEATURES.iter().filter(|feature| feature.id != "hindsight") {
            assert!(pages.contains(&format!("\"{}\"", feature.id)), "{} is on no page of shotPages.ts", feature.id);
        }
    }

    #[test]
    fn a_file_belongs_to_the_nearest_feature() {
        assert_eq!(of_file("src/notes/import.rs").id, "import");
        assert_eq!(of_file("src/notes/store.rs").id, "notes");
        assert_eq!(of_file(r"src\work\engine.rs").id, "chat");
        assert_eq!(of_file("src/rewrite/converse.rs").id, "tones");
        assert_eq!(of_file("/registry/src/tao-0.34.6/src/window.rs").id, "window");
    }
}
