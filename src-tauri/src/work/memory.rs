//! What Chat remembers about the person: short notes in one file,
//! `memory.json`, the same on every system. It is read fresh before every
//! change and written whole, so a file copied in while Loudio runs is kept.
//! Nothing here is sent anywhere.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;

use super::chats::now_ms;
use crate::paths::app_data_dir;

pub const REMEMBER: &str = "remember";
pub const FORGET: &str = "forget_note";
pub const MOST_NOTES: usize = 200;
pub const MOST_CHARS: usize = 160;
const FILE: &str = "memory.json";
const REJECTED: &str = "memory.rejected.json";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Person,
    Work,
    Likes,
    Other,
}

impl Kind {
    fn from_word(word: &str) -> Self {
        match word.trim().to_lowercase().as_str() {
            "work" => Self::Work,
            "likes" => Self::Likes,
            "other" => Self::Other,
            _ => Self::Person,
        }
    }
}

/// Who made a note.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    You,
    Chat,
    Import,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Never changes and is never given to another note.
    pub number: u32,
    pub text: String,
    #[serde(default)]
    pub kind: Kind,
    pub by: By,
    pub made_ms: u64,
    pub changed_ms: u64,
    #[serde(default)]
    pub used_ms: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Memory {
    #[serde(default)]
    version: u32,
    /// The number the next note gets.
    #[serde(default)]
    next: u32,
    #[serde(default)]
    notes: Vec<Note>,
}

impl Memory {
    fn number(&mut self) -> u32 {
        let highest = self.notes.iter().map(|note| note.number).max().unwrap_or(0);
        self.next = self.next.max(highest + 1).max(1);
        self.next += 1;
        self.next - 1
    }

    fn find(&self, number: u32) -> Result<usize> {
        self.notes
            .iter()
            .position(|note| note.number == number)
            .ok_or_else(|| anyhow!("There is no note {number}."))
    }

    /// The note that says the same, other than `except`.
    fn same(&self, text: &str, except: Option<u32>) -> Option<&Note> {
        let key = plain(text);
        self.notes.iter().find(|note| Some(note.number) != except && plain(&note.text) == key)
    }
}

pub fn is_tool(name: &str) -> bool {
    name == REMEMBER || name == FORGET
}

/// The person lets the model offer notes: Settings, Memory, "Learn from chats".
/// The note a message plainly asks to keep: "Remember that I like tea",
/// "Please remember: my desk is 4B". Loudio shows that card itself. "Do you
/// remember…?" is a question, not a request.
pub fn asked_to_remember(text: &str) -> Option<String> {
    let lower = text.trim().to_lowercase();
    let starts = ["please remember", "remember", "can you remember", "could you remember", "will you remember"];
    let start = starts.iter().find(|start| lower.starts_with(*start))?;
    let rest = text.trim()[start.len()..].trim_start_matches([' ', ':', ',']);
    let rest = rest.strip_prefix("that ").or_else(|| rest.strip_prefix("That ")).unwrap_or(rest);
    let rest = rest.trim().trim_end_matches(['.', '!', '?']).trim();
    if rest.is_empty() || lower.ends_with('?') && !start.contains("you") {
        return None;
    }
    let mut chars = rest.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

pub fn learning(app: &AppHandle) -> bool {
    crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .map_or(true, |settings| settings.learn_from_chats)
}

// --- The file ---------------------------------------------------------------------

/// Every writer goes through this, one at a time.
static STORE: Mutex<()> = Mutex::new(());

fn path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app_data_dir(app)?.join(FILE))
}

fn load_from(path: &Path) -> Result<Memory> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
            anyhow!("memory.json could not be read, so Loudio leaves it as it is. Fix it or move it away to start again.")
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Memory::default()),
        Err(error) => Err(error).context("memory.json could not be read"),
    }
}

fn save_to(path: &Path, memory: &Memory) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec_pretty(&Memory { version: 1, next: memory.next, notes: memory.notes.clone() })?)?;
    Ok(fs::rename(partial, path)?)
}

