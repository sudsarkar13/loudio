//! Hindsight notices what goes wrong in Loudio, and what goes well, and keeps
//! notes of it on this computer, with what the person tells it on its page.
//! It prepares issues for GitHub from them. One is posted only when the person
//! presses for it, signed in or in the browser (`post`).
//!
//! It listens to the log: every failure Loudio writes there is noticed. No model
//! takes part in that; the rewriting model only tidies the person's own feedback,
//! when they ask for it (`write`). What it may note by itself is in `words` and `said`: never what
//! was dictated, written in a chat or read from a file.
//!
//! The plan is in `docs/HINDSIGHT_PLAN.md`; this is its steps H1 and
//! H2, and of H3 the issues.

pub mod account;
mod book;
mod ended;
mod features;
mod github;
mod issue;
mod key;
pub mod page;
mod post;
mod report;
mod said;
mod shot;
mod words;
mod write;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use anyhow::Result;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::{
    diagnostics::{say, DiagnosticEvent},
    paths::app_data_dir,
};
use book::{Book, Kind, Matter, Sight, Timed};

/// One change of the notes at a time.
static STORE: Mutex<()> = Mutex::new(());

/// A change undone within this was not what the person wanted.
const SOON_MS: u64 = 5 * 60 * 1_000;

pub fn dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("hindsight");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn now_ms() -> u64 {
    crate::paths::to_epoch_ms(std::time::SystemTime::now()) as u64
}

