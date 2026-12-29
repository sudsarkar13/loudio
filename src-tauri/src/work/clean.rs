//! Chat cleans Loudio's own files: models not in use, older builds of the
//! rewrite engine, half-finished downloads and the recordings of old notes;
//! the computer's caches and Bin, from `sweep`; and, with the system's own
//! password window, what an administrator can, from `admin`. Loudio finds them and
//! numbers them, the model picks numbers, and the card shows what goes. At
//! Allow each one is checked again. Recordings are kept in a put-back folder
//! for 30 days; everything else is deleted for good.

use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use super::{
    admin, admin_mode, backups, builds,
    computer::{bytes_in, memory_size, size},
    stop, sweep,
};

pub const TOOL: &str = "clean_loudio_files";
pub const COMPUTER_TOOL: &str = "clean_computer";
const LOUDIO: &str = "loudio";
const COMPUTER: &str = "computer";
const PROGRAMS: &str = "programs";
const DAY_MS: u64 = 86_400_000;
const OLD_RECORDING_MS: u64 = 90 * DAY_MS;
const KEPT_MS: u64 = 30 * DAY_MS;
/// Anything changed this recently may be in use.
const RECENT_MS: u64 = 10 * 60_000;
const PUT_BACK: &str = "put-back";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    /// `name` in words: "the speech model Small".
    Model { id: String, name: String, bytes: u64 },
    Download { id: String, name: String, bytes: u64 },
    /// A folder or file in the runtime folder that the engine no longer uses.
    Engine { path: PathBuf, bytes: u64 },
    Recordings { notes: Vec<Recording> },
    /// A folder on `sweep`'s known list, as it was when listed.
    #[serde(rename_all = "camelCase")]
    Cache { id: String, name: String, paths: Vec<PathBuf>, bytes: u64, newest_ms: u64, cutoff_ms: Option<u64> },
    /// The Bin. With no entries it is emptied whole: Windows, or a Mac that keeps it from Loudio.
    Bin { entries: Vec<String>, items: u64, bytes: Option<u64> },
    /// Time Machine's own copies on this Mac, by their dates.
    Backups { dates: Vec<String> },
    /// Something only an administrator can clean.
    Admin { job: admin::Job, bytes: u64 },
    /// A running program, for `stop_program`: `bytes` is the memory it uses.
    Program { name: String, procs: Vec<stop::Proc>, leaders: Vec<stop::Proc>, bytes: u64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub note: String,
    pub title: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub modified_ms: u64,
}

/// An item as the model was told it, by a number that stays the same in the chat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub number: u32,
    pub item: Item,
}

impl Item {
    fn key(&self) -> String {
        match self {
            Item::Model { id, .. } => format!("model:{id}"),
            Item::Download { id, .. } => format!("download:{id}"),
            Item::Engine { path, .. } => format!("engine:{}", path.display()),
            Item::Recordings { .. } => "recordings".into(),
            Item::Cache { id, .. } => format!("cache:{id}"),
            Item::Bin { .. } => "bin".into(),
            Item::Backups { .. } => "backups".into(),
            Item::Admin { job, .. } => format!("admin:{}", job.id()),
            Item::Program { name, .. } => format!("program:{name}"),
        }
    }

    fn topic(&self) -> &'static str {
        match self {
            Item::Cache { .. } | Item::Bin { .. } | Item::Backups { .. } | Item::Admin { .. } => COMPUTER,
            Item::Program { .. } => PROGRAMS,
            _ => LOUDIO,
        }
    }

    fn bytes(&self) -> u64 {
        match self {
            Item::Model { bytes, .. }
            | Item::Download { bytes, .. }
            | Item::Engine { bytes, .. }
            | Item::Cache { bytes, .. }
            | Item::Admin { bytes, .. }
            | Item::Program { bytes, .. } => *bytes,
            Item::Recordings { notes } => notes.iter().map(|note| note.bytes).sum(),
            Item::Bin { bytes, .. } => bytes.unwrap_or(0),
            // macOS does not say.
            Item::Backups { .. } => 0,
        }
    }

    /// Whether it comes back by itself, or nothing uses it any more: cleaned
    /// without a card where Loudio looks after the computer. Never the Bin, backups,
    /// recordings, models or packages, which could be lost for good.
    pub fn comes_back(&self) -> bool {
        match self {
            Item::Cache { .. } | Item::Engine { .. } => true,
            Item::Admin { .. } => !self.is_packages(),
            Item::Model { .. } | Item::Download { .. } | Item::Recordings { .. } | Item::Bin { .. } | Item::Backups { .. } | Item::Program { .. } => false,
        }
    }

    fn is_admin(&self) -> bool {
        matches!(self, Item::Admin { .. })
    }

    /// It takes software off the computer: never part of "clean everything".
    fn is_packages(&self) -> bool {
        matches!(self, Item::Admin { job: admin::Job::Packages { .. }, .. })
    }

    /// Never part of "clean everything" either.
    fn is_backups(&self) -> bool {
        matches!(self, Item::Backups { .. })
    }

    /// A project's build folder: offered only by its own number or name, never in "everything".
    fn is_build(&self) -> bool {
        matches!(self, Item::Cache { id, .. } if id.starts_with(builds::ID))
    }

    fn is_kept(&self) -> bool {
        matches!(self, Item::Recordings { .. })
    }

    fn words(&self) -> String {
        let what = match self {
            Item::Model { name, .. } => name.clone(),
            Item::Download { name, .. } => format!("the half-finished download of {name}"),
            Item::Engine { path, .. } => {
                let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                if is_leftover(&name) {
                    format!("a leftover of an engine update, {name}")
                } else {
                    format!("an older build of the rewrite engine, {name}")
                }
            }
            Item::Recordings { notes } if notes.len() == 1 => format!("the recording of “{}”", notes[0].title),
            Item::Recordings { notes } => format!("the recordings of {} notes older than 90 days", notes.len()),
            Item::Cache { name, .. } => name.clone(),
            Item::Admin { job, .. } => job.words(),
            Item::Backups { dates } => return format!("{} (macOS does not say how much space they take)", backups::words(dates)),
            Item::Program { name, procs, bytes, .. } => {
                return match procs.len() {
                    1 => format!("{name} ({})", memory_size(*bytes)),
                    count => format!("{name} ({count} processes, {})", memory_size(*bytes)),
                };
            }
            Item::Bin { entries, items, bytes } => {
                let things = if *items == 1 { "the one item".to_string() } else { format!("the {items} items") };
                return match (entries.is_empty() && *items == 0, bytes) {
                    (true, _) => "everything in the Bin (Loudio can't see how much is in it)".into(),
                    (false, Some(bytes)) => format!("{things} in the Bin ({})", size(*bytes)),
                    (false, None) => format!("{things} in the Bin"),
                };
            }
        };
        format!("{what} ({})", size(self.bytes()))
    }
}

pub fn computer_tool() -> Value {
    super::engine::tool(
        COMPUTER_TOOL,
        "Free space taken by the computer's caches or the Bin. Look at the disk first: it lists what can be \
         cleaned, by number. The person says yes first.",
        json!({ "numbers": { "type": "array", "items": { "type": "integer" }, "description": "The numbers to clean" } }),
        &["numbers"],
    )
}

pub fn tool() -> Value {
    super::engine::tool(
        TOOL,
        "Free space taken by Loudio's own files. Look at Loudio's own files first: it lists what can be cleaned, \
         by number. The person says yes first.",
        json!({ "numbers": { "type": "array", "items": { "type": "integer" }, "description": "The numbers to clean" } }),
        &["numbers"],
    )
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

fn modified_ms(meta: &fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_millis() as u64)
}

/// What an engine install leaves behind when it stops partway.
fn is_leftover(name: &str) -> bool {
    name.ends_with(".old") || name.ends_with(".new") || is_archive_part(name)
}

fn is_archive_part(name: &str) -> bool {
    [".zip.part", ".7z.part", ".tar.gz.part"].iter().any(|end| name.ends_with(end))
}

/// Whether `name` in `folder` is something the engines no longer use. Only
/// these places and names are ever offered.
fn is_old_engine(runtime: &Path, folder: &Path, name: &str, current: &str) -> bool {
    if folder == runtime.join("llama") {
        name != current && (is_leftover(name) || name.starts_with("llama-"))
    } else {
        folder == runtime && is_leftover(name)
    }
}

/// Nothing is cleaned while a download or install runs: its partial files and
/// the copy it would roll back to are in use.
fn busy() -> bool {
    crate::download::any_running() || crate::download::archive::is_busy()
}

async fn find(app: &AppHandle) -> Result<Vec<Item>> {
    let mut found = Vec::new();
    let models = crate::model_info::list(app).await;
    for model in &models {
        // Translation models are kept in a folder other programs may share.
        let kind = match model.kind.as_str() {
            "speech" => "speech",
            "rewrite" => "rewriting",
            _ => continue,
        };
        if let Some(bytes) = model.bytes.filter(|bytes| model.installed && !model.in_use && *bytes > 0) {
            found.push(Item::Model { id: model.id.clone(), name: format!("the {kind} model {}", model.name), bytes });
        }
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    for download in crate::model_info::downloads(app).into_iter().filter(|download| !download.running && download.received > 0) {
        let name = models.iter().find(|model| model.id == download.id).map_or_else(|| download.id.clone(), |model| model.name.clone());
        found.push(Item::Download { id: download.id, name, bytes: download.received });
    }
    let app = app.clone();
    let (engines, recordings) =
        tokio::task::spawn_blocking(move || (old_engines(&app), old_recordings(&app, now_ms()))).await?;
    found.extend(engines?);
    if !recordings.is_empty() {
        found.push(Item::Recordings { notes: recordings });
    }
    Ok(found)
}

fn old_engines(app: &AppHandle) -> Result<Vec<Item>> {
    let runtime = crate::paths::runtime_dir(app)?;
    let current = crate::rewrite::engine_folder();
    let now = now_ms();
    let mut found = Vec::new();
    for folder in [runtime.join("llama"), runtime.clone()] {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
            if meta.file_type().is_symlink()
                || now.saturating_sub(modified_ms(&meta)) < RECENT_MS
                || !is_old_engine(&runtime, &folder, &name, current)
            {
                continue;
            }
            found.push(Item::Engine { path: entry.path(), bytes: bytes_in(&entry.path()) });
        }
    }
    Ok(found)
}