/// Reads the file as it is now, changes it and writes it whole.
fn change_at<T>(path: &Path, change: impl FnOnce(&mut Memory) -> Result<T>) -> Result<T> {
    let _one = STORE.lock().map_err(|_| anyhow!("The memory is busy. Try again."))?;
    let mut memory = load_from(path)?;
    let done = change(&mut memory)?;
    save_to(path, &memory)?;
    Ok(done)
}

pub fn list(app: &AppHandle) -> Result<Vec<Note>> {
    Ok(load_from(&path(app)?)?.notes)
}

/// The file as it is, to be saved elsewhere.
pub fn export(app: &AppHandle) -> Result<String> {
    let memory = load_from(&path(app)?)?;
    Ok(serde_json::to_string_pretty(&Memory { version: 1, ..memory })?)
}

// --- What a note may say -----------------------------------------------------------

/// One line of up to 160 characters, never a secret.
pub fn checked(text: &str) -> Result<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.trim_matches(|c: char| c == '"' || c == '“' || c == '”').trim().to_string();
    if text.is_empty() {
        return Err(anyhow!("The note is empty."));
    }
    if text.chars().count() > MOST_CHARS {
        return Err(anyhow!("A note is one line of up to {MOST_CHARS} characters. Say it shorter."));
    }
    if is_secret(&text) {
        return Err(anyhow!("Passwords, PINs, card and bank numbers, keys and tokens are never kept."));
    }
    Ok(text)
}

fn is_secret(text: &str) -> bool {
    let lower = text.to_lowercase();
    const WORDS: [&str; 18] = [
        "password", "passwd", "passcode", "pin code", "pin is", "pin number", "api key", "secret key",
        "private key", "access token", "-----begin", "account number", "bank account", "iban", "ifsc",
        "routing number", "sort code", "cvv",
    ];
    if WORDS.iter().any(|word| lower.contains(word)) {
        return true;
    }
    // A card number: a long run of digits, spaces and dashes. A phone number is shorter.
    let mut digits = 0;
    for c in text.chars() {
        if c.is_ascii_digit() {
            digits += 1;
            if digits >= 13 {
                return true;
            }
        } else if c != ' ' && c != '-' {
            digits = 0;
        }
    }
    // A key or token: one long word of letters and digits mixed.
    text.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        word.len() >= 24
            && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && word.chars().any(|c| c.is_ascii_digit())
            && word.chars().any(|c| c.is_ascii_alphabetic())
    })
}

/// Lower case, words only: "Lives in Kolkata." and "lives in kolkata" are the same.
fn plain(text: &str) -> String {
    words_of(text).join(" ")
}

fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation() || "।॥“”‘’…".contains(c))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

// --- Changes -------------------------------------------------------------------------

/// What a change of the chat's would do, worked out before the card is shown.
#[derive(Debug, Clone, PartialEq)]
pub enum Proposal {
    Add { text: String, kind: Kind },
    Replace { number: u32, was: String, text: String, kind: Kind },
    Forget { number: u32, text: String },
}

impl Proposal {
    pub fn label(&self, done: bool) -> String {
        match (self, done) {
            (Self::Add { text, .. }, false) => format!("Remember “{text}”"),
            (Self::Add { text, .. }, true) => format!("Remembered “{text}”"),
            (Self::Replace { was, text, .. }, false) => format!("Change “{was}” to “{text}”"),
            (Self::Replace { text, .. }, true) => format!("Changed a note to “{text}”"),
            (Self::Forget { text, .. }, false) => format!("Forget “{text}”"),
            (Self::Forget { text, .. }, true) => format!("Forgot “{text}”"),
        }
    }
}

/// Checks a call of `remember` or `forget_note` against the memory as it is.
pub fn propose(app: &AppHandle, tool: &str, arguments: &Value) -> Result<Proposal> {
    propose_in(&load_from(&path(app)?)?, tool, arguments)
}