/// Opens the notes, and saves them if `change` says that it changed them.
fn change(dir: &Path, change: impl FnOnce(&mut Book) -> bool) -> Result<()> {
    let _one = STORE.lock().unwrap_or_else(|broken| broken.into_inner());
    let path = dir.join("notes.json");
    let mut unreadable = false;
    let mut book = match fs::read(&path) {
        Ok(text) => serde_json::from_slice(&text).unwrap_or_else(|_| {
            // Kept, to be looked at: these notes may be all there is of a failure.
            let _ = fs::rename(&path, dir.join("notes.unreadable.json"));
            unreadable = true;
            Book::default()
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Book::default(),
        Err(error) => return Err(error.into()),
    };
    if unreadable {
        let failure = &features::get("hindsight").failures[0];
        let matter = Matter::new(features::get("hindsight"), failure.code, failure.title);
        book.take(Sight::Seen(matter), env!("CARGO_PKG_VERSION"), now_ms());
    }
    let is_named = book.name_notes();
    let before = book.pictures();
    if change(&mut book) || unreadable || is_named {
        // Whole, then moved: a crash must not leave half of it.
        let part = dir.join("notes.json.part");
        fs::write(&part, serde_json::to_vec_pretty(&book)?)?;
        fs::rename(part, path)?;
        // Whatever took a note away, its pictures go with it.
        for name in before.difference(&book.pictures()) {
            if let Err(error) = fs::remove_file(dir.join("pictures").join(name)) {
                eprintln!("Hindsight could not delete a picture: {error}");
            }
        }
    }
    Ok(())
}

/// Every line of the log comes through here.
pub fn hear(app: &AppHandle, event: &DiagnosticEvent) {
    // The window restarts Loudio itself after an update, without quitting it.
    if event.scope == "update" && event.message.starts_with("Relaunching") {
        quit(app);
    }
    let sights = read(event);
    if sights.is_empty() {
        return;
    }
    let version = app.package_info().version.to_string();
    let mut unseen = None;
    let taken = dir(app).and_then(|dir| {
        change(&dir, |book| {
            for sight in sights {
                let id = book.take(sight, &version, now_ms());
                unseen = id.filter(|id| book.notes.iter().any(|note| &note.id == id && note.wants_shot())).or(unseen.take());
            }
            true
        })
    });
    // The window covers what is private in the picture, so it is asked.
    if let Some(id) = unseen {
        let _ = app.emit_to("main", "hindsight://failed", id);
    }
    if let Err(error) = taken {
        eprintln!("Hindsight could not write its notes: {error:#}");
    }
}

/// What a line of the log says went well or wrong.
fn read(event: &DiagnosticEvent) -> Vec<Sight> {
    let (scope, message, fields) = (event.scope.as_str(), event.message.as_str(), &event.fields);
    if features::is_no_failure(scope, message) {
        return Vec::new();
    }
    if let Some(timed) = timed(scope, fields) {
        return timed;
    }
    if scope == SAID {
        return noted_in_chat(message, fields).into_iter().collect();
    }
    let has_failed = event.level != "info";
    let mut sights = Vec::new();
    let mut is_known = false;
    for feature in features::FEATURES {
        if let Some(failure) = feature.failures.iter().find(|failure| features::starts(failure.line, scope, message)) {
            // Lines such as "Microphone transcription finished" are written either way.
            let counts = has_failed || !matches!(fields["ok"], Value::Bool(true)) && !message.starts_with("Recording ");
            if counts {
                is_known = true;
                let mut matter = Matter::new(feature, failure.code, failure.title);
                describe(&mut matter, message, fields);
                sights.push(Sight::Seen(matter));
            }
        }
        if !has_failed && feature.worked.iter().any(|line| features::starts(*line, scope, message)) {
            sights.push(Sight::Worked(feature.id));
        }
    }
    // A failure nobody gave a code to is still one.
    if has_failed && !is_known {
        let mut matter = Matter::new(features::get("window"), &format!("other.{scope}"), "Something failed that has no name yet");
        describe(&mut matter, message, fields);
        if let Some((what, why)) = message.split_once(": ") {
            matter.detail = words::plain(&format!("{what}: {why}"));
        } else {
            let what = words::plain(message);
            matter.detail = if matter.detail.is_empty() { what } else { format!("{what}: {}", matter.detail) };
        }
        sights.push(Sight::Seen(matter));
    }
    sights
}

fn describe(matter: &mut Matter, message: &str, fields: &Value) {
    let text = |name: &str| fields[name].as_str();
    let reason = text("detail").or(text("errorMessage")).or(text("error")).or(message.split_once(": ").map(|(_, reason)| reason));
    if let Some(reason) = reason {
        if words::is_outside(reason) {
            matter.kind = Kind::Outside;
        }
        matter.detail = words::plain(reason);
    }
    // Of Loudio's own making, so nothing has to be left out.
    if let Some(with) = text("with") {
        matter.detail = if matter.detail.is_empty() { with.into() } else { format!("{with}: {}", matter.detail) };
    }
    if let Some(feature) = text("feature") {
        let feature = features::get(feature);
        (matter.feature, matter.part) = (feature.id, feature.part);
    }
    matter.chat = text("chat").map(str::to_string);
}

// --- Voice -------------------------------------------------------------------------

/// How long a dictation of `sound_ms` took, to learn what is usual here.
pub fn dictated(app: &AppHandle, sound_ms: u64, took_ms: u64, response: &crate::models::TranscriptionResponse, tone: &str) {
    let speech_ms = response.elapsed_ms as u64;
    let fields = json!({
        "soundMs": sound_ms,
        "speechMs": speech_ms,
        "toneMs": took_ms.saturating_sub(speech_ms),
        "model": response.model_used,
        "tone": tone,
    });
    say(app, "info", TIMING, "Dictated", fields);
}

const TIMING: &str = "timing";

fn timed(scope: &str, fields: &Value) -> Option<Vec<Sight>> {
    let ms = |name: &str| fields[name].as_u64();
    if scope != TIMING {
        return None;
    }
    // The other line of this scope has no length of sound to compare by.
    let (Some(sound_ms), Some(speech_ms), Some(tone_ms)) = (ms("soundMs"), ms("speechMs"), ms("toneMs")) else {
        return Some(Vec::new());
    };
    // A model of the person's own can be a place on the disk.
    let words = |name: &str| fields[name].as_str().filter(|word| !word.contains(['/', '\\'])).unwrap_or("another model").to_string();
    Some(vec![
        Sight::Timed(Timed { feature: "dictation", work: format!("Speech to text with {}", words("model")), sound_ms, took_ms: speech_ms }),
        Sight::Timed(Timed { feature: "tones", work: format!("Tone {}", words("tone")), sound_ms, took_ms: tone_ms }),
    ])
}

/// Says how a download or an install ended. One that was paused did not fail.
pub fn fetched<T>(app: &AppHandle, scope: &str, what: &str, result: &Result<T>) {
    let (good, bad) = if scope == "setup" { ("Installed", "A part was not installed") } else { ("Downloaded", "A download failed") };
    match result {
        Ok(_) => say(app, "info", scope, good, json!({ "with": what })),
        Err(error) if crate::download::was_paused(error) => {}
        Err(error) => say(app, "error", scope, bad, json!({ "with": what, "detail": format!("{error:#}") })),
    }
}

// --- Chat and Code -----------------------------------------------------------------

/// The scope of what is noted of a message.
const SAID: &str = "said";

/// Looks at what the person wrote: something Chat does not do, a problem, a wish.
pub fn asked(app: &AppHandle, chat: &str, is_chat: bool, at_ms: u64, message: &str) {
    // Code has the browser and the project, so much of it is possible there.
    if let Some(asked) = said::asked_for(message).filter(|_| is_chat) {
        return say(app, "info", SAID, asked.code, json!({ "chat": chat }));
    }
    if let Some(remark) = said::remark(message) {
        let code = match remark {
            said::Remark::Problem => PROBLEM,
            said::Remark::Wish => WISH,
        };
        say(app, "info", SAID, code, json!({ "chat": chat, "atMs": at_ms, "isChat": is_chat }));
    }
}

const PROBLEM: &str = "said.problem";
const WISH: &str = "said.wish";
const CANNOT: &str = "said.cannot";

/// An answer that says Loudio cannot do it, to a message that `asked` had not
/// noted already.
pub fn answered(app: &AppHandle, chat: &str, is_chat: bool, at_ms: u64, message: &str, answer: &str) {
    say(app, "info", if is_chat { "chat" } else { "code" }, "Answered", Value::Null);
    let is_noted = is_chat && said::asked_for(message).is_some() || said::remark(message).is_some();
    if !is_noted && said::says_it_cannot(answer) {
        say(app, "info", SAID, CANNOT, json!({ "chat": chat, "atMs": at_ms, "isChat": is_chat }));
    }
}

fn noted_in_chat(code: &str, fields: &Value) -> Option<Sight> {
    let chat = fields["chat"].as_str().map(str::to_string);
    if let Some(asked) = said::by_code(code) {
        let mut matter = Matter::new(features::get("chat"), asked.code, &format!("Chat was asked to {}", asked.what));
        match asked.instead {
            Some((feature, place)) => {
                let feature = features::get(feature);
                matter.feature = feature.id;
                matter.kind = if features::is_missing_here(feature) { Kind::Known } else { Kind::HardToFind };
                matter.detail = format!("It is in Loudio: {place}");
            }
            None => matter.kind = Kind::Missing,
        }
        matter.chat = chat;
        return Some(Sight::Seen(matter));
    }
    let title = match code {
        PROBLEM => "A problem was told in a chat",
        WISH => "A wish was told in a chat",
        CANNOT => "Loudio answered that it cannot do something",
        _ => return None,
    };
    let feature = if fields["isChat"].as_bool() == Some(false) { "code" } else { "chat" };
    let mut matter = Matter::new(features::get(feature), code, title);
    matter.kind = Kind::ToSort;
    matter.chat = chat;
    matter.said_at = fields["atMs"].as_u64();
    Some(Sight::Seen(matter))
}

/// How a step ended. `given` are the call's own words, left out of the reason.
pub fn step(app: &AppHandle, feature: &str, chat: &str, tool: &str, given: &Value, failed: Option<&str>) {
    let Some(reason) = failed else {
        return say(app, "info", feature, "A step worked", json!({ "with": tool }));
    };
    let mut reason = reason.to_string();
    let mut given: Vec<&str> = given.as_object().into_iter().flatten().filter_map(|(_, value)| value.as_str()).filter(|text| text.len() > 2).collect();
    given.sort_by_key(|text| std::cmp::Reverse(text.len()));
    for text in given {
        reason = reason.replace(text, "…");
    }
    // "7 is not on the page" and "8 is not on the page" are one matter.
    let reason: Vec<&str> =
        reason.lines().next().unwrap_or_default().split(' ').map(|word| if !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) { "#" } else { word }).collect();
    say(app, "warn", feature, "A step failed", json!({ "with": tool, "detail": words::plain(&reason.join(" ")), "chat": chat }));
}

/// A change was undone. Later than soon, it says nothing about the change.
pub fn undone(app: &AppHandle, feature: &str, chat: &str, tool: &str, made_ms: u64) {
    if now_ms().saturating_sub(made_ms) <= SOON_MS {
        say(app, "warn", feature, "A step was undone", json!({ "with": tool, "chat": chat }));
    }
}

/// Deleting a chat deletes what was noted from it.
pub fn forget_chat(app: &AppHandle, chat: &str) {
    let forgotten = dir(app).and_then(|dir| change(&dir, |book| book.forget_chat(chat)));
    if let Err(error) = forgotten {
        eprintln!("Hindsight could not forget a chat: {error:#}");
    }
}

// --- Start and end -----------------------------------------------------------------

/// Says that Loudio runs, and notes if it had stopped without being quit.
pub fn start(app: &AppHandle) {
    let handle = app.clone();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        before(panic);
        // Its message can hold a piece of a text, so only the place is kept.
        let place = panic.location().map(|at| (at.file().to_string(), at.line()));
        let handle = handle.clone();
        // On a thread of its own: this one may hold what writing needs.
        let _ = std::thread::Builder::new().spawn(move || {
            let (file, line) = place.unwrap_or_default();
            let feature = features::of_file(&file).id;
            let file = file.replace('\\', "/");
            let file = file.rsplit_once("registry/src/").and_then(|(_, rest)| rest.split_once('/')).map_or(file.as_str(), |(_, rest)| rest);
            say(&handle, "error", "app", "Part of Loudio stopped", json!({ "with": format!("{file}, line {line}"), "feature": feature }));
        });
    }));

    if let Ok(dir) = dir(app) {
        post::clear_folder(&dir);
    }
    let version = app.package_info().version.to_string();
    if dir(app).is_ok_and(|dir| ended::begin(&dir, &ended::Running::now(&version))) {
        say(app, "error", "app", "Loudio closed without being quit", Value::Null);
    }
    say(app, "info", "app", "Loudio started", json!({ "version": version }));
}