fn old_recordings(app: &AppHandle, now: u64) -> Vec<Recording> {
    use crate::notes::store;
    let mut found: Vec<Recording> = store::list(app)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|note| {
            let path = store::recording_path(app, &note.id).ok()?;
            let meta = fs::symlink_metadata(&path).ok().filter(fs::Metadata::is_file)?;
            let modified_ms = modified_ms(&meta);
            (now.saturating_sub(modified_ms) >= OLD_RECORDING_MS).then_some(Recording {
                note: note.id,
                title: note.title,
                path,
                bytes: meta.len(),
                modified_ms,
            })
        })
        .collect();
    found.sort_by_key(|recording| recording.modified_ms);
    found
}

/// Numbers what was found. Something found before keeps its number, and a
/// number is never given to anything else in the chat.
/// Only the list of `found`'s topic is replaced: a look at the disk keeps
/// what a look at Loudio's files listed.
pub fn number(saved: &mut Vec<Listed>, next: &mut u32, found: Vec<Item>, topic: &str) {
    let kept = saved.iter().filter(|listed| listed.item.topic() != topic).cloned();
    let found: Vec<Listed> = found
        .into_iter()
        .map(|item| {
            let number = saved.iter().find(|was| was.item.key() == item.key()).map_or_else(
                || {
                    *next = (*next).max(1);
                    *next += 1;
                    *next - 1
                },
                |was| was.number,
            );
            Listed { number, item }
        })
        .collect();
    *saved = kept.chain(found).collect();
}

fn listing(listed: &[Listed]) -> String {
    let listed: Vec<&Listed> = listed.iter().filter(|listed| listed.item.topic() == LOUDIO).collect();
    if listed.is_empty() {
        return "Nothing of Loudio's needs cleaning now: no models out of use, older engine builds, half-finished \
                downloads or note recordings older than 90 days."
            .into();
    }
    let mut text = String::from("What can be cleaned, by number (call clean_loudio_files with the ones the person wants):");
    for Listed { number, item } in listed {
        let how = if item.is_kept() {
            "kept 30 days in a put-back folder, and the notes' text stays"
        } else {
            "deleted for good, and can be downloaded again"
        };
        text.push_str(&format!("\n[{number}] {}: {how}", item.words()));
    }
    text
}

/// Finds what can be cleaned, keeps the list in the chat and says it for the model.
pub async fn list_for(app: &AppHandle, chat: &str) -> Result<String> {
    if busy() {
        return Ok("A download or install is running, so nothing can be cleaned until it ends.".into());
    }
    let found = find(app).await?;
    let chat = super::chats::update(app, chat, |chat| number(&mut chat.cleanable, &mut chat.clean_next, found, LOUDIO))?;
    Ok(listing(&chat.cleanable))
}

const NOT_CLEANABLE: &str = "Not on the list and can't be cleaned now: ";

/// What a look at the disk says it left, and why, for the person.
pub fn not_cleanable_in(look: &str) -> Option<&str> {
    look.lines().find_map(|line| line.strip_prefix(NOT_CLEANABLE))
}

/// Whether an item stays when all that comes back by itself is cleaned: it
/// needs the person's OK, or, for a build folder, its name.
pub fn is_left_after_all(item: &Item) -> bool {
    item.topic() != PROGRAMS && (!item.comes_back() || item.is_build())
}

fn computer_listing(listed: &[Listed], left: &[String]) -> String {
    let listed: Vec<&Listed> = listed.iter().filter(|listed| listed.item.topic() == COMPUTER).collect();
    let mut text = if listed.is_empty() {
        "Nothing on Loudio's list of caches needs cleaning now, and the Bin is empty.".to_string()
    } else {
        let mut text = format!(
            "What can be cleaned on this computer, by number (call {COMPUTER_TOOL} with the ones the person wants). All of \
             it is deleted for good; caches fill again as programs need them:"
        );
        for Listed { number, item } in listed {
            let warning = match item {
                Item::Bin { bytes: None, .. } => ": its size is not known, so give none; what is in it can't be got back",
                Item::Bin { .. } => ": what is in it can't be got back",
                Item::Backups { .. } => ": they are backups and can't be got back",
                Item::Admin { .. } if admin_mode::asks_password() => ": the system asks for the person's password",
                _ if item.is_build() => ": made again by the project's next build, which then takes longer",
                _ => "",
            };
            text.push_str(&format!("\n[{number}] {}{warning}", item.words()));
        }
        text
    };
    if !left.is_empty() {
        text.push_str(&format!("\n{NOT_CLEANABLE}{}.", left.join("; ")));
    }
    text
}

/// Finds the computer's caches, build folders and Bin, keeps the list in the chat and says it for the model.
/// With `with_admin`, also what an administrator could clean. With `builds_everywhere`, build folders are looked
/// for also where a Mac asks the person first: they asked about build folders.
pub async fn list_computer_for(app: &AppHandle, chat: &str, with_admin: bool, builds_everywhere: bool) -> Result<String> {
    let home = app.path().home_dir()?;
    let for_admin = tokio::task::spawn_blocking(move || {
        // For the words on the list.
        admin_mode::is_on();
        (if with_admin { admin::find(now_ms()) } else { Vec::new() }, backups::find())
    });
    let (found, left, bin, builds, not_looked) = tokio::task::spawn_blocking(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
        let left_out = super::computer::left_out_on_a_mac(&home);
        let not_looked = !builds_everywhere && left_out.iter().any(|out| !out.is_cloud());
        let skipped: Vec<PathBuf> =
            left_out.into_iter().filter(|out| !builds_everywhere || out.is_cloud()).map(|out| out.path).collect();
        // Side by side with the caches: a home folder takes a while to walk.
        let ((found, mut left), (builds, built_left)) = std::thread::scope(|scope| {
            let looking = scope.spawn(|| builds::find(&home, &skipped, sweep::now_ms(), deadline));
            let caches = sweep::find(&home, sweep::now_ms(), &super::computer::running_names(), deadline);
            (caches, looking.join().unwrap_or_default())
        });
        left.extend(built_left);
        (found, left, sweep::read_bin(&home, deadline), builds, not_looked)
    })
    .await?;
    let mut items: Vec<Item> = found
        .into_iter()
        .map(|found| Item::Cache {
            id: found.id.into(),
            name: found.name.into(),
            paths: found.paths,
            bytes: found.measure.bytes,
            newest_ms: found.measure.newest_ms,
            cutoff_ms: found.cutoff_ms,
        })
        .collect();
    items.extend(builds.into_iter().map(|found| Item::Cache {
        id: format!("{}{}", builds::ID, found.path.display()),
        name: found.name,
        paths: vec![found.path],
        bytes: found.measure.bytes,
        newest_ms: found.measure.newest_ms,
        cutoff_ms: None,
    }));
    if let Some(bin) = bin {
        items.push(Item::Bin { entries: bin.entries, items: bin.items, bytes: bin.bytes });
    }
    let (for_admin, copies) = for_admin.await?;
    if !copies.is_empty() {
        items.push(Item::Backups { dates: copies });
    }
    items.extend(for_admin.into_iter().map(|found| Item::Admin { job: found.job, bytes: found.bytes }));
    let chat = super::chats::update(app, chat, |chat| number(&mut chat.cleanable, &mut chat.clean_next, items, COMPUTER))?;
    let mut text = computer_listing(&chat.cleanable, &left);
    if not_looked {
        text.push_str(
            "\nBuild folders in Documents, Desktop and Downloads were not looked for: macOS would ask first. Asked about \
             build folders, Loudio looks there too, and macOS asks the person once.",
        );
    }
    Ok(text)
}

/// The listed items a message plainly asks to clean: "clean 1 and 3", "empty
/// the bin", "delete the Phi model". Loudio then shows the card itself, so a
/// small model need not get the numbers right. Nothing is cleaned before Allow.
pub fn chosen_in<'a>(text: &str, listed: &'a [Listed]) -> Vec<&'a Listed> {
    let cleanable: Vec<Listed> = listed.iter().filter(|listed| listed.item.topic() != PROGRAMS).cloned().collect();
    let numbers: Vec<u32> = picked(text, &cleanable, &["clean", "delete", "remove", "empty", "clear", "free"]);
    listed.iter().filter(|listed| numbers.contains(&listed.number)).collect()
}

/// The listed programs a message plainly asks to close: "close Firefox", "quit 2".
pub fn chosen_to_close<'a>(text: &str, listed: &'a [Listed]) -> Vec<&'a Listed> {
    let programs: Vec<Listed> = listed.iter().filter(|listed| listed.item.topic() == PROGRAMS).cloned().collect();
    let numbers = picked(text, &programs, &["close", "quit", "stop", "kill", "end", "exit", "shut"]);
    listed.iter().filter(|listed| numbers.contains(&listed.number)).collect()
}

const CLEAN: [&str; 7] = ["clean", "cleanup", "clear", "delete", "remove", "empty", "free"];
const CLOSE: [&str; 7] = ["close", "quit", "stop", "kill", "end", "exit", "shut"];