fn propose_in(memory: &Memory, tool: &str, arguments: &Value) -> Result<Proposal> {
    let number = |name: &str| arguments[name].as_u64().or_else(|| arguments[name].as_str()?.trim().trim_start_matches('#').parse().ok());
    if tool == FORGET {
        let number = number("number").ok_or_else(|| anyhow!("Give the number of the note to forget."))? as u32;
        let text = memory.notes[memory.find(number)?].text.clone();
        return Ok(Proposal::Forget { number, text });
    }
    let text = checked(arguments["text"].as_str().unwrap_or_default())?;
    let kind = arguments["kind"].as_str().map(Kind::from_word);
    match number("replaces").filter(|number| *number > 0) {
        Some(number) => {
            let number = number as u32;
            let old = &memory.notes[memory.find(number)?];
            let (was, kind) = (old.text.clone(), kind.unwrap_or(old.kind));
            if let Some(same) = memory.same(&text, Some(number)) {
                return Err(anyhow!("That is already note {}.", same.number));
            }
            if plain(&was) == plain(&text) {
                return Err(anyhow!("That changes nothing."));
            }
            Ok(Proposal::Replace { number, was, text, kind })
        }
        None => {
            if let Some(same) = memory.same(&text, None) {
                return Err(anyhow!("That is already remembered, as note {}.", same.number));
            }
            if memory.notes.len() >= MOST_NOTES {
                return Err(anyhow!(
                    "The memory is full ({MOST_NOTES} notes). The person can make room in Settings, under Memory."
                ));
            }
            Ok(Proposal::Add { text, kind: kind.unwrap_or_default() })
        }
    }
}

/// A note as it was and as it is after a change, kept so the change can be undone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub before: Option<Note>,
    pub after: Option<Note>,
}

/// Carries out what the person said yes to, checked again against the file as it is now.
pub fn carry_out(app: &AppHandle, shown: &Proposal) -> Result<Made> {
    carry_out_at(&path(app)?, shown)
}

fn carry_out_at(path: &Path, shown: &Proposal) -> Result<Made> {
    change_at(path, |memory| {
        let tool = if matches!(shown, Proposal::Forget { .. }) { FORGET } else { REMEMBER };
        let arguments = match shown {
            Proposal::Add { text, kind } => json!({ "text": text, "kind": kind }),
            Proposal::Replace { number, text, kind, .. } => json!({ "text": text, "kind": kind, "replaces": number }),
            Proposal::Forget { number, .. } => json!({ "number": number }),
        };
        if propose_in(memory, tool, &arguments)? != *shown {
            return Err(anyhow!("The memory was changed meanwhile, so nothing was done."));
        }
        let now = now_ms();
        Ok(match shown {
            Proposal::Add { text, kind } => {
                let note = Note {
                    number: memory.number(),
                    text: text.clone(),
                    kind: *kind,
                    by: By::Chat,
                    made_ms: now,
                    changed_ms: now,
                    used_ms: 0,
                };
                memory.notes.push(note.clone());
                Made { before: None, after: Some(note) }
            }
            Proposal::Replace { number, text, kind, .. } => {
                let at = memory.find(*number)?;
                let before = memory.notes[at].clone();
                let note = &mut memory.notes[at];
                note.text = text.clone();
                note.kind = *kind;
                note.changed_ms = now;
                Made { before: Some(before), after: Some(note.clone()) }
            }
            Proposal::Forget { number, .. } => {
                let at = memory.find(*number)?;
                Made { before: Some(memory.notes.remove(at)), after: None }
            }
        })
    })
}

/// Puts a note back as it was, if nobody changed it since.
pub fn put_back(app: &AppHandle, made: &Made) -> Result<()> {
    put_back_at(&path(app)?, made)
}