pub fn quit(app: &AppHandle) {
    if let Ok(dir) = dir(app) {
        ended::end(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(level: &str, scope: &str, message: &str, fields: Value) -> DiagnosticEvent {
        DiagnosticEvent { level: level.into(), scope: scope.into(), message: message.into(), fields }
    }

    fn matter(event: DiagnosticEvent) -> Matter {
        let mut sights = read(&event);
        assert_eq!(sights.len(), 1, "{sights:?}");
        match sights.remove(0) {
            Sight::Seen(matter) => matter,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_failed_update_is_a_problem_and_no_internet_is_not() {
        let failed = |reason: &str| matter(event("warn", "update", "Automatic update failed", json!({ "errorMessage": reason, "windowMode": "general" })));
        let broken = failed("The update file could not be read");
        assert_eq!((broken.kind, broken.code.as_str(), broken.feature), (Kind::Problem, "updates.failed", "updates"));
        assert_eq!(broken.detail, "The update file could not be read");
        assert_eq!(failed("error sending request for url (https://example.com/x.json)").kind, Kind::Outside);
    }

    #[test]
    fn slips_and_plain_lines_are_not_noted() {
        assert!(read(&event("warn", "dictation", "Nothing typed: That was too short to hear.", Value::Null)).is_empty());
        assert!(read(&event("info", "notes", "Recording you", json!({ "frames": 1 }))).is_empty());
        assert!(read(&event("info", "notes", "Recording others started", Value::Null)).is_empty());
        assert!(read(&event("info", "transcribe", "Microphone transcription finished", json!({ "ok": true }))).is_empty());
        assert!(read(&event("info", "timing", "Transcribed", json!({ "speechMs": 9, "words": 2 }))).is_empty());
    }

    #[test]
    fn a_fix_counts_for_learning_and_against_hearing() {
        let sights = read(&event("info", "learn", "Saved a fix to the Dictionary", json!({ "heard": "ashaa", "intended": "Asha", "with": "hi, small" })));
        assert!(sights.contains(&Sight::Worked("words")));
        let seen = sights.iter().find_map(|sight| if let Sight::Seen(matter) = sight { Some(matter) } else { None }).unwrap();
        assert_eq!((seen.code.as_str(), seen.detail.as_str()), ("voice.heard-wrong", "hi, small"));
        assert!(!format!("{sights:?}").to_lowercase().contains("asha"));
    }

    #[test]
    fn a_failure_without_a_code_is_still_noted() {
        let unknown = matter(event("error", "somewhere", "A new thing broke: /Users/asha/x: gone", Value::Null));
        assert_eq!((unknown.code.as_str(), unknown.detail.as_str()), ("other.somewhere", "A new thing broke: … gone"));
        let unknown = matter(event("warn", "agent-bridge", "Unhandled action", json!({ "error": "no" })));
        assert_eq!(unknown.detail, "Unhandled action: no");
    }

    /// The model's reply holds what was said in a call.
    #[test]
    fn a_reply_in_the_log_does_not_reach_the_notes() {
        let unread = matter(event("warn", "notes", "The model's notes could not be read", json!({ "reply": "Asha pays 500" })));
        assert!(unread.detail.is_empty());
    }

    #[test]
    fn a_step_belongs_to_its_feature_and_its_chat() {
        let failed = matter(event("warn", "browser", "A step failed", json!({ "with": "click", "detail": "… is not on the page", "chat": "c1" })));
        assert_eq!((failed.feature, failed.part, failed.chat.as_deref()), ("browser", "Code", Some("c1")));
        assert_eq!(failed.detail, "click: … is not on the page");
        let stopped = matter(event("error", "app", "Part of Loudio stopped", json!({ "with": "src/notes/store.rs, line 12", "feature": "notes" })));
        let unsaved = matter(event("error", "code", "The chat was not saved", json!({ "detail": "Permission denied (os error 13)", "chat": "c1" })));
        assert_eq!((unsaved.feature, unsaved.code.as_str(), unsaved.detail.as_str()), ("code", "work.not-saved", "Permission denied (os error 13)"));
        assert_eq!((unsaved.kind, unsaved.chat.as_deref()), (Kind::Problem, Some("c1")));
        assert_eq!((stopped.feature, stopped.part, stopped.detail.as_str()), ("notes", "Voice", "src/notes/store.rs, line 12"));
    }

    #[test]
    fn what_was_asked_is_sorted() {
        let noted = |code: &str| matter(event("info", SAID, code, json!({ "chat": "c1", "atMs": 5, "isChat": true })));
        let mail = noted("asked.email");
        assert_eq!((mail.kind, mail.title.as_str(), mail.said_at), (Kind::Missing, "Chat was asked to send an e-mail", None));
        let file = noted("asked.transcribe");
        assert_eq!((file.kind, file.feature), (Kind::HardToFind, "files"));
        let wish = noted(WISH);
        assert_eq!((wish.kind, wish.said_at, wish.chat.as_deref()), (Kind::ToSort, Some(5), Some("c1")));
    }

    #[test]
    fn notes_are_kept_and_unreadable_ones_put_aside() {
        let dir = std::env::temp_dir().join(format!("loudio-hindsight-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let once = || {
            change(&dir, |book| {
                book.take(Sight::Worked("chat"), "1", 1);
                true
            })
            .unwrap()
        };
        once();
        once();
        let kept = || serde_json::from_slice::<Book>(&fs::read(dir.join("notes.json")).unwrap()).unwrap().worked["chat"]["1"].times;
        assert_eq!(kept(), 2);
        fs::write(dir.join("notes.json"), "{half").unwrap();
        once();
        assert_eq!(kept(), 1);
        assert_eq!(fs::read_to_string(dir.join("notes.unreadable.json")).unwrap(), "{half");
        fs::remove_dir_all(dir).unwrap();
    }

    /// What Hindsight would have noted from a real log:
    /// `HINDSIGHT_LOG=<file> cargo test --lib -- --ignored --nocapture a_real_log`
    #[test]
    #[ignore = "needs a log"]
    fn a_real_log() {
        let text = fs::read(std::env::var("HINDSIGHT_LOG").unwrap()).unwrap();
        let (mut book, mut unread) = (Book::default(), 0);
        for line in String::from_utf8_lossy(&text).lines() {
            match serde_json::from_str::<DiagnosticEvent>(line) {
                Ok(event) => read(&event).into_iter().for_each(|sight| drop(book.take(sight, "?", 0))),
                Err(_) => unread += 1,
            }
        }
        for note in &book.notes {
            println!("{:>4} × {:?} {} [{}] {} | {}", note.times, note.kind, note.code, note.feature, note.title, note.detail);
        }
        println!("worked: {:?}\n{unread} lines could not be read", book.worked);
    }
}