/// Whether the message itself tells Loudio to do one of `verbs`: "clear the
/// caches", "could you check my disk and clean it up". Stricter than `picked`,
/// as what follows has no card: not "show me what can be cleaned", "how do I
/// clear the cache" or "don't clean anything". Unsure, it is no.
fn tells_to(text: &str, verbs: &[&str]) -> bool {
    const NOT: [&str; 13] =
        ["don't", "dont", "not", "never", "without", "unless", "before", "if", "can't", "cannot", "shouldn't", "won't", "instead"];
    // One that begins with these wants an answer or a text, not a clean.
    const WANTS_WORDS: [&str; 38] = [
        "what", "what's", "whats", "which", "who", "how", "why", "where", "when", "is", "are", "was", "did", "does", "do", "should", "tell",
        "show", "explain", "list", "describe", "teach", "find", "write", "make", "create", "draft", "draw", "translate", "summarize",
        "summarise", "add", "fix", "change", "say", "think", "suggest", "give",
    ];
    const LEAD: [&str; 33] = [
        "please", "ok", "okay", "yes", "yeah", "yep", "sure", "hey", "hi", "hello", "loudio", "now", "just", "then", "so", "can", "could",
        "will", "would", "you", "go", "ahead", "kindly", "also", "i", "i'd", "want", "need", "like", "to", "let's", "lets", "help",
    ];
    let lower = text.to_lowercase().replace('’', "'");
    let words = |part: &str| -> Vec<String> {
        part.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|word| !word.is_empty()).map(str::to_string).collect()
    };
    let all = words(&lower);
    let is_lead = |word: &&String| LEAD.contains(&word.as_str());
    let asks_whether = all.windows(2).any(|two| ["can", "could", "should", "may", "would", "do"].contains(&two[0].as_str()) && two[1] == "i")
        && !lower.contains("i would like");
    if asks_whether
        || all.iter().any(|word| NOT.contains(&word.as_str()))
        || all.iter().find(|word| !is_lead(word)).is_none_or(|first| WANTS_WORDS.contains(&first.as_str()))
    {
        return false;
    }
    lower
        .split([',', '.', ';', ':', '!', '?', '\n'])
        .flat_map(|part| part.split(" and "))
        .flat_map(|part| part.split(" then "))
        .any(|part| words(part).iter().find(|word| !is_lead(word) && *word != "me").is_some_and(|first| verbs.contains(&first.as_str())))
}

pub fn tells_to_clean(text: &str) -> bool {
    tells_to(text, &CLEAN)
}

/// Whether the message tells Loudio to close these programs, and nothing else:
/// "close the tabs in Chrome" is not "close Chrome".
pub fn tells_to_close(text: &str, items: &[Item]) -> bool {
    const FILLING: [&str; 21] = [
        "please", "can", "could", "you", "the", "app", "apps", "program", "programs", "my", "now", "and", "for", "me", "number", "numbers", "down",
        "loudio", "ok", "yes", "then",
    ];
    let named: String = items.iter().map(|item| if let Item::Program { name, .. } = item { name.to_lowercase() } else { String::new() } + " ").collect();
    let named: Vec<&str> = named.split(|c: char| !c.is_alphanumeric()).collect();
    let lower = text.to_lowercase();
    tells_to(text, &CLOSE)
        && lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .all(|word| word.parse::<u32>().is_ok() || CLOSE.contains(&word) || FILLING.contains(&word) || named.contains(&word))
}

/// Whether a message is an order about the list and nothing else: "clean 2 and
/// the npm cache", but not "remove line 2".
pub fn is_only_an_order(text: &str, listed: &[Listed]) -> bool {
    let named = listed.iter().map(|listed| listed.item.words().to_lowercase()).collect::<Vec<_>>().join(" ");
    let named: Vec<&str> = named.split(|c: char| !c.is_alphanumeric()).collect();
    let lower = text.to_lowercase();
    let mut words = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
    words.all(|word| {
        word.parse::<u32>().is_ok()
            || CLEAN.contains(&word)
            || CLOSE.contains(&word)
            || ANY.contains(&word)
            || ["please", "can", "could", "you", "yes", "ok", "now", "number", "numbers", "too", "also", "cache", "caches", "bin", "everything"].contains(&word)
            || named.contains(&word)
    })
}

/// A plain yes to what was just offered: "Yes, please", "go ahead", "do it".
pub fn says_yes(text: &str) -> bool {
    let lower = text.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|word| !word.is_empty()).collect();
    let starts = |phrase: &[&str]| words.starts_with(phrase);
    (1..=6).contains(&words.len())
        && !words.iter().any(|word| ["no", "not", "don't", "dont", "never", "wait", "but", "what", "how", "why"].contains(word))
        && (["yes", "yeah", "yep", "sure", "ok", "okay"].contains(&words[0])
            || [&["go", "ahead"][..], &["do", "it"], &["do", "that"], &["do", "them"], &["please", "do"]].iter().any(|phrase| starts(phrase)))
}

/// What to clean at once for a message that tells Loudio to clean, from the
/// topics just looked at: what it names, else, when it names nothing of its
/// own, all that comes back by itself but build folders. True with the second.
pub fn to_clean_now(text: &str, listed: &[Listed], topics: &[&str]) -> (Vec<u32>, bool) {
    if !tells_to_clean(text) {
        return (Vec::new(), false);
    }
    let seen: Vec<Listed> = listed
        .iter()
        .filter(|listed| match listed.item.topic() {
            COMPUTER => topics.contains(&"disk"),
            LOUDIO => topics.contains(&"loudio"),
            _ => false,
        })
        .cloned()
        .collect();
    let named = chosen_in(text, &seen);
    if !named.is_empty() {
        return (named.iter().map(|listed| listed.number).collect(), false);
    }
    if super::computer::asks_for_builds(text) || names_a_cache(text) {
        return (Vec::new(), false);
    }
    (seen.iter().filter(|listed| listed.item.comes_back() && !listed.item.is_build()).map(|listed| listed.number).collect(), true)
}

/// Words before "caches" or "build folders" that name none in particular.
const ANY: [&str; 34] = [
    "the", "my", "all", "app", "apps", "system", "of", "computer", "computer's", "mac's", "laptop's", "old", "any", "and", "clean", "clear",
    "delete", "remove", "empty", "free", "up", "unused", "its", "this", "some", "every", "these", "those", "out", "user", "application",
    "mac", "laptop", "your",
];

/// Whether the message is about one program's cache, listed or not: "the
/// Spotify cache" must never become all of them.
fn names_a_cache(text: &str) -> bool {
    let lower = text.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|word| !word.is_empty()).collect();
    words.iter().enumerate().filter(|(_, word)| ["cache", "caches"].contains(word)).any(|(at, _)| {
        let before = at.checked_sub(1).is_some_and(|before| !ANY.contains(&words[before]));
        let of = words.get(at + 1).is_some_and(|next| ["of", "for", "from", "in"].contains(next));
        // Past "the" and "my": "the cache of the Spotify app".
        let whose = words[at + 1..].iter().skip(1).find(|word| !["the", "my", "this"].contains(word));
        before || (of && whose.is_some_and(|whose| !ANY.contains(whose)))
    })
}

fn picked(text: &str, listed: &[Listed], verbs: &[&str]) -> Vec<u32> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let asks = words.iter().any(|word| verbs.iter().any(|verb| is_verb(word, verb)));
    // "What build folders can be cleaned?" asks what there is: it had put up a card.
    // "Can you clean 2?" still asks for it.
    const ASKING: [&str; 12] = ["what", "which", "how", "why", "where", "when", "is", "are", "does", "do", "should", "whats"];
    let is_question = words.first().is_some_and(|first| ASKING.contains(first));
    if !asks || is_question || listed.is_empty() {
        return Vec::new();
    }
    picked_from(&words, listed).into_iter().map(|listed| listed.number).collect()
}

/// `verb` in any of its forms: "clear", "clearing", "emptied", "freed".
fn is_verb(word: &str, verb: &str) -> bool {
    let stem = verb.strip_suffix('e').unwrap_or(verb);
    let forms = [format!("{verb}s"), format!("{verb}d"), format!("{stem}ed"), format!("{verb}ing"), format!("{stem}ing")];
    word == verb || forms.iter().any(|form| form == word) || verb.strip_suffix('y').is_some_and(|stem| word == format!("{stem}ied"))
}

/// A short yes to what the last answer offered: "Yes, please clean that."
pub fn agrees(text: &str) -> bool {
    let lower = text.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|word| !word.is_empty()).collect();
    let refuses = words.iter().any(|word| ["no", "not", "don't", "dont", "never", "wait"].contains(word));
    let yes = ["yes", "yeah", "yep", "sure", "ok", "okay", "please", "go", "do"];
    let back = ["that", "it", "them", "those", "this"];
    // "What system is this?" says "this" too.
    let asking = ["what", "what's", "which", "who", "where", "when", "why", "how", "is", "are", "was", "did", "does", "thanks", "thank"];
    !refuses
        && words.first().is_some_and(|first| !asking.contains(first))
        && (1..=8).contains(&words.len())
        && (yes.contains(&words[0]) || words.iter().any(|word| back.contains(word)))
}

fn picked_from<'a>(words: &[&str], listed: &'a [Listed]) -> Vec<&'a Listed> {
    let numbers: Vec<&Listed> =
        listed.iter().filter(|item| words.iter().any(|word| word.parse::<u32>().is_ok_and(|number| number == item.number))).collect();
    if !numbers.is_empty() {
        return numbers;
    }
    let is_all = words.iter().any(|word| ["all", "everything"].contains(word));
    // "All the caches" are not the Bin and the models too.
    if is_all && words.contains(&"caches") && !words.contains(&"everything") {
        return listed.iter().filter(|listed| matches!(listed.item, Item::Cache { .. }) && !listed.item.is_build()).collect();
    }
    if is_all {
        return listed.iter().filter(|listed| !listed.item.is_packages() && !listed.item.is_backups() && !listed.item.is_build()).collect();
    }
    const COMMON: [&str; 21] = [
        "the", "model", "models", "speech", "rewriting", "cache", "caches", "download", "files", "items", "picture", "older", "that", "and",
        "apps", "app", "already", "than", "days", "downloaded", "installed",
    ];
    if super::computer::asks_for_builds(&words.join(" ")) {
        return picked_builds(words, listed);
    }
    listed
        .iter()
        .filter(|listed| !listed.item.is_build())
        .filter(|item| {
            let names: Vec<String> = match &item.item {
                Item::Bin { .. } => vec!["bin".into(), "trash".into(), "recycle".into()],
                Item::Recordings { .. } => vec!["recording".into(), "recordings".into(), "audio".into()],
                Item::Engine { .. } => vec!["engine".into(), "leftover".into()],
                Item::Backups { .. } => vec!["backup".into(), "backups".into(), "snapshots".into(), "machine".into()],
                Item::Cache { id, .. } => vec![id.clone()],
                Item::Admin { job, .. } => job.names().iter().map(|name| name.to_string()).collect(),
                _ => Vec::new(),
            };
            let named = item.item.words().to_lowercase();
            let own: Vec<&str> = named.split(|c: char| !c.is_alphabetic()).filter(|word| word.len() >= 3 && !COMMON.contains(word)).collect();
            words.iter().any(|word| {
                names.iter().any(|name| name == word)
                    || (matches!(item.item, Item::Model { .. } | Item::Download { .. } | Item::Cache { .. } | Item::Program { .. })
                        && own.contains(word))
            })
        })
        .collect()
}