fn put_back_at(path: &Path, made: &Made) -> Result<()> {
    change_at(path, |memory| {
        let number = made.after.as_ref().or(made.before.as_ref()).map(|note| note.number).unwrap_or_default();
        let at = memory.notes.iter().position(|note| note.number == number);
        let now = at.map(|at| &memory.notes[at]);
        let unchanged = match (now, &made.after) {
            (Some(now), Some(after)) => now.text == after.text && now.kind == after.kind,
            (None, None) => true,
            _ => false,
        };
        if !unchanged {
            return Err(anyhow!("That note was changed since, so it was left as it is."));
        }
        match (at, &made.before) {
            (Some(at), Some(before)) => memory.notes[at] = before.clone(),
            (Some(at), None) => drop(memory.notes.remove(at)),
            (None, Some(before)) => {
                if let Some(same) = memory.same(&before.text, None) {
                    return Err(anyhow!("That is already note {}.", same.number));
                }
                memory.notes.push(before.clone());
                memory.notes.sort_by_key(|note| note.number);
            }
            (None, None) => {}
        }
        Ok(())
    })
}

/// A note the person writes or changes in Settings.
pub fn save(app: &AppHandle, number: Option<u32>, text: &str, kind: Kind) -> Result<Vec<Note>> {
    save_at(&path(app)?, number, text, kind)
}

fn save_at(path: &Path, number: Option<u32>, text: &str, kind: Kind) -> Result<Vec<Note>> {
    let text = checked(text)?;
    change_at(path, |memory| {
        if let Some(same) = memory.same(&text, number) {
            return Err(anyhow!("That is already note {}.", same.number));
        }
        let now = now_ms();
        match number {
            Some(number) => {
                let at = memory.find(number)?;
                let note = &mut memory.notes[at];
                note.text = text;
                note.kind = kind;
                note.changed_ms = now;
            }
            None if memory.notes.len() >= MOST_NOTES => {
                return Err(anyhow!("The memory is full ({MOST_NOTES} notes). Delete one first."));
            }
            None => {
                let number = memory.number();
                memory.notes.push(Note { number, text, kind, by: By::You, made_ms: now, changed_ms: now, used_ms: 0 });
            }
        }
        Ok(memory.notes.clone())
    })
}

pub fn delete(app: &AppHandle, number: u32) -> Result<Vec<Note>> {
    change_at(&path(app)?, |memory| {
        let at = memory.find(number)?;
        memory.notes.remove(at);
        Ok(memory.notes.clone())
    })
}

// --- What a chat is given ---------------------------------------------------------------

const COMMON: [&str; 40] = [
    "the", "and", "for", "are", "was", "were", "you", "your", "with", "that", "this", "have", "has", "had", "from",
    "what", "when", "where", "which", "who", "how", "can", "will", "would", "should", "could", "about", "into",
    "they", "them", "their", "there", "then", "than", "not", "but", "all", "any", "our", "out",
];

fn keywords(text: &str) -> HashSet<String> {
    words_of(text)
        .into_iter()
        .filter(|word| word.chars().count() >= 3 && !COMMON.contains(&word.as_str()))
        .map(|word| match word.strip_suffix('s') {
            Some(stem) if stem.chars().count() >= 4 => stem.to_string(),
            _ => word,
        })
        .collect()
}

/// The notes most related to a message, then the latest, up to `most`
/// characters. Those in `given` were given earlier in the chat.
fn pick(notes: &[Note], message: &str, most: usize, given: &HashSet<u32>) -> Vec<u32> {
    let asked = keywords(message);
    let mut ranked: Vec<(usize, u64, &Note)> = notes
        .iter()
        .filter(|note| !given.contains(&note.number))
        .map(|note| (keywords(&note.text).intersection(&asked).count(), note.changed_ms.max(note.used_ms), note))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.number.cmp(&b.2.number)));
    let mut taken = 0;
    let mut picked = Vec::new();
    for (_, _, note) in ranked {
        let line = note.text.chars().count() + 8;
        if taken + line > most {
            continue;
        }
        taken += line;
        picked.push(note.number);
    }
    picked.sort_unstable();
    picked
}

/// The notes for a message, marked as used.
pub fn for_message(app: &AppHandle, message: &str, most: usize, given: &HashSet<u32>) -> Vec<u32> {
    let Ok(path) = path(app) else { return Vec::new() };
    let Ok(memory) = load_from(&path) else { return Vec::new() };
    let picked = pick(&memory.notes, message, most, given);
    if !picked.is_empty() {
        let now = now_ms();
        let _ = change_at(&path, |memory| {
            for note in memory.notes.iter_mut().filter(|note| picked.contains(&note.number)) {
                note.used_ms = now;
            }
            Ok(())
        });
    }
    picked
}

/// How the notes are told under a message. Notes forgotten since are left out.
pub fn told(notes: &[Note], numbers: &[u32]) -> String {
    let lines: Vec<String> = numbers
        .iter()
        .filter_map(|number| notes.iter().find(|note| note.number == *number))
        .map(|note| format!("[{}] {}", note.number, note.text))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("What you remember about the person (note numbers in brackets):\n{}", lines.join("\n"))
}

// --- Import ---------------------------------------------------------------------------------

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    /// Notes that are new here.
    pub added: Vec<Note>,
    /// Notes here that the file has a newer version of: as they will be.
    pub changed: Vec<Note>,
    pub same: usize,
    /// Notes that could not be read, or may not be kept.
    pub rejected: usize,
}

/// What importing a file would do, without doing it.
pub fn import_check(app: &AppHandle, text: &str) -> Result<Import> {
    Ok(merge(&load_from(&path(app)?)?, text)?.0)
}

/// Imports a file the person said yes to.
pub fn import(app: &AppHandle, text: &str) -> Result<Import> {
    let path = path(app)?;
    let (import, rejected) = change_at(&path, |memory| {
        let (import, rejected, merged) = merge(memory, text)?;
        *memory = merged;
        Ok((import, rejected))
    })?;
    let kept = path.with_file_name(REJECTED);
    if rejected.is_empty() {
        let _ = fs::remove_file(kept);
    } else {
        fs::write(kept, serde_json::to_vec_pretty(&rejected)?)?;
    }
    Ok(import)
}