/// Build folders go by their project's name, by their kind ("the Rust build
/// folders"), or all together. One of a project that is not listed is none.
fn picked_builds<'a>(words: &[&str], listed: &'a [Listed]) -> Vec<&'a Listed> {
    let builds: Vec<&Listed> = listed.iter().filter(|listed| listed.item.is_build()).collect();
    let of_project = |listed: &&&Listed| {
        let Item::Cache { id, .. } = &listed.item else { return false };
        let build = Path::new(id.strip_prefix(builds::ID).unwrap_or(id));
        let project = build.parent().and_then(Path::file_name).map(|name| name.to_string_lossy().to_lowercase());
        project.is_some_and(|project| project.split(|c: char| !c.is_alphanumeric()).any(|word| word.len() >= 3 && words.contains(&word)))
    };
    let of_kind = |listed: &&&Listed| {
        ["rust", "next"].iter().any(|kind| words.contains(kind) && listed.item.words().to_lowercase().starts_with(&format!("the {kind}")))
    };
    for named in [builds.iter().filter(of_project).copied().collect::<Vec<_>>(), builds.iter().filter(of_kind).copied().collect()] {
        if !named.is_empty() {
            return named;
        }
    }
    let at = words.iter().position(|word| ["build", "builds", "target"].contains(word)).unwrap_or(0);
    let names_none = at.checked_sub(1).is_none_or(|before| ANY.contains(&words[before]));
    let several = words.get(at).is_some_and(|word| *word == "builds") || words.get(at + 1).is_some_and(|word| ["folders", "files", "caches"].contains(word));
    if names_none && (several || builds.len() == 1) { builds } else { Vec::new() }
}

pub fn tool_for(item: &Item) -> &'static str {
    match item.topic() {
        COMPUTER => COMPUTER_TOOL,
        PROGRAMS => stop::TOOL,
        _ => TOOL,
    }
}

fn programs_listing(listed: &[Listed]) -> String {
    let listed: Vec<&Listed> = listed.iter().filter(|listed| listed.item.topic() == PROGRAMS).collect();
    if listed.is_empty() {
        return "No program that can be closed is using much memory or processor now.".into();
    }
    let mut text = format!(
        "What can be closed, by number (call {} with the ones the person wants; each is asked to close, as when its \
         window is closed). The system's own programs, shells and Loudio are not listed:",
        stop::TOOL
    );
    for Listed { number, item } in listed {
        text.push_str(&format!("\n[{number}] {}", item.words()));
    }
    text
}

/// How Loudio's own list under an answer starts.
pub const LIST_START: &str = "Loudio's list.";

/// Loudio's list as the person reads it, for an answer that left its numbers out.
pub fn for_person(listed: &[&Listed]) -> String {
    let programs = listed.iter().filter(|listed| listed.item.topic() == PROGRAMS).count();
    let first = listed.first().map_or(1, |listed| listed.number);
    let mut text = match programs {
        0 => format!("{LIST_START} Say which to clean, like “clean {first}”:"),
        all if all == listed.len() => format!("{LIST_START} Say which to close, like “close {first}”:"),
        _ => format!("{LIST_START} Say which, by number:"),
    };
    for Listed { number, item } in listed {
        let note = match item {
            Item::Bin { .. } => ": what is in it can't be got back",
            Item::Backups { .. } => ": they are backups and can't be got back",
            Item::Admin { .. } if admin_mode::asks_password() => ": your system asks for your password",
            _ if item.is_kept() => ": kept 30 days, then deleted",
            _ => "",
        };
        text.push_str(&format!("\n- [{number}] {}{note}", item.words()));
    }
    text
}

/// Whether a message is a short question about the Bin, and nothing else: "How
/// many MB are in the Bin?". "Can you empty the Bin?" asks for it instead.
pub fn asks_about_bin(text: &str) -> bool {
    const ASKING: [&str; 13] = ["what", "whats", "which", "how", "why", "where", "when", "is", "are", "does", "do", "can", "could"];
    // Asked with something else, the rest would go unanswered.
    const OTHER: [&str; 14] =
        ["cache", "caches", "model", "models", "program", "programs", "folder", "folders", "logs", "else", "other", "everything", "and", "also"];
    let lower = text.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let about_bin = words.iter().any(|word| ["bin", "trash", "recycle"].contains(word));
    let asks = text.trim_end().ends_with('?') || words.first().is_some_and(|first| ASKING.contains(first));
    about_bin && asks && words.len() <= 12 && !words.iter().any(|word| OTHER.contains(word))
}

/// Loudio's own answer about the Bin, from the list a look just made.
pub fn bin_answer(listed: &[Listed]) -> String {
    let found = listed.iter().find_map(|listed| match &listed.item {
        Item::Bin { entries, items, bytes } => Some((listed.number, entries, *items, *bytes)),
        _ => None,
    });
    let Some((number, entries, items, bytes)) = found else {
        return "The Bin is empty: there is nothing in it to clean.".into();
    };
    let things = if items == 1 { "one item".to_string() } else { format!("{items} items") };
    let what = match bytes {
        None if entries.is_empty() && items == 0 => {
            "Loudio can't see how much is in the Bin: macOS keeps it from apps without Full Disk Access.".to_string()
        }
        None => format!("The Bin holds {things}; how much space they take could not be counted in time."),
        Some(bytes) => format!("The Bin holds {things}, {}.", size(bytes)),
    };
    format!("{what} It can still be emptied: it is [{number}] on Loudio's list, so say “clean {number}”. What is in it can't be got back.")
}

/// An answer without a size the model gave the Bin, where Loudio could not see
/// how much is in it: a small model made one up ("the Bin: 577 MB").
pub fn without_made_up_bin_size(listed: &[Listed], answer: &str) -> String {
    let unknown = listed.iter().any(|listed| matches!(listed.item, Item::Bin { bytes: None, .. }));
    if !unknown {
        return answer.to_string();
    }
    let is_bin = |line: &str| {
        let lower = line.to_lowercase();
        lower.split(|c: char| !c.is_alphanumeric()).any(|word| ["bin", "trash", "recycle"].contains(&word))
    };
    let lines: Vec<String> = answer.lines().map(|line| if is_bin(line) { without_sizes(line) } else { line.to_string() }).collect();
    lines.join("\n")
}

/// A line with each size in it, such as "577 MB" or "1.2GB", said as unknown.
fn without_sizes(line: &str) -> String {
    const UNITS: [&str; 5] = ["bytes", "kb", "mb", "gb", "tb"];
    let chars: Vec<char> = line.chars().collect();
    let mut said = String::new();
    let mut at = 0;
    while at < chars.len() {
        let starts = chars[at].is_ascii_digit() && (at == 0 || !chars[at - 1].is_alphanumeric());
        if starts {
            let mut end = at;
            while end < chars.len() && (chars[end].is_ascii_digit() || ((chars[end] == '.' || chars[end] == ',') && chars.get(end + 1).is_some_and(char::is_ascii_digit))) {
                end += 1;
            }
            let unit_at = if chars.get(end) == Some(&' ') { end + 1 } else { end };
            let mut unit_end = unit_at;
            while unit_end < chars.len() && chars[unit_end].is_alphabetic() {
                unit_end += 1;
            }
            let unit: String = chars[unit_at..unit_end].iter().collect::<String>().to_lowercase();
            if UNITS.contains(&unit.as_str()) {
                said.push_str("an unknown amount");
                at = unit_end;
                continue;
            }
        }
        said.push(chars[at]);
        at += 1;
    }
    said
}

/// An answer without Loudio's list under it: the model is not shown the list,
/// so it never copies numbers that may since have changed.
pub fn without_list(answer: &str) -> &str {
    answer.find(LIST_START).map_or(answer, |at| answer[..at].trim_end())
}

/// Finds the programs that may be closed, keeps the list in the chat and says it for the model.
pub async fn list_programs_for(app: &AppHandle, chat: &str) -> Result<String> {
    let found = tokio::task::spawn_blocking(stop::find).await?;
    let items: Vec<Item> = found
        .into_iter()
        .map(|found| Item::Program { name: found.name, procs: found.procs, leaders: found.leaders, bytes: found.memory })
        .collect();
    let chat = super::chats::update(app, chat, |chat| number(&mut chat.cleanable, &mut chat.clean_next, items, PROGRAMS))?;
    Ok(programs_listing(&chat.cleanable))
}

/// Whether a message is a plain request to close something: short, and with the
/// word near its start.
fn asks_to_close(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    words.len() <= 10 && words.iter().take(4).any(|word| ["close", "quit", "exit", "kill", "stop"].contains(word)) && !["how", "why", "what"].contains(words.first().unwrap_or(&""))
}

/// Puts a program the message asks to close by name on the chat's list, so the
/// card can be shown at once. One listed before may have been opened again since.
pub async fn list_named_program(app: &AppHandle, chat: &str, text: &str, listed: &[Listed]) -> Result<Option<super::chats::Chat>> {
    if !asks_to_close(text) || text.contains(|c: char| c.is_ascii_digit()) {
        return Ok(None);
    }
    let said = text.to_string();
    let found = tokio::task::spawn_blocking(move || stop::find_named(&said)).await?;
    if found.is_empty() {
        return Ok(None);
    }
    let found: Vec<Item> =
        found.into_iter().map(|found| Item::Program { name: found.name, procs: found.procs, leaders: found.leaders, bytes: found.memory }).collect();
    let others = listed.iter().map(|listed| &listed.item).filter(|item| item.topic() == PROGRAMS && !found.iter().any(|now| now.key() == item.key()));
    let items = others.cloned().chain(found.iter().cloned()).collect();
    super::chats::update(app, chat, |chat| number(&mut chat.cleanable, &mut chat.clean_next, items, PROGRAMS)).map(Some)
}

/// What a card to close programs shows. Forced, it says what is lost.
pub fn stop_label(items: &[Item], force: bool, done: bool) -> String {
    let names: Vec<String> = items.iter().map(Item::words).collect();
    let names = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.join(""),
    };
    match (force, done) {
        (false, false) => format!("Close {names}. Each is asked to close, as when its window is closed"),
        (false, true) => format!("Asked {names} to close"),
        (true, false) => format!("Force quit {names}. Unsaved work in it is lost"),
        (true, true) => format!("Forced {names} to quit"),
    }
}

/// Whether the chat's list holds something of this tool's.
pub fn has_listed(listed: &[Listed], tool: &str) -> bool {
    listed.iter().any(|listed| tool_for(&listed.item) == tool)
}

/// What the card shows: what goes for good, and what is kept for a while.
pub fn label(items: &[Item], done: bool) -> String {
    fn joined(words: Vec<String>) -> String {
        match words.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => words.join(""),
        }
    }
    let (kept, gone): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|item| item.is_kept());
    let mut parts = Vec::new();
    if !gone.is_empty() {
        let verb = if done { "Deleted" } else { "Delete" };
        parts.push(format!("{verb} for good {}", joined(gone.iter().map(|item| item.words()).collect())));
    }
    if !kept.is_empty() {
        let verb = if done { "moved" } else { "move" };
        parts.push(format!("{verb} {} to the put-back folder for 30 days", joined(kept.iter().map(|item| item.words()).collect())));
    }
    let mut text = parts.join("; ");
    if !done && gone.iter().any(|item| matches!(item, Item::Bin { .. })) {
        text.push_str(". What is in the Bin can't be got back");
    }
    if !done && gone.iter().any(|item| item.is_backups()) {
        text.push_str(". They are backups, and can't be got back");
    }
    if !done && gone.iter().any(|item| item.is_packages()) {
        text.push_str(". This takes software off the computer, so read the names first");
    }
    if !done && gone.iter().any(|item| item.is_admin()) {
        text.push_str(if admin_mode::asks_password() {
            ". Your system will ask for your password; Loudio never sees it"
        } else {
            ". Admin mode is on, so your system will not ask for your password"
        });
    }
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// The items the model picked, from the chat's own list.
pub fn propose(app: &AppHandle, chat: &str, arguments: &Value) -> Result<Vec<Item>> {
    let numbers: Vec<u64> = arguments["numbers"]
        .as_array()
        .map(|numbers| numbers.iter().filter_map(Value::as_u64).collect())
        .filter(|numbers: &Vec<u64>| !numbers.is_empty())
        .ok_or_else(|| anyhow!("Give the numbers to clean, like [1, 3]."))?;
    let listed = super::chats::load(app, chat)?.cleanable;
    let mut items: Vec<Item> = Vec::new();
    for number in numbers {
        let item = listed
            .iter()
            .find(|listed| u64::from(listed.number) == number)
            .map(|listed| listed.item.clone())
            .ok_or_else(|| anyhow!("There is no number {number} in the list. Look again and use its numbers."))?;
        if !items.contains(&item) {
            items.push(item);
        }
    }
    Ok(items)
}

/// What a person can run in a terminal instead of the card's admin cleanups.
pub fn by_hand(items: &[Item]) -> Option<String> {
    let jobs = admin_jobs(items);
    let rest = if jobs.len() < items.len() { "# Only the parts that need your password:\n" } else { "" };
    (!jobs.is_empty()).then(|| format!("{rest}{}", admin::by_hand(&jobs)))
}

fn admin_jobs(items: &[Item]) -> Vec<&admin::Job> {
    items.iter().filter_map(|item| if let Item::Admin { job, .. } = item { Some(job) } else { None }).collect()
}

/// The card's items, kept until the person answers.
#[derive(Debug, Serialize, Deserialize)]
pub struct Job {
    pub items: Vec<Item>,
}

/// What a clean moved, for Undo.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub moved: Vec<Moved>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Moved {
    pub note: String,
    pub from: PathBuf,
    pub to: PathBuf,
}

pub struct Cleaned {
    pub done: Vec<Item>,
    pub skipped: Vec<String>,
    pub made: Made,
    /// How much more the disk has free, where the system told it.
    pub gained: Option<u64>,
}

/// From this size on, what was deleted is held against what the disk gained.
const WORTH_CHECKING: u64 = 100_000_000;

/// What cleaning gave, in words. What was deleted is not always what was
/// freed: other files can share it, and a backup's snapshot can hold it.
fn freed_words(deleted: u64, gained: Option<u64>) -> String {
    match gained {
        Some(gained) if deleted >= WORTH_CHECKING && gained < deleted / 2 => {
            let more = if gained < 1_000_000 { "no more space free yet".to_string() } else { format!("only {} more free", size(gained)) };
            format!("That deleted {}, but the disk has {more}: other files or a backup may still hold the rest.", size(deleted))
        }
        _ => format!("That freed {}.", size(deleted)),
    }
}

/// How much more is free than `before`. A disk can take a moment to count it.
async fn gained_since(before: u64, home: &Path, deleted: u64) -> Option<u64> {
    for _ in 0..6 {
        let gained = crate::disk::available_bytes(home).ok()?.saturating_sub(before);
        if gained >= deleted / 10 * 9 {
            return Some(gained);
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    Some(crate::disk::available_bytes(home).ok()?.saturating_sub(before))
}

impl Cleaned {
    fn deleted(&self) -> u64 {
        self.done.iter().filter(|item| !item.is_kept()).map(Item::bytes).sum()
    }

    pub fn result(&self) -> String {
        let deleted = self.deleted();
        let mut text = if self.done.is_empty() { "Nothing was cleaned.".to_string() } else { format!("{}.", label(&self.done, true)) };
        if deleted > 0 {
            text.push_str(&format!(" {}", freed_words(deleted, self.gained)));
        }
        if !self.made.moved.is_empty() {
            text.push_str(" The recordings are deleted for good in 30 days unless the person presses Undo.");
        }
        if !self.skipped.is_empty() {
            text.push_str(&format!(" Left as it was: {}.", self.skipped.join("; ")));
        }
        text
    }

    /// What Undo puts back, in words, or `None` where nothing can come back.
    pub fn undo(&self) -> Option<String> {
        match self.made.moved.len() {
            0 => None,
            1 => Some("1 recording".into()),
            count => Some(format!("{count} recordings")),
        }
    }
}

/// Carries out what the card showed, checking each item again first.
pub async fn carry_out(app: &AppHandle, items: &[Item]) -> Result<Cleaned> {
    if busy() && items.iter().any(|item| item.topic() == LOUDIO) {
        return Err(anyhow!("A download or install is running, so nothing was cleaned. Try again when it has ended."));
    }
    let models = crate::model_info::list(app).await;
    let mut cleaned = Cleaned { done: Vec::new(), skipped: Vec::new(), made: Made::default(), gained: None };
    let home = app.path().home_dir()?;
    let before = crate::disk::available_bytes(&home).ok();
    for item in items {
        let skip = |why: &str| format!("{} ({why})", item.words());
        match item {
            Item::Model { id, .. } => match models.iter().find(|model| model.id == *id) {
                Some(model) if model.in_use => cleaned.skipped.push(skip("chosen since")),
                Some(model) if model.installed => match crate::model_info::delete(app, id).await {
                    Ok(()) => cleaned.done.push(item.clone()),
                    Err(error) => cleaned.skipped.push(skip(&error.to_string())),
                },
                _ => cleaned.skipped.push(skip("already gone")),
            },
            Item::Download { id, .. } => {
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                if crate::model_info::downloads(app).iter().any(|download| download.id == *id && !download.running) {
                    crate::model_info::discard_partial(app, id);
                    cleaned.done.push(item.clone());
                    continue;
                }
                let _ = id;
                cleaned.skipped.push(skip("resumed or finished since"));
            }
            Item::Engine { path, bytes } => {
                let app = app.clone();
                let (path, bytes) = (path.clone(), *bytes);
                match tokio::task::spawn_blocking(move || remove_engine(&app, &path, bytes)).await? {
                    Ok(()) => cleaned.done.push(item.clone()),
                    Err(error) => cleaned.skipped.push(skip(&error.to_string())),
                }
            }
            Item::Recordings { notes } => {
                let (moved, skipped) = put_away(app, notes)?;
                cleaned.skipped.extend(skipped);
                let kept: Vec<Recording> =
                    notes.iter().filter(|note| moved.iter().any(|moved| moved.note == note.note)).cloned().collect();
                cleaned.made.moved.extend(moved);
                if !kept.is_empty() {
                    cleaned.done.push(Item::Recordings { notes: kept });
                }
            }
            Item::Cache { id, name, paths, newest_ms, cutoff_ms, .. } => {
                let home = app.path().home_dir()?;
                let (id, paths, newest_ms, cutoff_ms) = (id.clone(), paths.clone(), *newest_ms, *cutoff_ms);
                let emptied = tokio::task::spawn_blocking(move || {
                    match id.strip_prefix(builds::ID) {
                        Some(build) if paths.len() == 1 && paths[0] == Path::new(build) => {
                            builds::check_again(&paths[0], newest_ms, &home)?;
                            return Ok(builds::empty(&paths[0]));
                        }
                        Some(_) => return Err(anyhow!("not a build folder")),
                        None => sweep::check_again(&id, &paths, newest_ms, cutoff_ms, &home)?,
                    }
                    Ok::<_, anyhow::Error>(paths.iter().map(|path| sweep::empty(path, cutoff_ms)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)))
                })
                .await?;
                match emptied {
                    Ok((freed, left)) => {
                        if left > 0 {
                            cleaned.skipped.push(format!("{left} files of {name}, which were in use"));
                        }
                        if freed > 0 {
                            let mut done = item.clone();
                            if let Item::Cache { bytes, .. } = &mut done {
                                *bytes = freed;
                            }
                            cleaned.done.push(done);
                        }
                    }
                    Err(error) => cleaned.skipped.push(skip(&error.to_string())),
                }
            }
            Item::Bin { entries, items, bytes } => {
                let home = app.path().home_dir()?;
                let bin = sweep::Bin { entries: entries.clone(), items: *items, bytes: *bytes };
                match tokio::task::spawn_blocking(move || sweep::empty_bin(&home, &bin)).await? {
                    Ok(left) => {
                        if left > 0 {
                            let things = if left == 1 { "1 item".to_string() } else { format!("{left} items") };
                            cleaned.skipped.push(format!("{things} in the Bin, which could not be deleted"));
                        }
                        cleaned.done.push(item.clone());
                    }
                    Err(error) => cleaned.skipped.push(skip(&error.to_string())),
                }
            }
            Item::Backups { dates } => {
                let dates = dates.clone();
                match tokio::task::spawn_blocking(move || backups::delete(&dates)).await? {
                    Ok(dates) => cleaned.done.push(Item::Backups { dates }),
                    Err(error) => cleaned.skipped.push(skip(&error.to_string())),
                }
            }
            // All of them together below, with one password window at most.
            Item::Admin { .. } => {}
            Item::Program { .. } => cleaned.skipped.push(skip("a program is closed, not cleaned")),
        }
    }
    clean_as_admin(items, &mut cleaned).await?;
    let deleted = cleaned.deleted();
    if let Some(before) = before.filter(|_| deleted >= WORTH_CHECKING) {
        cleaned.gained = gained_since(before, &home, deleted).await;
    }
    super::computer::forget_count();
    Ok(cleaned)
}

async fn clean_as_admin(items: &[Item], cleaned: &mut Cleaned) -> Result<()> {
    if admin_jobs(items).is_empty() {
        return Ok(());
    }
    let now = tokio::task::spawn_blocking(|| admin::find(now_ms())).await?;
    let (same, changed): (Vec<&Item>, Vec<&Item>) = items
        .iter()
        .filter(|item| item.is_admin())
        .partition(|item| matches!(item, Item::Admin { job, .. } if admin::is_same(job, &now)));
    cleaned.skipped.extend(changed.iter().map(|item| format!("{} (changed since)", item.words())));
    let jobs: Vec<&admin::Job> = same.iter().filter_map(|item| if let Item::Admin { job, .. } = item { Some(job) } else { None }).collect();
    if jobs.is_empty() {
        return Ok(());
    }
    match admin::run(&jobs).await {
        Ok(went) => {
            for (item, job) in same.iter().zip(&jobs) {
                if let Some((_, freed)) = went.iter().find(|(id, _)| id == job.id()) {
                    let mut done = (*item).clone();
                    if let (Item::Admin { bytes, .. }, Some(freed)) = (&mut done, freed) {
                        *bytes = *freed;
                    }
                    cleaned.done.push(done);
                } else {
                    cleaned.skipped.push(format!("{} (the system could not do it; another install may be running)", item.words()));
                }
            }
        }
        Err(error) => cleaned.skipped.extend(same.iter().map(|item| format!("{} ({error})", item.words()))),
    }
    Ok(())
}

fn remove_engine(app: &AppHandle, path: &Path, bytes: u64) -> Result<()> {
    let runtime = crate::paths::runtime_dir(app)?;
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(anyhow!("not one of Loudio's folders"));
    };
    if !is_old_engine(&runtime, folder, &name.to_string_lossy(), crate::rewrite::engine_folder()) {
        return Err(anyhow!("not one of Loudio's folders"));
    }
    let meta = fs::symlink_metadata(path).map_err(|_| anyhow!("already gone"))?;
    if meta.file_type().is_symlink() || now_ms().saturating_sub(modified_ms(&meta)) < RECENT_MS || bytes_in(path) != bytes {
        return Err(anyhow!("changed since"));
    }
    if meta.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }.map_err(Into::into)
}