fn merge(mine: &Memory, text: &str) -> Result<(Import, Vec<Value>, Memory)> {
    let file: Value = serde_json::from_str(text).map_err(|_| anyhow!("This is not a Loudio memory file."))?;
    let theirs = file["notes"].as_array().ok_or_else(|| anyhow!("This is not a Loudio memory file."))?;
    let mut merged = Memory { version: 1, next: mine.next, notes: mine.notes.clone() };
    let mut import = Import::default();
    let mut rejected = Vec::new();
    for raw in theirs {
        let Ok(mut note) = serde_json::from_value::<Note>(raw.clone()) else {
            rejected.push(json!({ "note": raw, "why": "It could not be read." }));
            continue;
        };
        match checked(&note.text) {
            Ok(text) => note.text = text,
            Err(error) => {
                rejected.push(json!({ "note": raw, "why": error.to_string() }));
                continue;
            }
        }
        // The same note, copied to another computer and changed there.
        let twin = merged.notes.iter().position(|mine| mine.number == note.number && mine.made_ms == note.made_ms);
        if let Some(at) = twin {
            let here = &merged.notes[at];
            if note.changed_ms > here.changed_ms && (note.text != here.text || note.kind != here.kind) {
                if merged.same(&note.text, Some(here.number)).is_some() {
                    import.same += 1;
                    continue;
                }
                let here = &mut merged.notes[at];
                here.text = note.text;
                here.kind = note.kind;
                here.changed_ms = note.changed_ms;
                import.changed.push(here.clone());
            } else {
                import.same += 1;
            }
            continue;
        }
        if merged.same(&note.text, None).is_some() {
            import.same += 1;
            continue;
        }
        if merged.notes.len() >= MOST_NOTES {
            rejected.push(json!({ "note": raw, "why": "The memory was full." }));
            continue;
        }
        let number = merged.number();
        let note = Note { number, by: By::Import, used_ms: 0, ..note };
        merged.notes.push(note.clone());
        import.added.push(note);
    }
    import.rejected = rejected.len();
    Ok((import, rejected, merged))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_request_to_remember_is_spotted() {
        assert_eq!(asked_to_remember("Remember that I prefer short answers.").as_deref(), Some("I prefer short answers"));
        assert_eq!(asked_to_remember("Please remember: my desk is 4B").as_deref(), Some("My desk is 4B"));
        assert_eq!(asked_to_remember("Can you remember that I like tea?").as_deref(), Some("I like tea"));
        assert_eq!(asked_to_remember("Remember?"), None);
        assert_eq!(asked_to_remember("Do you remember that film?"), None);
        assert_eq!(asked_to_remember("What is the capital of France?"), None);
    }

    fn note(number: u32, text: &str, changed_ms: u64) -> Note {
        Note { number, text: text.into(), kind: Kind::Person, by: By::You, made_ms: number as u64, changed_ms, used_ms: 0 }
    }

    fn memory(notes: Vec<Note>) -> Memory {
        Memory { version: 1, next: 0, notes }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("loudio-memory-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join(FILE)
    }

    #[test]
    fn secrets_are_refused() {
        for secret in [
            "My password is hunter2",
            "Card 4111 1111 1111 1111",
            "Bank account 123456789012",
            "Key x9f8e7d6c5b4a3f2e1d0c9b8a7",
            "PIN is 4821",
            "IFSC SBIN0001234",
        ] {
            assert!(checked(secret).is_err(), "{secret}");
        }
        assert_eq!(checked("  Lives in   Kolkata ").unwrap(), "Lives in Kolkata");
        assert!(checked("Born in 1990, has 2 cats").is_ok());
        assert!(checked("Phone +91 98300 12345").is_ok());
        assert!(checked(&"a".repeat(MOST_CHARS + 1)).is_err());
        assert!(checked("   ").is_err());
    }

    #[test]
    fn a_note_is_kept_once_and_numbers_are_never_given_again() {
        let path = folder("numbers");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        assert!(save_at(&path, None, "lives in kolkata.", Kind::Person).is_err());
        let notes = save_at(&path, None, "Works as a nurse", Kind::Work).unwrap();
        assert_eq!(notes.iter().map(|note| note.number).collect::<Vec<_>>(), [1, 2]);
        change_at(&path, |memory| {
            memory.notes.retain(|note| note.number != 2);
            Ok(())
        })
        .unwrap();
        let notes = save_at(&path, None, "Likes jazz", Kind::Likes).unwrap();
        assert_eq!(notes.last().unwrap().number, 3);
    }

    #[test]
    fn the_memory_fills_at_200_notes() {
        let full = memory((1..=MOST_NOTES as u32).map(|n| note(n, &format!("Fact {n}"), 0)).collect());
        assert!(propose_in(&full, REMEMBER, &json!({ "text": "One more" })).is_err());
        let room = memory(vec![note(1, "Fact", 0)]);
        assert_eq!(
            propose_in(&room, REMEMBER, &json!({ "text": "One more", "kind": "likes" })).unwrap(),
            Proposal::Add { text: "One more".into(), kind: Kind::Likes }
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_overwritten() {
        let path = folder("broken");
        fs::write(&path, "{ not json").unwrap();
        assert!(save_at(&path, None, "Lives in Kolkata", Kind::Person).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    #[test]
    fn a_file_copied_in_is_read_before_the_next_change() {
        let path = folder("copied");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        let copied = memory(vec![note(1, "Lives in Kolkata", 1), note(7, "Has a dog", 2)]);
        save_to(&path, &copied).unwrap();
        let notes = save_at(&path, None, "Likes tea", Kind::Likes).unwrap();
        assert_eq!(notes.iter().map(|note| note.number).collect::<Vec<_>>(), [1, 7, 8]);
    }

    #[test]
    fn writers_at_the_same_time_lose_nothing() {
        let path = folder("together");
        let writers: Vec<_> = (0..8)
            .map(|n| {
                let path = path.clone();
                std::thread::spawn(move || save_at(&path, None, &format!("Fact number {n}"), Kind::Other).unwrap())
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        assert_eq!(load_from(&path).unwrap().notes.len(), 8);
    }

    #[test]
    fn only_what_was_shown_is_carried_out_and_can_be_undone() {
        let path = folder("carry");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        let memory = load_from(&path).unwrap();
        let shown = propose_in(&memory, REMEMBER, &json!({ "text": "Lives in Pune", "replaces": 1 })).unwrap();
        assert_eq!(shown.label(false), "Change “Lives in Kolkata” to “Lives in Pune”");
        let made = carry_out_at(&path, &shown).unwrap();
        assert_eq!(load_from(&path).unwrap().notes[0].text, "Lives in Pune");
        // The second time, the note is no longer what was shown.
        assert!(carry_out_at(&path, &shown).is_err());
        put_back_at(&path, &made).unwrap();
        assert_eq!(load_from(&path).unwrap().notes[0].text, "Lives in Kolkata");

        let forget = propose_in(&load_from(&path).unwrap(), FORGET, &json!({ "number": "#1" })).unwrap();
        let made = carry_out_at(&path, &forget).unwrap();
        assert!(load_from(&path).unwrap().notes.is_empty());
        put_back_at(&path, &made).unwrap();
        assert_eq!(load_from(&path).unwrap().notes[0].number, 1);

        let add = Proposal::Add { text: "Likes tea".into(), kind: Kind::Likes };
        let made = carry_out_at(&path, &add).unwrap();
        save_at(&path, made.after.as_ref().map(|note| note.number), "Likes green tea", Kind::Likes).unwrap();
        assert!(put_back_at(&path, &made).is_err(), "changed since");
    }

    #[test]
    fn the_notes_most_related_come_first() {
        let notes = vec![
            note(1, "Works as a nurse at a city hospital", 5),
            note(2, "Has two cats called Mishti and Tuni", 1),
            note(3, "Likes Bengali food, mostly fish curry", 9),
        ];
        assert_eq!(pick(&notes, "What should I feed my cats?", 50, &HashSet::new()), [2]);
        assert_eq!(pick(&notes, "Hello", 200, &HashSet::new()), [1, 2, 3]);
        // With little room, the latest.
        assert_eq!(pick(&notes, "Hello", 50, &HashSet::new()), [3]);
        assert_eq!(pick(&notes, "cats", 200, &HashSet::from([2])), [1, 3]);
    }

    #[test]
    fn the_numbers_told_are_the_numbers_listed() {
        let notes = vec![note(4, "Lives in Kolkata", 0), note(9, "Likes jazz", 0)];
        assert_eq!(told(&notes, &[9, 12]), "What you remember about the person (note numbers in brackets):\n[9] Likes jazz");
        assert_eq!(told(&notes, &[12]), "");
    }

    #[test]
    fn an_import_merges_and_keeps_what_it_refuses() {
        let mine = memory(vec![note(1, "Lives in Kolkata", 10), note(2, "Likes jazz", 10)]);
        let theirs = json!({ "notes": [
            note(1, "Lives in Pune", 20),
            note(2, "Likes jazz", 5),
            note(5, "LIKES JAZZ", 5),
            note(6, "Has a dog", 5),
            { "number": "x" },
            note(7, "Password is abc", 5),
        ]});
        let (import, rejected, merged) = merge(&mine, &theirs.to_string()).unwrap();
        assert_eq!(import.changed.iter().map(|note| note.text.as_str()).collect::<Vec<_>>(), ["Lives in Pune"]);
        assert_eq!(import.added.iter().map(|note| (note.number, note.by)).collect::<Vec<_>>(), [(3, By::Import)]);
        assert_eq!((import.same, import.rejected, rejected.len()), (2, 2, 2));
        assert_eq!(merged.notes.len(), 3);
        assert!(merge(&mine, "[1, 2]").is_err());
    }

    #[test]
    fn an_export_reads_back_the_same() {
        let path = folder("round");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        save_at(&path, None, "Likes jazz", Kind::Likes).unwrap();
        let memory = load_from(&path).unwrap();
        let file = serde_json::to_string(&Memory { version: 1, ..memory }).unwrap();
        let (import, rejected, _) = merge(&load_from(&path).unwrap(), &file).unwrap();
        assert_eq!((import.added.len(), import.changed.len(), import.same, rejected.len()), (0, 0, 2, 0));
    }
}