fn put_back_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::paths::app_data_dir(app)?.join(PUT_BACK))
}

/// Moves recordings that are as they were listed into a put-back folder of this clean's own.
fn put_away(app: &AppHandle, notes: &[Recording]) -> Result<(Vec<Moved>, Vec<String>)> {
    let folder = put_back_dir(app)?.join(now_ms().to_string());
    let (mut moved, mut skipped) = (Vec::new(), Vec::new());
    for recording in notes {
        let same = fs::symlink_metadata(&recording.path)
            .is_ok_and(|meta| meta.is_file() && meta.len() == recording.bytes && modified_ms(&meta) == recording.modified_ms);
        if !same {
            skipped.push(format!("the recording of “{}” (changed or gone since)", recording.title));
            continue;
        }
        fs::create_dir_all(&folder)?;
        let to = folder.join(format!("{}.m4a", recording.note));
        match fs::rename(&recording.path, &to) {
            Ok(()) => {
                let _ = app.emit(crate::notes::store::CHANGED_EVENT, &recording.note);
                moved.push(Moved { note: recording.note.clone(), from: recording.path.clone(), to });
            }
            Err(error) => skipped.push(format!("the recording of “{}” ({error})", recording.title)),
        }
    }
    Ok((moved, skipped))
}

/// Undo: puts the recordings back where they were. Nothing moves unless all can.
pub fn put_back(app: &AppHandle, made: &Made) -> Result<()> {
    if made.moved.is_empty() {
        return Err(anyhow!("Nothing here can be put back: it was deleted for good."));
    }
    if made.moved.iter().any(|moved| !moved.to.exists()) {
        return Err(anyhow!("The recordings were kept for 30 days, and they are gone now."));
    }
    if made.moved.iter().any(|moved| moved.from.exists()) {
        return Err(anyhow!("A note has a new recording since, so the old ones were left in the put-back folder."));
    }
    for moved in &made.moved {
        fs::rename(&moved.to, &moved.from)?;
        let _ = app.emit(crate::notes::store::CHANGED_EVENT, &moved.note);
    }
    Ok(())
}

/// Deletes what was put back more than 30 days ago.
pub fn empty_put_back(app: &AppHandle) {
    let Ok(folder) = put_back_dir(app) else { return };
    empty_older(&folder, now_ms());
}

fn empty_older(folder: &Path, now: u64) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let at = entry.file_name().to_string_lossy().parse::<u64>();
        if at.is_ok_and(|at| now.saturating_sub(at) > KEPT_MS) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, bytes: u64) -> Item {
        Item::Model { id: id.into(), name: format!("the speech model {id}"), bytes }
    }

    fn recording(note: &str, bytes: u64) -> Recording {
        Recording { note: note.into(), title: format!("Meeting {note}"), path: PathBuf::from(format!("{note}.m4a")), bytes, modified_ms: 1 }
    }

    #[test]
    fn numbers_stay_with_what_they_name() {
        let (mut saved, mut next) = (Vec::new(), 0);
        number(&mut saved, &mut next, vec![model("small", 1), model("base", 2)], LOUDIO);
        assert_eq!(saved.iter().map(|listed| listed.number).collect::<Vec<_>>(), [1, 2]);
        // A second look: one is gone, one is new, and the one still there keeps its number.
        number(&mut saved, &mut next, vec![model("base", 2), model("medium", 3)], LOUDIO);
        assert_eq!(saved.iter().map(|listed| (listed.number, listed.item.key())).collect::<Vec<_>>(), [
            (2, "model:base".to_string()),
            (3, "model:medium".to_string())
        ]);
        // "small" comes back with a new number: 1 is never given again.
        number(&mut saved, &mut next, vec![model("small", 1)], LOUDIO);
        assert_eq!(saved[0].number, 4);
    }

    fn cache(id: &str, bytes: u64) -> Item {
        Item::Cache { id: id.into(), name: format!("{id}'s cache"), paths: Vec::new(), bytes, newest_ms: 1, cutoff_ms: None }
    }

    #[test]
    fn a_look_at_the_disk_keeps_what_a_look_at_loudio_listed() {
        let (mut saved, mut next) = (Vec::new(), 0);
        number(&mut saved, &mut next, vec![model("small", 1)], LOUDIO);
        number(&mut saved, &mut next, vec![cache("chrome", 2), Item::Bin { entries: vec!["a".into()], items: 1, bytes: Some(3) }], COMPUTER);
        assert_eq!(saved.iter().map(|listed| listed.number).collect::<Vec<_>>(), [1, 2, 3]);
        number(&mut saved, &mut next, Vec::new(), COMPUTER);
        assert_eq!(saved.iter().map(|listed| listed.item.key()).collect::<Vec<_>>(), ["model:small"]);
        assert!(listing(&saved).contains("[1]"));
        assert!(computer_listing(&saved, &[]).starts_with("Nothing on Loudio's list"));
    }

    #[test]
    fn a_plain_request_picks_from_the_list() {
        let (mut saved, mut next) = (Vec::new(), 0);
        let phi = Item::Model { id: "phi".into(), name: "the rewriting model Phi-3.5 mini".into(), bytes: 2_400_000_000 };
        number(&mut saved, &mut next, vec![model("small", 1), phi], LOUDIO);
        number(&mut saved, &mut next, vec![cache("pip", 2), Item::Bin { entries: vec!["a".into()], items: 1, bytes: Some(3) }], COMPUTER);
        let picked = |text: &str| chosen_in(text, &saved).iter().map(|listed| listed.number).collect::<Vec<_>>();
        assert_eq!(picked("Yes, clean 1 and 3."), [1, 3]);
        assert_eq!(picked("Empty the bin."), [4]);
        assert_eq!(picked("Delete the Phi model"), [2]);
        assert_eq!(picked("Clear pip's cache please"), [3]);
        assert_eq!(picked("Clean everything"), [1, 2, 3, 4]);
        assert_eq!(picked("I think clearing the pip download cache is first"), [3]);
        assert_eq!(picked("Emptied bin, please"), [4]);
        // No asking word, or nothing named: the model decides.
        assert!(picked("What is in the bin?").is_empty());
        assert!(picked("Clean my room").is_empty());
        assert_eq!(tool_for(&saved[2].item), COMPUTER_TOOL);
        assert!(has_listed(&saved, TOOL) && has_listed(&saved, COMPUTER_TOOL));
    }

    #[test]
    fn a_macs_backups_go_only_by_name_and_with_a_card() {
        let backups = Item::Backups { dates: vec!["2026-12-25-090000".into(), "2026-12-26-090000".into()] };
        let logs = Item::Admin { job: admin::Job::MacLogs, bytes: 5_000_000 };
        assert!(!backups.comes_back() && logs.comes_back());
        let listed = [Listed { number: 1, item: backups.clone() }, Listed { number: 2, item: logs.clone() }];
        let picked = |text: &str| chosen_in(text, &listed).iter().map(|listed| listed.number).collect::<Vec<_>>();
        assert_eq!((picked("Clean everything"), picked("Delete the old backups"), picked("Clean the old logs")), (vec![2], vec![1], vec![2]));
        assert_eq!(to_clean_now("Clean up my computer", &listed, &["disk"]), (vec![2], true));
        assert!(label(&[backups.clone()], false).ends_with("They are backups, and can't be got back"));
        assert!(by_hand(&[backups]).is_none() && by_hand(&[logs]).unwrap().starts_with("sudo find /private/var/log"));
    }

    #[test]
    fn the_person_sees_loudios_numbers() {
        let pip = Listed { number: 3, item: cache("pip", 2_000_000) };
        let bin = Listed { number: 4, item: Item::Bin { entries: vec!["a".into()], items: 1, bytes: Some(8_000) } };
        assert_eq!(
            for_person(&[&pip, &bin]),
            "Loudio's list. Say which to clean, like “clean 3”:\n- [3] pip's cache (2 MB)\n- [4] the one item in the Bin (less than 1 MB): what is in it can't be got back"
        );
        let firefox = Listed { number: 7, item: program("firefox") };
        assert!(for_person(&[&firefox]).starts_with("Loudio's list. Say which to close, like “close 7”:"));
    }

    #[test]
    fn admin_cleanups_say_what_they_need() {
        let packages = Item::Admin { job: admin::Job::Packages { names: vec!["a".into(), "b".into()] }, bytes: 2_000_000 };
        let downloads = Item::Admin { job: admin::Job::Downloads, bytes: 3_000_000 };
        assert_eq!(
            label(&[downloads.clone()], false),
            "Delete for good the install files apt has downloaded (3 MB). Your system will ask for your password; Loudio never sees it"
        );
        assert!(label(&[packages.clone()], false).contains("a, b (2 MB). This takes software off the computer, so read the names first."));
        assert_eq!(label(&[downloads.clone()], true), "Deleted for good the install files apt has downloaded (3 MB)");
        let listed = [Listed { number: 1, item: downloads }, Listed { number: 2, item: packages }, Listed { number: 3, item: cache("pip", 2) }];
        let picked = |text: &str| chosen_in(text, &listed).iter().map(|listed| listed.number).collect::<Vec<_>>();
        // "Everything" never takes software off the computer.
        assert_eq!(picked("Clean everything"), [1, 3]);
        assert_eq!(picked("Remove the packages nothing needs"), [2]);
        assert_eq!(picked("Clean the apt files"), [1]);
        assert_eq!(by_hand(&[listed[0].item.clone()]).as_deref(), Some("sudo apt-get clean"));
        assert_eq!(by_hand(&[listed[0].item.clone(), listed[2].item.clone()]).as_deref(), Some("# Only the parts that need your password:\nsudo apt-get clean"));
        assert_eq!(by_hand(&[listed[2].item.clone()]), None);
    }

    #[test]
    fn a_short_yes_agrees() {
        assert!(agrees("Yes, please clean that."));
        assert!(agrees("ok"));
        assert!(agrees("Clean it"));
        assert!(!agrees("No, don't."));
        for text in ["What is in the bin?", "What system is this?", "Is it safe?", "Thanks, that worked"] {
            assert!(!agrees(text), "{text}");
        }
        assert!(!agrees("Yes, and tell me more about how the caches are made and kept on this computer"));
    }

    fn program(name: &str) -> Item {
        let proc = stop::Proc { pid: 7, start: "1".into() };
        Item::Program { name: name.into(), procs: vec![proc.clone(), proc.clone()], leaders: vec![proc], bytes: 1_500_000_000 }
    }

    #[test]
    fn only_a_plain_request_looks_for_a_program_to_close() {
        for text in ["Close TextEdit", "Can you quit Chrome please", "force quit zoom"] {
            assert!(asks_to_close(text), "{text}");
        }
        for text in ["How do I close a bank account?", "Write a letter to my landlord that says I want to stop the contract", "What stops a program?"] {
            assert!(!asks_to_close(text), "{text}");
        }
    }

    #[test]
    fn a_question_about_the_bin_has_loudios_own_answer() {
        for asked in ["How many MB are in the Bin?", "Can the trash be cleaned?", "what is in the bin"] {
            assert!(asks_about_bin(asked), "{asked}");
        }
        for not in ["Empty the bin", "What can be cleaned, and is the Bin big?", "Throw it in the bin and write a poem about cats and dogs"] {
            assert!(!asks_about_bin(not), "{not}");
        }
        let whole = [Listed { number: 9, item: Item::Bin { entries: Vec::new(), items: 0, bytes: None } }];
        assert_eq!(
            bin_answer(&whole),
            "Loudio can't see how much is in the Bin: macOS keeps it from apps without Full Disk Access. It can still be emptied: it is [9] on Loudio's list, so say “clean 9”. What is in it can't be got back."
        );
        let counted = [Listed { number: 4, item: Item::Bin { entries: vec!["a".into(), "b".into()], items: 2, bytes: Some(3_000_000) } }];
        assert!(bin_answer(&counted).starts_with("The Bin holds 2 items, 3 MB."), "{}", bin_answer(&counted));
        assert_eq!(bin_answer(&[]), "The Bin is empty: there is nothing in it to clean.");
    }

    #[test]
    fn a_build_folder_is_cleaned_only_when_named() {
        let cache = |id: &str, name: &str| Item::Cache { id: id.into(), name: name.into(), paths: Vec::new(), bytes: 1, newest_ms: 1, cutoff_ms: None };
        let listed = [
            Listed { number: 1, item: cache("pip", "pip's download cache") },
            Listed { number: 2, item: cache("build:/home/a/shop/target", "the Rust build folder of ~/shop") },
        ];
        let numbers = |text: &str| chosen_in(text, &listed).iter().map(|listed| listed.number).collect::<Vec<_>>();
        assert_eq!(numbers("Clean everything"), [1]);
        assert_eq!(numbers("clean 2"), [2]);
        assert_eq!(numbers("Clean the shop build folder"), [2]);
        assert!(numbers("What build folders can be cleaned outside Documents?").is_empty());
        assert!(numbers("Which build folder should I clean?").is_empty());
        assert_eq!(numbers("Can you clean 2?"), [2]);
    }

    #[test]
    fn programs_are_picked_to_close_not_to_clean() {
        let (mut saved, mut next) = (Vec::new(), 0);
        number(&mut saved, &mut next, vec![cache("chrome", 2)], COMPUTER);
        number(&mut saved, &mut next, vec![program("chrome"), program("firefox")], PROGRAMS);
        let closing = |text: &str| chosen_to_close(text, &saved).iter().map(|listed| listed.number).collect::<Vec<_>>();
        assert_eq!(closing("Close Chrome"), [2]);
        assert_eq!(closing("Quit 3"), [3]);
        assert!(closing("Clean Chrome").is_empty());
        assert_eq!(chosen_in("Clean Chrome", &saved).iter().map(|listed| listed.number).collect::<Vec<_>>(), [1]);
        assert_eq!(tool_for(&saved[1].item), stop::TOOL);
        assert!(computer_listing(&saved, &[]).contains("[1]") && !computer_listing(&saved, &[]).contains("[2]"));
        assert!(programs_listing(&saved).contains("[2] chrome (2 processes, 1.4 GB)"));
    }

    #[test]
    fn forcing_says_what_is_lost() {
        let items = [program("Firefox")];
        assert_eq!(stop_label(&items, false, false), "Close Firefox (2 processes, 1.4 GB). Each is asked to close, as when its window is closed");
        assert_eq!(stop_label(&items, true, false), "Force quit Firefox (2 processes, 1.4 GB). Unsaved work in it is lost");
        assert_eq!(stop_label(&items, true, true), "Forced Firefox (2 processes, 1.4 GB) to quit");
    }

    #[test]
    fn emptying_the_bin_says_it_cannot_be_got_back() {
        let bin = Item::Bin { entries: vec!["a".into(), "b".into()], items: 2, bytes: Some(3_000_000) };
        assert_eq!(
            label(&[cache("chrome", 2_000_000), bin.clone()], false),
            "Delete for good chrome's cache (2 MB) and the 2 items in the Bin (3 MB). What is in the Bin can't be got back"
        );
        assert_eq!(label(&[bin], true), "Deleted for good the 2 items in the Bin (3 MB)");
        let one = Item::Bin { entries: vec!["a".into()], items: 1, bytes: Some(8_000) };
        assert_eq!(one.words(), "the one item in the Bin (less than 1 MB)");
        let whole = Item::Bin { entries: Vec::new(), items: 0, bytes: None };
        let listed = [Listed { number: 10, item: whole.clone() }];
        let said = "- everything in the Bin: 577 MB (deleted for good)\n- VS Code's caches: 236 MB\nThe trash holds 1.2GB.";
        assert_eq!(
            without_made_up_bin_size(&listed, said),
            "- everything in the Bin: an unknown amount (deleted for good)\n- VS Code's caches: 236 MB\nThe trash holds an unknown amount."
        );
        // A size Loudio counted, and numbers that are no size, stay.
        let counted = [Listed { number: 10, item: one.clone() }];
        assert_eq!(without_made_up_bin_size(&counted, "The Bin: 8 KB"), "The Bin: 8 KB");
        assert_eq!(without_made_up_bin_size(&listed, "Clean 10 to empty the Bin, 3 items"), "Clean 10 to empty the Bin, 3 items");
        assert_eq!(whole.words(), "everything in the Bin (Loudio can't see how much is in it)");
    }

    #[test]
    fn the_card_says_what_goes_for_good() {
        let items = [model("small", 466_000_000), Item::Recordings { notes: vec![recording("a", 2_000_000), recording("b", 3_000_000)] }];
        assert_eq!(
            label(&items, false),
            "Delete for good the speech model small (466 MB); move the recordings of 2 notes older than 90 days (5 MB) \
             to the put-back folder for 30 days"
        );
        assert_eq!(label(&items[..1], true), "Deleted for good the speech model small (466 MB)");
        assert_eq!(
            label(&[model("a", 1_000_000), model("b", 1_000_000), model("c", 1_000_000)], false),
            "Delete for good the speech model a (1 MB), the speech model b (1 MB) and the speech model c (1 MB)"
        );
    }

    #[test]
    fn only_the_engines_own_leftovers_are_offered() {
        let runtime = Path::new("/data/runtime");
        let llama = runtime.join("llama");
        let current = "llama-b13132";
        assert!(is_old_engine(runtime, &llama, "llama-b12000", current));
        assert!(is_old_engine(runtime, &llama, "llama-b13132.old", current));
        assert!(is_old_engine(runtime, &llama, "llama-b13132-bin-ubuntu-vulkan-x64.tar.gz.part", current));
        assert!(!is_old_engine(runtime, &llama, current, current));
        assert!(!is_old_engine(runtime, &llama, "notes.txt", current));
        assert!(is_old_engine(runtime, runtime, "ffmpeg.old", current));
        assert!(is_old_engine(runtime, runtime, "ffmpeg-9.1-essentials_build.zip.part", current));
        // Model downloads are left to their own code, and nothing else in the runtime folder is touched.
        assert!(!is_old_engine(runtime, runtime, "models", current));
        assert!(!is_old_engine(runtime, runtime, "llama-b12000", current));
        assert!(!is_old_engine(runtime, &runtime.join("models"), "ggml-small.bin.part", current));
        assert!(!is_old_engine(runtime, Path::new("/home/me"), "x.old", current));
    }

    #[test]
    fn what_was_put_back_is_kept_30_days() {
        let folder = std::env::temp_dir().join(format!("loudio-put-back-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let now = 100 * DAY_MS;
        for at in [now - 31 * DAY_MS, now - 29 * DAY_MS] {
            fs::create_dir_all(folder.join(at.to_string())).unwrap();
        }
        fs::create_dir_all(folder.join("not-a-time")).unwrap();
        empty_older(&folder, now);
        let mut left: Vec<String> =
            fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, [(now - 29 * DAY_MS).to_string(), "not-a-time".to_string()]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn undo_says_what_comes_back() {
        let moved = |note: &str| Moved { note: note.into(), from: PathBuf::new(), to: PathBuf::new() };
        let cleaned = |made: Made| Cleaned { done: Vec::new(), skipped: Vec::new(), made, gained: None };
        assert_eq!(cleaned(Made::default()).undo(), None);
        assert_eq!(cleaned(Made { moved: vec![moved("a")] }).undo().as_deref(), Some("1 recording"));
        assert_eq!(cleaned(Made { moved: vec![moved("a"), moved("b")] }).undo().as_deref(), Some("2 recordings"));
    }

    #[test]
    fn what_was_freed_is_what_the_disk_gained() {
        const GB: u64 = 1_000_000_000;
        assert_eq!(freed_words(12 * GB, Some(11 * GB)), format!("That freed {}.", size(12 * GB)));
        assert_eq!(freed_words(12 * GB, None), format!("That freed {}.", size(12 * GB)));
        assert_eq!(freed_words(5_000_000, Some(0)), format!("That freed {}.", size(5_000_000)));
        let shared = freed_words(12 * GB, Some(GB));
        assert!(shared.contains(&size(12 * GB)) && shared.contains(&format!("only {} more free", size(GB))), "{shared}");
        assert!(freed_words(12 * GB, Some(0)).contains("no more space free yet"));
    }

    #[test]
    fn only_a_plain_order_cleans_without_a_card() {
        for text in [
            "Clear the caches", "clean up my computer", "Could you check my disk and clean it up?", "My disk is full, clean the caches please",
            "I want to clean my Mac", "Loudio, please empty the npm cache", "free up some space", "Yes, clean 1 and 3", "I would like to clear the caches",
        ] {
            assert!(tells_to_clean(text), "{text}");
        }
        for text in [
            "Show me what can be cleaned", "What can I clean?", "How do I clear the npm cache?", "Don't clean anything", "Can I clean the caches safely?",
            "Tell me how to check the disk and clean the caches", "Write a script to find old logs and delete them", "Is it safe to clean 2?",
            "My room needs to be clean", "Check the disk before you clean it", "The cache was cleaned yesterday", "",
        ] {
            assert!(!tells_to_clean(text), "{text}");
        }
        for text in ["Yes, please", "ok", "Go ahead", "Do it", "sure, clean that"] {
            assert!(says_yes(text), "{text}");
        }
        for text in ["Do you know Python?", "Go to the next chapter", "Yes, but not the logs", "No", "ok what is the capital of France"] {
            assert!(!says_yes(text), "{text}");
        }
    }

    #[test]
    fn only_the_program_itself_closes_without_a_card() {
        let chrome = [Item::Program { name: "Google Chrome".into(), procs: Vec::new(), leaders: Vec::new(), bytes: 1 }];
        for text in ["Close Chrome", "please quit Google Chrome", "Can you close 4?", "shut down chrome"] {
            assert!(tells_to_close(text, &chrome), "{text}");
        }
        for text in ["Close the tabs in Chrome", "How do I close Chrome?", "Don't close Chrome", "Close Firefox"] {
            assert!(!tells_to_close(text, &chrome), "{text}");
        }
    }

    #[test]
    fn clears_what_was_meant_and_no_more() {
        let cache = |number: u32, id: &str, name: &str, path: &str| Listed {
            number,
            item: Item::Cache { id: id.into(), name: name.into(), paths: vec![path.into()], bytes: 200_000_000, newest_ms: 0, cutoff_ms: None },
        };
        let listed = [
            cache(1, "npm", "npm's download cache", "/c/npm"),
            cache(2, "updates", "updates that apps downloaded and already installed", "/c/up"),
            cache(3, "build:/home/a/shop/target", "the Rust build folder of ~/shop", "/home/a/shop/target"),
            cache(4, "build:/home/a/site/.next", "the Next.js build folder of ~/site", "/home/a/site/.next"),
            Listed { number: 5, item: Item::Bin { entries: vec!["a".into()], items: 1, bytes: Some(9) } },
            Listed { number: 6, item: Item::Model { id: "m".into(), name: "the speech model Small".into(), bytes: 9 } },
        ];
        let now = |text: &str| to_clean_now(text, &listed, &["disk", "loudio"]);
        assert_eq!(now("Clean up my computer"), (vec![1, 2], true));
        assert_eq!(now("Clear all the caches and free up space"), (vec![1, 2], false));
        assert_eq!(now("Clear the npm cache"), (vec![1], false));
        assert_eq!(now("Empty the bin"), (vec![5], false));
        assert_eq!(now("Clean my build folders"), (vec![3, 4], false));
        assert_eq!(now("Clean the shop build folder"), (vec![3], false));
        assert_eq!(now("Clean the Next build folders"), (vec![4], false));
        // Not on the list: never the others in its place.
        for text in ["Clear the Spotify cache", "Clear the cache of Spotify", "Clean the blog build folder", "What can be cleaned?"] {
            assert_eq!(now(text), (Vec::new(), false), "{text}");
        }
        // Only what was just looked at.
        assert_eq!(to_clean_now("Clean up my computer", &listed, &["loudio"]), (Vec::new(), true));
    }

    #[test]
    fn in_code_a_number_may_be_a_line() {
        let listed = [Listed { number: 2, item: Item::Download { id: "n".into(), name: "Small".into(), bytes: 1 } }];
        for text in ["Clean 2", "please delete number 2", "Delete Small too"] {
            assert!(is_only_an_order(text, &listed), "{text}");
        }
        for text in ["Remove line 2", "Delete the 2 tests", "Close the 2 dialogs", "Clean up this function"] {
            assert!(!is_only_an_order(text, &listed), "{text}");
        }
    }

    #[test]
    fn says_what_was_left_and_why() {
        let cache = |id: &str| Item::Cache { id: id.into(), name: "x".into(), paths: Vec::new(), bytes: 5_000_000, newest_ms: 0, cutoff_ms: None };
        assert!(is_left_after_all(&cache("build:/a/target")) && !is_left_after_all(&cache("npm")));
        assert!(is_left_after_all(&Item::Bin { entries: Vec::new(), items: 0, bytes: None }));
        let look = computer_listing(&[], &["npm's download cache, because its program is open".into()]);
        assert_eq!(not_cleanable_in(&look), Some("npm's download cache, because its program is open."));
        assert_eq!(not_cleanable_in(&computer_listing(&[], &[])), None);
    }

    #[test]
    fn what_could_be_lost_always_has_a_card() {
        assert!(!Item::Bin { entries: Vec::new(), items: 0, bytes: None }.comes_back());
        assert!(!Item::Recordings { notes: Vec::new() }.comes_back());
        assert!(!Item::Model { id: "a".into(), name: "b".into(), bytes: 1 }.comes_back());
        assert!(!Item::Admin { job: admin::Job::Packages { names: vec!["a".into()] }, bytes: 1 }.comes_back());
        assert!(Item::Admin { job: admin::Job::Downloads, bytes: 1 }.comes_back());
    }

}
