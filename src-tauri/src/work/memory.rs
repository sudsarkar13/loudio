//! What Chat remembers about the person: a text file for each topic, one fact
//! to a line, which the person may change in any editor. `memory.json` beside
//! them holds the number and dates of each line. All are read fresh before
//! every change. Nothing here is sent anywhere.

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
pub const MOST_CHARS: usize = 300;
const FILE: &str = "memory.json";
const REJECTED: &str = "memory.rejected.json";
/// `memory.json` as it was before the files.
const BEFORE_FILES: &str = "memory.before-files.json";
const FOLDER: &str = "memory";
/// Version 2 has the files.
const VERSION: u32 = 2;

const PAGES: [(Kind, &str, &str); 6] = [
    (Kind::Person, "about-me.md", "About me"),
    (Kind::Work, "work.md", "Work"),
    (Kind::Likes, "likes.md", "Likes"),
    (Kind::Projects, "projects.md", "Projects"),
    (Kind::Problems, "problems-and-fixes.md", "Problems and fixes"),
    (Kind::Other, "other.md", "Other"),
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Person,
    Work,
    Likes,
    Projects,
    Problems,
    Other,
}

impl Kind {
    /// The topic of a fact, by its words.
    fn of(text: &str) -> Self {
        const PROBLEMS: [&str; 9] = ["fixed", "solved", "fix", "error", "broken", "crash", "crashes", "workaround", "bug"];
        const LIKES: [&str; 12] =
            ["like", "likes", "love", "loves", "prefer", "prefers", "favourite", "favorite", "enjoys", "hates", "dislikes", "answers"];
        const PROJECTS: [&str; 5] = ["building", "developing", "project", "projects", "app"];
        const WORK: [&str; 10] =
            ["works", "job", "profession", "office", "company", "colleague", "client", "clients", "manager", "salary"];
        let words = words_of(text);
        let has = |any: &[&str]| words.iter().any(|word| any.contains(&word.as_str()));
        let line = words.join(" ");
        if has(&PROBLEMS) {
            Self::Problems
        } else if has(&LIKES) {
            Self::Likes
        } else if has(&PROJECTS) {
            Self::Projects
        } else if has(&WORK) || ["i work as", "i work at", "i work for"].iter().any(|start| line.contains(start)) {
            Self::Work
        } else {
            Self::Person
        }
    }

    fn from_word(word: &str) -> Self {
        match word.trim().to_lowercase().as_str() {
            "work" => Self::Work,
            "likes" => Self::Likes,
            "projects" => Self::Projects,
            "problems" => Self::Problems,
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
    /// Lines of the files that may not be kept: left there, and never told.
    #[serde(skip)]
    left: Vec<(Kind, String)>,
}

impl Memory {
    /// The lines of a topic's file.
    fn lines(&self, kind: Kind) -> Vec<String> {
        let notes = self.notes.iter().filter(|note| note.kind == kind).map(|note| note.text.clone());
        notes.chain(self.left.iter().filter(|(of, _)| *of == kind).map(|(_, line)| line.clone())).collect()
    }

    /// Before the files, every note from a chat was about the person.
    fn sort_by_topic(&mut self) {
        for note in self.notes.iter_mut().filter(|note| note.by == By::Chat && note.kind == Kind::Person) {
            note.kind = Kind::of(&note.text);
        }
    }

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

/// The note a message plainly asks to keep: "Remember that I like tea",
/// "Can you please keep in mind that my desk is 4B?". Loudio shows that card
/// itself. "Do you remember…?" is a question, and a message that also says
/// something else is left to `facts_in`, so that the rest is answered.
pub fn asked_to_remember(text: &str) -> Option<String> {
    const BEFORE: [&str; 14] = [
        "please", "kindly", "also", "ok", "okay", "hey", "loudio", "can you", "could you", "will you", "would you",
        "i want you to", "i'd like you to", "i would like you to",
    ];
    const ASKS: [&str; 15] = [
        "remember", "don't forget", "do not forget", "keep in mind", "make a note", "take a note", "note down",
        "save this to your memory", "save this in your memory", "save to your memory", "save to memory",
        "add this to your memory", "add to your memory", "add to memory", "put this in your memory",
    ];
    const ASKING: [&str; 9] = ["what", "when", "where", "who", "which", "how", "why", "if", "whether"];
    fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
        let rest = text.get(start.len()..).filter(|_| text[..start.len()].eq_ignore_ascii_case(start))?;
        (!rest.starts_with(char::is_alphanumeric)).then(|| rest.trim_start_matches([' ', ':', ',', '-']))
    }
    let text = text.trim().replace('’', "'");
    let mut rest = text.as_str();
    while let Some(next) = BEFORE.iter().find_map(|word| after(rest, word)) {
        rest = next;
    }
    let rest = ASKS.iter().find_map(|word| after(rest, word))?;
    let rest = after(rest, "that").unwrap_or(rest);
    let rest = rest.trim().trim_end_matches(['.', '!', '?']).trim();
    let says_more = [". ", "? ", "! ", "\n"].iter().any(|end| rest.contains(end));
    if rest.is_empty() || says_more || ASKING.iter().any(|word| after(rest, word).is_some()) {
        return None;
    }
    let mut chars = rest.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

/// The note a message plainly asks to forget: "Forget my dog's name", or
/// "Forget that" for `last`, the note this chat kept last. Loudio shows that
/// card itself. Nothing when no note, or more than one, fits.
pub fn asked_to_forget(notes: &[Note], text: &str, last: Option<&str>) -> Option<u32> {
    let words = words_of(&text.replace(['’', '\''], " "));
    let polite = ["please", "can", "could", "you", "ok", "okay", "now"];
    let at = words.iter().position(|word| !polite.contains(&word.as_str()))?;
    if words[at] != "forget" {
        return None;
    }
    let mut about = keywords(&words[at + 1..].join(" "));
    about.retain(|word| word != "note" && word != "please");
    // "My dog's name" is about the dog.
    if about.len() > 1 {
        about.remove("name");
    }
    if about.is_empty() {
        return notes.iter().find(|note| last.is_some_and(|last| plain(last) == plain(&note.text))).map(|note| note.number);
    }
    let fit = |note: &Note| keywords(&note.text).intersection(&about).count();
    let most = notes.iter().map(fit).max().filter(|most| *most > 0)?;
    let mut best = notes.iter().filter(|note| fit(note) == most);
    best.next().filter(|_| best.next().is_none()).map(|note| note.number)
}

// --- Facts said in passing ----------------------------------------------------------

/// Longer messages are pasted text, which may be about someone else.
const MOST_SAID: usize = 1_200;

/// Whether a message may say something about the person: it speaks of "I" or
/// "my", and does not hand over a text to work on, whose "I" may be anyone.
pub fn about_self(text: &str) -> bool {
    const SELF: [&str; 22] = [
        "i", "i'm", "im", "i've", "i'd", "my", "me", "mine", "we", "our", "main", "mera", "meri", "mujhe", "मैं", "मेरा",
        "मेरी", "मेरे", "मुझे", "আমি", "আমার", "আমাকে",
    ];
    const ON_A_TEXT: [&str; 16] = [
        "write", "draft", "translate", "translation", "spelling", "grammar", "proofread", "rewrite", "rephrase", "paraphrase",
        "reword", "summarize", "summarise", "pretend", "roleplay", "imagine",
    ];
    let lower = text.to_lowercase().replace('’', "'");
    text.chars().count() <= MOST_SAID
        && !only_asks(&lower)
        && !words_of(&lower).iter().any(|word| ON_A_TEXT.contains(&word.as_str()))
        && lower
            .split(|c: char| c.is_whitespace() || (c.is_ascii_punctuation() && c != '\'') || c == '।')
            .any(|word| SELF.contains(&word))
}

/// Whether a message is one question and tells nothing: "In which city do I
/// live?" had offered to change the note to "Lives in a city". "What can I cook,
/// I'm vegetarian?" still tells something.
fn only_asks(lower: &str) -> bool {
    const ASKING: [&str; 10] = ["what", "what's", "which", "who", "whose", "where", "when", "why", "how", "do"];
    // Not "I work" or "I like", which "Where do I work?" holds too.
    const TELLING: [&str; 7] = [" i'm ", " i am ", " i've ", " i have ", " i can't ", " i cannot ", " i don't "];
    let Some(asked) = lower.trim().strip_suffix('?') else { return false };
    let spaced = format!(" {} ", asked.replace(',', " "));
    !asked.contains(['.', '!', '?', '\n'])
        && asked.split_whitespace().take(2).any(|word| ASKING.contains(&word))
        && !TELLING.iter().any(|telling| spaced.contains(telling))
}

const FACTS: &str = "You read one message a person sent to their assistant. List the lasting facts it states about the \
    person: name, family, friends, pets, home, work, studies, what they are building, health, food, likes, belongings, and how they want to be answered. Write each \
    as one short line without \"I\", in the message's language. Leave out moods, plans for today, questions, opinions \
    about something else, and facts about their computer. Most messages have none: then the list is empty.";

const FACT_EXAMPLES: [(&str, &str); 7] = [
    ("Hi, I'm Asha and I run a bakery. Can you write a poem?", r#"{"facts":["Name is Asha","Runs a bakery"]}"#),
    ("I am bored, tell me a joke.", r#"{"facts":[]}"#),
    ("My brother Tom is visiting. What should I cook? I can't eat gluten.", r#"{"facts":["Has a brother called Tom","Cannot eat gluten"]}"#),
    ("I think my disk is full, can you check?", r#"{"facts":[]}"#),
    ("I prefer long, detailed answers.", r#"{"facts":["Prefers long, detailed answers"]}"#),
    ("I have to call the bank by noon.", r#"{"facts":[]}"#),
    ("Can you fix this line I wrote?", r#"{"facts":[]}"#),
];

/// The lasting facts a message states about the person, each to be kept. Asked of the model in a fixed form, since a small one does not call
/// a tool for it; then held to the person's own words.
pub async fn facts_in(app: &AppHandle, message: &str) -> Vec<String> {
    let wait = std::time::Duration::from_secs(30);
    match crate::rewrite::chat(app, FACTS, &FACT_EXAMPLES, message, 160, wait, Some(facts_schema())).await {
        Ok(said) => facts_said(&said, message),
        Err(_) => Vec::new(),
    }
}

fn facts_schema() -> Value {
    serde_json::json!({
        "type": "object",
        "properties": { "facts": { "type": "array", "items": { "type": "string" }, "maxItems": 4 } },
        "required": ["facts"],
    })
}

/// For measuring a model: `facts_in` on a server already running.
#[cfg(test)]
pub async fn facts_at(port: u16, message: &str) -> Vec<String> {
    facts_said(&crate::rewrite::chat_at(port, FACTS, &FACT_EXAMPLES, message, facts_schema()).await.unwrap(), message)
}

/// The facts in the model's answer that the message itself says.
fn facts_said(said: &str, message: &str) -> Vec<String> {
    const PASSING: [&str; 11] =
        ["wants to ", "needs to ", "has to ", "would like to ", "is asking", "asks ", "is looking for", "is trying", "is going to ", "thinks ", "is moving "];
    let facts = serde_json::from_str::<Value>(said).ok().and_then(|said| said["facts"].as_array().cloned()).unwrap_or_default();
    let words = words_of(message);
    // A note about a Hindi message may be in English, so only Latin letters are compared.
    let comparable = message.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_ascii());
    let is_said = |fact: &str| {
        const LINKING: [&str; 12] = ["name", "called", "named", "likes", "lives", "works", "prefers", "wants", "person", "cannot", "does", "answers"];
        let own: Vec<String> = keywords(fact).into_iter().filter(|word| !LINKING.contains(&word.as_str())).collect();
        let found = own.iter().filter(|word| {
            let stem: String = word.chars().take(4).collect();
            words.iter().any(|said| said.starts_with(&stem))
        });
        !own.is_empty() && found.count() * 2 > own.len()
    };
    let mut kept: Vec<String> = Vec::new();
    for fact in facts.iter().filter_map(Value::as_str) {
        let Ok(fact) = checked(fact.trim().trim_end_matches('.')) else { continue };
        let lower = fact.to_lowercase();
        // True only for now: "Moved last month".
        const SOON_OLD: [&str; 12] =
            ["today", "tonight", "tomorrow", "yesterday", "right now", "this week", "this month", "this morning", "last week", "last month", "next week", "next month"];
        let is_brief = PASSING.iter().any(|start| lower.starts_with(start)) || SOON_OLD.iter().any(|when| lower.contains(when));
        if is_brief || (comparable && !is_said(&fact)) || kept.contains(&fact) {
            continue;
        }
        kept.push(fact);
    }
    kept
}

// --- A note put right ---------------------------------------------------------------

/// Whether a message plainly asks to change what is remembered: "Update that in
/// the memory too". What to change was said just before.
pub fn asks_to_update(text: &str) -> bool {
    const KEPT: [&str; 11] = [
        " the memory ", " your memory ", " my memory ", " in memory ", " to memory ", " that note ", " saved note ", " saved notes ",
        " your note ", " your notes ", " memory too ",
    ];
    const ASKING: [&str; 10] = ["how", "what", "why", "when", "where", "who", "did", "do", "does", "write"];
    const OTHER: [&str; 9] = ["leak", "leaks", "usage", "card", "ram", "code", "function", "program", "story"];
    let words = words_of(text);
    let line = format!(" {} ", words.join(" "));
    let changes = words.iter().any(|word| ["update", "change", "correct", "fix", "edit", "add"].contains(&word.as_str()));
    // A longer one is about a text or a story, not a note.
    changes
        && words.len() <= 25
        && !words.iter().any(|word| OTHER.contains(&word.as_str()))
        && !words.first().is_some_and(|word| ASKING.contains(&word.as_str()))
        && KEPT.iter().any(|kept| line.contains(kept))
}

/// An answer without the first sentence, when that says a note was changed
/// that waits for the person's yes. Nothing when no more is left.
pub fn without_claim(answer: &str) -> Option<&str> {
    let end = answer.find(['.', '!', '\n']).map_or(answer.len(), |at| at + 1);
    let (first, rest) = answer.split_at(end);
    let lower = first.trim().to_lowercase().replace('’', "'");
    let claims = ["i have ", "i've ", "okay, i", "ok, i", "your ", "remembered", "noted", "updated", "changed", "saved"].iter().any(|start| lower.starts_with(start)) && says_it_changed(&lower);
    Some(if claims { rest.trim() } else { answer }).filter(|left| !left.is_empty())
}

/// Whether an answer says that a note was changed.
pub fn says_it_changed(answer: &str) -> bool {
    let answer = answer.to_lowercase();
    ["updated", "changed", "corrected", "added", "saved", "noted", "remember"].iter().any(|word| answer.contains(word))
}

/// The notes a message may put right or add to: those that share a word with it.
pub fn may_change<'a>(notes: &'a [Note], said: &str) -> Vec<&'a Note> {
    let own = keywords(said);
    notes.iter().filter(|note| !keywords(&note.text).is_disjoint(&own)).take(8).collect()
}

const CHANGE: &str = "You keep short notes about a person. You read some notes and what the person just said. If they correct \
    one of the notes, or give a missing detail of the very thing it is about, answer with its number and the whole note as it \
    should read now: keep every word of it that is still true. If they only ask or talk about it, or speak of something else, \
    answer 0 and an empty text.";

const CHANGE_EXAMPLES: [(&str, &str); 3] = [
    ("Notes:\n3. Office address is 4 Hill Road, Pune\n\nThey said: The office is on the second floor.", r#"{"note":3,"text":"Office address is 4 Hill Road, second floor, Pune"}"#),
    ("Notes:\n2. Has a cat called Milo\n\nThey said: What should I feed my cat?", r#"{"note":0,"text":""}"#),
    ("Notes:\n5. Sister Tara lives in Delhi\n\nThey said: No, my sister lives in Jaipur, not Delhi.", r#"{"note":5,"text":"Sister Tara lives in Jaipur"}"#),
];

fn change_question(notes: &[&Note], said: &str) -> String {
    let list: Vec<String> = notes.iter().map(|note| format!("{}. {}", note.number, note.text)).collect();
    format!("Notes:\n{}\n\nThey said: {said}", list.join("\n"))
}

/// Written in the order of the alphabet: the note is chosen before its text is written.
fn change_schema() -> Value {
    serde_json::json!({
        "type": "object",
        "properties": { "note": { "type": "integer" }, "text": { "type": "string" } },
        "required": ["note", "text"],
    })
}

/// What to call `remember` with to put right the note a message corrects or adds to.
pub async fn change_in(app: &AppHandle, notes: &[Note], said: &str) -> Option<Value> {
    let near = may_change(notes, said);
    if near.is_empty() || said.chars().count() > MOST_SAID {
        return None;
    }
    let wait = std::time::Duration::from_secs(30);
    let answer = crate::rewrite::chat(app, CHANGE, &CHANGE_EXAMPLES, &change_question(&near, said), 160, wait, Some(change_schema())).await;
    change_said(&answer.ok()?, &near, said)
}

/// For measuring a model: `change_in` on a server already running.
#[cfg(test)]
pub async fn change_on(port: u16, notes: &[Note], said: &str) -> Option<Value> {
    let near = may_change(notes, said);
    if near.is_empty() {
        return None;
    }
    let answer = crate::rewrite::chat_at(port, CHANGE, &CHANGE_EXAMPLES, &change_question(&near, said), change_schema()).await.unwrap();
    change_said(&answer, &near, said)
}

/// The change in the model's answer, when each word and number of the new note
/// is in the old one or in what was said. Only a correction may drop a word.
fn change_said(answer: &str, notes: &[&Note], said: &str) -> Option<Value> {
    const CORRECTS: [&str; 17] = [
        "not", "no", "wrong", "incorrect", "correct", "correction", "mistake", "actually", "instead", "change", "changed", "update",
        "updated", "now", "longer", "moved", "isn",
    ];
    const JOINING: [&str; 5] = ["who", "which", "and", "with", "the"];
    // "I also have a cat" is a note of its own, not more about the dog.
    let lower = said.to_lowercase();
    if ["also have", "also a ", "another "].iter().any(|more| lower.contains(more)) {
        return None;
    }
    let answer: Value = serde_json::from_str(answer).ok()?;
    let old = notes.iter().find(|note| Some(u64::from(note.number)) == answer["note"].as_u64())?;
    let text = checked(answer["text"].as_str()?.trim().trim_end_matches('.')).ok()?;
    let (was, new, own) = (words_of(&old.text), words_of(&text), words_of(said));
    let is_known = |word: &String| word.chars().count() < 3 && !word.chars().any(|c| c.is_ascii_digit()) || JOINING.contains(&word.as_str()) || was.contains(word) || own.contains(word);
    // Another number in the place of one is a change that needs no "not" or "wrong":
    // "My PIN code is …", said again.
    let is_number = |word: &str| word.chars().any(|c| c.is_ascii_digit());
    let is_swapped = |word: &String| is_number(word) && new.iter().any(|other| is_number(other) && other.len() == word.len() && !was.contains(other));
    let drops = keywords(&old.text).difference(&keywords(&text)).any(|word| !is_swapped(word));
    // "I like tea" for "Likes tea" says nothing new, and what was said got lost.
    let adds = !keywords(&text).is_subset(&keywords(&old.text)) || new.iter().any(|word| is_number(word) && !was.contains(word));
    let corrects = own.iter().any(|word| CORRECTS.contains(&word.as_str()));
    if !new.iter().all(is_known) || !(adds || drops) || (drops && !corrects) || keywords(&old.text).is_disjoint(&keywords(&text)) {
        return None;
    }
    Some(serde_json::json!({ "text": text, "replaces": old.number }))
}

/// Whether a fact is what a changed note now says, so it is not kept beside it.
pub fn is_in_change(notes: &[Note], change: &Value, fact: &str) -> bool {
    let old = notes.iter().find(|note| Some(u64::from(note.number)) == change["replaces"].as_u64());
    let mut added = keywords(change["text"].as_str().unwrap_or_default());
    if let Some(old) = old {
        added = added.difference(&keywords(&old.text)).cloned().collect();
    }
    !added.is_disjoint(&keywords(fact))
}

/// What to call `remember` with for a fact, or nothing when a note says it
/// already. A new name, home, job, diet or way of answering is a change to the
/// old one.
pub fn as_note(notes: &[Note], fact: &str) -> Option<Value> {
    let own = keywords(fact);
    if notes.iter().any(|note| plain(&note.text) == plain(fact) || (!own.is_empty() && own.is_subset(&keywords(&note.text)))) {
        return None;
    }
    let topic = |text: &str| {
        let text = plain(text);
        if text.starts_with("name is") || text.starts_with("my name is") {
            Some("name")
        } else if text.starts_with("lives in") || text.starts_with("i live in") {
            Some("home")
        } else if text.starts_with("works as") || text.starts_with("i work as") {
            Some("job")
        } else if words_of(&text).iter().any(|word| ["vegetarian", "vegan", "meat", "chicken"].contains(&word.as_str())) {
            Some("diet")
        } else if words_of(&text).iter().any(|word| word == "answers" || word == "replies") {
            Some("answers")
        } else {
            None
        }
    };
    let replaces = topic(fact).and_then(|about| notes.iter().find(|note| topic(&note.text) == Some(about))).map(|note| note.number);
    Some(match replaces {
        Some(number) => serde_json::json!({ "text": fact, "replaces": number }),
        None => serde_json::json!({ "text": fact }),
    })
}

/// The person lets Loudio offer notes: Settings, Memory, "Learn from chats".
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
    let mut memory: Memory = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| {
            anyhow!("memory.json could not be read, so Loudio leaves it as it is. Fix it or move it away to start again.")
        })?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Memory::default(),
        Err(error) => return Err(error).context("memory.json could not be read"),
    };
    if memory.version < VERSION {
        memory.sort_by_topic();
    }
    read_pages(&path.with_file_name(FOLDER), &mut memory)?;
    Ok(memory)
}

/// The facts of a file: its lines without titles, bullets and empty ones.
fn lines_of(page: &str) -> Vec<String> {
    let is_title = |line: &str| line.starts_with('#') && line.trim_start_matches('#').starts_with([' ', '\t']);
    page.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !is_title(line))
        .map(|line| ["- ", "* ", "• "].iter().find_map(|bullet| line.strip_prefix(bullet)).unwrap_or(line))
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty() && line != "-")
        .collect()
}

/// Takes in what the person changed in the files. One that is missing changes nothing.
fn read_pages(folder: &Path, memory: &mut Memory) -> Result<()> {
    let mut pages = Vec::new();
    for (kind, file, _) in PAGES {
        let at = folder.join(file);
        let page = match fs::read_to_string(&at) {
            Ok(page) => page,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(anyhow!("{file} could not be read, so Loudio leaves the memory as it is.")),
        };
        let changed = fs::metadata(&at).and_then(|about| about.modified()).ok();
        let changed = changed.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |since| since.as_millis() as u64);
        let mut kept = Vec::new();
        for line in lines_of(&page) {
            match checked(&line) {
                Ok(text) => kept.push(text),
                Err(_) => memory.left.push((kind, line)),
            }
        }
        pages.push((kind, kept, changed));
    }
    let is_same = |(kind, lines, _): &(Kind, Vec<String>, u64)| {
        memory.notes.iter().filter(|note| note.kind == *kind).map(|note| &note.text).eq(lines.iter())
    };
    if !pages.iter().all(is_same) {
        take_in(memory, &pages);
    }
    Ok(())
}

/// Makes the notes of these topics what their pages say. A line that was moved
/// or reworded keeps its number.
fn take_in(memory: &mut Memory, pages: &[(Kind, Vec<String>, u64)]) {
    let highest = memory.notes.iter().map(|note| note.number).max().unwrap_or(0);
    memory.next = memory.next.max(highest + 1);
    let said: HashSet<String> = pages.iter().flat_map(|(_, lines, _)| lines).map(|line| plain(line)).collect();
    let (mut old, mut notes): (Vec<Note>, Vec<Note>) =
        std::mem::take(&mut memory.notes).into_iter().partition(|note| pages.iter().any(|(kind, ..)| *kind == note.kind));
    for (kind, lines, changed) in pages {
        for text in lines {
            if notes.iter().any(|note| plain(&note.text) == plain(text)) {
                continue;
            }
            let reworded = |note: &Note| {
                note.kind == *kind && !said.contains(&plain(&note.text)) && !keywords(&note.text).is_disjoint(&keywords(text))
            };
            let at = old.iter().position(|note| plain(&note.text) == plain(text)).or_else(|| old.iter().position(reworded));
            if let Some(at) = at {
                let mut note = old.remove(at);
                if note.text != *text || note.kind != *kind {
                    (note.text, note.kind) = (text.clone(), *kind);
                    note.changed_ms = note.changed_ms.max(*changed);
                }
                notes.push(note);
            } else if notes.len() >= MOST_NOTES {
                memory.left.push((*kind, text.clone()));
            } else {
                let number = memory.number();
                notes.push(Note { number, text: text.clone(), kind: *kind, by: By::You, made_ms: *changed, changed_ms: *changed, used_ms: 0 });
            }
        }
    }
    memory.notes = notes;
}

/// A file with these facts in place of its own: only the lines that differ
/// change, so the person's titles and order stay.
fn laid_out(page: &str, lines: &[String]) -> String {
    let there = lines_of(page);
    let mut new = lines.iter().filter(|line| !there.contains(line));
    let mut out = String::new();
    for raw in page.lines() {
        match lines_of(raw).first() {
            Some(fact) if !lines.contains(fact) => {
                if let Some(line) = new.next() {
                    out.push_str(&format!("- {line}\n"));
                }
            }
            _ => out.push_str(&format!("{raw}\n")),
        }
    }
    out.extend(new.map(|line| format!("- {line}\n")));
    out
}

/// Writes the files that do not say what they should.
fn write_pages(folder: &Path, memory: &Memory) -> Result<()> {
    fs::create_dir_all(folder)?;
    for (kind, file, title) in PAGES {
        let at = folder.join(file);
        let lines = memory.lines(kind);
        let page = fs::read_to_string(&at).ok();
        if page.as_ref().is_some_and(|page| lines_of(page) == lines) {
            continue;
        }
        let partial = at.with_extension("md.part");
        fs::write(&partial, laid_out(&page.unwrap_or_else(|| format!("# {title}\n\n")), &lines))?;
        fs::rename(partial, at)?;
    }
    Ok(())
}

fn save_to(path: &Path, memory: &Memory) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let before = path.with_file_name(BEFORE_FILES);
    if memory.version < VERSION && path.exists() && !before.exists() {
        fs::copy(path, before)?;
    }
    // The files first: after a stop halfway, they are what counts.
    write_pages(&path.with_file_name(FOLDER), memory)?;
    let partial = path.with_extension("json.part");
    let index = Memory { version: VERSION, next: memory.next, notes: memory.notes.clone(), left: Vec::new() };
    fs::write(&partial, serde_json::to_vec_pretty(&index)?)?;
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
    Ok(serde_json::to_string_pretty(&Memory { version: VERSION, ..memory })?)
}

/// A topic's file, as Settings shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub kind: Kind,
    pub title: &'static str,
    /// One fact to a line.
    pub text: String,
    /// Lines in the file that may not be kept, which no chat is given.
    pub left: Vec<String>,
}

fn pages_of(memory: &Memory) -> Vec<Page> {
    let left = |kind: Kind| memory.left.iter().filter(|(of, _)| *of == kind).map(|(_, line)| line.clone()).collect();
    PAGES.iter().map(|(kind, _, title)| Page { kind: *kind, title, text: memory.lines(*kind).join("\n"), left: left(*kind) }).collect()
}

/// The files, made when they are missing.
pub fn pages(app: &AppHandle) -> Result<Vec<Page>> {
    change_at(&path(app)?, |memory| Ok(pages_of(memory)))
}

pub fn folder(app: &AppHandle) -> Result<PathBuf> {
    Ok(path(app)?.with_file_name(FOLDER))
}

/// Saves a page the person changed in Settings. `was` is what it said when it was opened.
pub fn save_page(app: &AppHandle, kind: Kind, was: &str, text: &str) -> Result<Vec<Page>> {
    save_page_at(&path(app)?, kind, was, text)
}

fn save_page_at(path: &Path, kind: Kind, was: &str, text: &str) -> Result<Vec<Page>> {
    change_at(path, |memory| {
        if lines_of(was) != memory.lines(kind) {
            return Err(anyhow!("This page changed while it was open. Copy what you wrote, close it and open it again."));
        }
        let (mut lines, mut left) = (Vec::new(), Vec::new());
        for line in lines_of(text) {
            // One that was there already may stay: it is still not told.
            if memory.left.contains(&(kind, line.clone())) {
                left.push((kind, line));
                continue;
            }
            let short: String = line.chars().take(40).collect();
            let line = checked(&line).map_err(|error| anyhow!("“{short}”: {error}"))?;
            if let Some(there) = memory.notes.iter().find(|note| note.kind != kind && plain(&note.text) == plain(&line)) {
                let title = PAGES.iter().find(|(of, ..)| *of == there.kind).map_or("another page", |(_, _, title)| title);
                return Err(anyhow!("“{short}” is already in {title}."));
            }
            lines.push(line);
        }
        if memory.notes.iter().filter(|note| note.kind != kind).count() + lines.len() > MOST_NOTES {
            return Err(anyhow!("The memory holds {MOST_NOTES} lines. Take some out first."));
        }
        memory.left.retain(|(of, _)| *of != kind);
        memory.left.extend(left);
        take_in(memory, &[(kind, lines, now_ms())]);
        Ok(pages_of(memory))
    })
}

// --- What a note may say -----------------------------------------------------------

/// One line of up to `MOST_CHARS` characters, never a secret.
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

/// In India the postal code is called the PIN code. Six digits with a word of an
/// address are one, unless something that has a PIN to keep secret is named.
fn is_postal(text: &str) -> bool {
    const PLACE: [&str; 13] =
        ["address", "postal", "post", "postcode", "zip", "live", "lives", "city", "town", "village", "district", "road", "street"];
    const LOCKED: [&str; 20] = [
        "bank", "card", "atm", "upi", "debit", "credit", "account", "phone", "mobile", "sim", "lock", "locker", "door", "gate", "alarm",
        "safe", "login", "app", "laptop", "computer",
    ];
    let words = words_of(text);
    let has = |any: &[&str]| words.iter().any(|word| any.contains(&word.as_str()));
    let is_code = |word: &String| word.len() == 6 && !word.starts_with('0') && word.chars().all(|c| c.is_ascii_digit());
    words.iter().any(is_code) && has(&PLACE) && !has(&LOCKED)
}

fn is_secret(text: &str) -> bool {
    let mut lower = text.to_lowercase();
    if is_postal(text) {
        lower = lower.replace("pin", "postal");
    }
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
    /// It adds a note, and changes none.
    pub fn is_new(&self) -> bool {
        matches!(self, Self::Add { .. })
    }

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
            {
                let kind = kind.unwrap_or_else(|| Kind::of(&text));
                Ok(Proposal::Add { text, kind })
            }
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

/// Adds a note, or changes note `number`.
#[cfg(test)]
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

/// Whether a message asks what Loudio knows about the person.
pub fn asks_what_is_known(text: &str) -> bool {
    let text = format!(" {} ", words_of(text).join(" "));
    ["know", "remember", "remembered", "learned", "learnt"].iter().any(|word| text.contains(&format!(" {word} ")))
        && [" about me ", " about myself ", " my memory ", " your memory "].iter().any(|about| text.contains(about))
}

/// Whether a message asks how the memory works.
pub fn asks_how_it_works(text: &str) -> bool {
    let text = format!(" {} ", words_of(text).join(" "));
    text.contains(" your memory ") && ["how", "work", "works", "explain", "store", "stored"].iter().any(|word| text.contains(&format!(" {word} ")))
}

/// What the model is told for such a message, which it would otherwise guess.
pub const HOW_IT_WORKS: &str = "(They ask how your memory works. Answer with this, in your own words: “When you tell me \
    something lasting about yourself in Chat, I keep it as a short note and show it under my answer, with Undo. I use my \
    notes in later chats too, and I ask before I change or forget one. They are text files by topic, which you can read and \
    change in Settings, under Memory. They stay on this computer. I never keep passwords, and I do not keep past conversations.”)";

/// What to add for such a message: a small model names one note and stops.
pub fn how_to_tell(has_notes: bool) -> &'static str {
    if has_notes {
        "(They ask what you know about them: tell them every one of these notes, in plain words and without the numbers.)"
    } else {
        "(You have no notes about them yet. Say so, and that they can tell you something, say “Remember that…”, or add it in Settings, under Memory.)"
    }
}

/// How the notes are told before a message. Notes forgotten since are left out.
pub fn told(notes: &[Note], numbers: &[u32]) -> String {
    let lines: Vec<String> = numbers
        .iter()
        .filter_map(|number| notes.iter().find(|note| note.number == *number))
        .map(|note| format!("[{}] {}", note.number, note.text))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("What you know about this person, from your memory. Let it shape your answer, without saying it back unless they ask, and call them “you”:\n{}", lines.join("\n"))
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
    let is_old = file["version"].as_u64().unwrap_or(1) < u64::from(VERSION);
    let mut merged = Memory { version: mine.version, next: mine.next, notes: mine.notes.clone(), left: mine.left.clone() };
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
        if is_old && note.by == By::Chat && note.kind == Kind::Person {
            note.kind = Kind::of(&note.text);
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
    fn asking_to_remember_is_heard_in_many_words() {
        for (said, note) in [
            ("Remember that I like tea.", "I like tea"),
            ("Can you please remember that I'm allergic to nuts?", "I'm allergic to nuts"),
            ("Don’t forget that my car is a blue Swift.", "My car is a blue Swift"),
            ("Please keep in mind that I like short answers.", "I like short answers"),
            ("I want you to remember my dog is called Bruno", "My dog is called Bruno"),
            ("Save this to your memory: I use Ubuntu at work.", "I use Ubuntu at work"),
        ] {
            assert_eq!(asked_to_remember(said).as_deref(), Some(note), "{said}");
        }
        for said in [
            "Do you remember what I said?",
            "Can you remember what my car is?",
            "Remembering names is hard",
            "Remember that I like tea. What should I drink now?",
            "remember",
        ] {
            assert_eq!(asked_to_remember(said), None, "{said}");
        }
    }

    #[test]
    fn a_note_is_put_right_only_with_what_was_said() {
        let notes = [note(1, "Name is Ravi", 1), note(2, "Home address is 5 Lake Road, Kolkata", 1)];
        let change = |said: &str, answer: &str| change_said(answer, &may_change(&notes, said), said).map(|change| change["text"].as_str().unwrap().to_string());
        let said = "my address pin code is 700001";
        let new = "Home address is 5 Lake Road, Kolkata, PIN code 700001";
        assert_eq!(change(said, &format!(r#"{{"note":2,"text":"{new}"}}"#)).as_deref(), Some(new));
        for wrong in [
            // Another number, a word nobody said, a part that got lost, no change, and no such note.
            r#"{"note":2,"text":"Home address is 5 Lake Road, Kolkata, PIN code 700010"}"#,
            r#"{"note":2,"text":"Home address is 5 Lake Road, Kolkata, India, 700001"}"#,
            r#"{"note":2,"text":"Home address is Kolkata, PIN code 700001"}"#,
            r#"{"note":2,"text":"Home address is 5 Lake Road, Kolkata"}"#,
            r#"{"note":1,"text":"Name is Ravi, 700001"}"#,
            r#"{"note":0,"text":""}"#,
        ] {
            assert_eq!(change(said, wrong), None, "{wrong}");
        }
        let said = "No, my address is 7 Lake Road, not 5.";
        assert_eq!(change(said, r#"{"note":2,"text":"Home address is 7 Lake Road, Kolkata"}"#).as_deref(), Some("Home address is 7 Lake Road, Kolkata"));

        let notes = [note(4, "Has a dog called Bruno", 1), note(2, "Home address is 5 Lake Road, Kolkata", 1)];
        let change = |said: &str, answer: &str| change_said(answer, &may_change(&notes, said), said);
        assert!(change("My dog Bruno is a beagle.", r#"{"note":4,"text":"Has a dog called Bruno, who is a beagle"}"#).is_some());
        assert!(change("I also have a cat called Milo.", r#"{"note":4,"text":"Has a dog called Bruno, has a cat called Milo"}"#).is_none());

        let notes = [note(8, "Likes tea without milk", 1)];
        let change = |said: &str, answer: &str| change_said(answer, &may_change(&notes, said), said);
        assert!(change("I like jazz music", r#"{"note":8,"text":"I like tea without milk"}"#).is_none());
        assert!(change("I like green tea", r#"{"note":8,"text":"I like green tea without milk"}"#).is_some());

        let notes = [note(2, new, 1)];
        let again = "Home address is 5 Lake Road, Kolkata, PIN code 700029";
        let change = |answer: &str| change_said(answer, &may_change(&notes, "My address pin code is 700029."), "My address pin code is 700029.");
        assert!(change(&format!(r#"{{"note":2,"text":"{again}"}}"#)).is_some());
        assert!(change(r#"{"note":2,"text":"Home address is 5 Lake Road, PIN code 700029"}"#).is_none());

        let notes = [note(4, "Has a dog called Bruno", 1), note(2, "Home address is 5 Lake Road, Kolkata", 1)];
        let made = serde_json::json!({ "text": new, "replaces": 2 });
        assert!(is_in_change(&notes, &made, "Address PIN code is 700001"));
        assert!(!is_in_change(&notes, &made, "Has a dog called Bruno"));
    }

    #[test]
    fn an_answer_claims_no_change_that_waits() {
        assert_eq!(without_claim("I have updated your address information. Your full address is 5 Lake Road."), Some("Your full address is 5 Lake Road."));
        assert_eq!(without_claim("I’ve updated your address."), None);
        assert_eq!(without_claim("Remembered."), None);
        assert_eq!(without_claim("Max is a lovely name. Is he a puppy?"), Some("Max is a lovely name. Is he a puppy?"));
        assert_eq!(without_claim("Your full address is 5 Lake Road."), Some("Your full address is 5 Lake Road."));
    }

    #[test]
    fn asking_to_update_the_memory_is_heard() {
        for said in ["You should update the same thing in the memory itself also.", "Please correct that note.", "Add it to your memory too"] {
            assert!(asks_to_update(said), "{said}");
        }
        for said in [
            "How do I change a note?",
            "Add more memory, 16 GB of RAM",
            "What is in your memory?",
            "Update my computer",
            "Fix the memory leak in my code",
            "Write a note to my teacher and correct the spelling.",
            "Add a thank-you note for my colleague",
            "Fix the grammar in this note: see you soon",
        ] {
            assert!(!asks_to_update(said), "{said}");
        }
    }

    #[test]
    fn asking_to_forget_finds_the_one_note() {
        let note = |number, text: &str| Note { number, text: text.into(), kind: Kind::Person, by: By::Chat, made_ms: 1, changed_ms: 1, used_ms: 0 };
        let notes = [note(1, "Name is Ravi"), note(2, "Has a dog called Bruno"), note(3, "Has a cat called Mina")];
        assert_eq!(asked_to_forget(&notes, "Forget my dog's name.", None), Some(2));
        assert_eq!(asked_to_forget(&notes, "Forget my name", None), Some(1));
        assert_eq!(asked_to_forget(&notes, "Please forget about my dog", None), Some(2));
        assert_eq!(asked_to_forget(&notes, "Forget that.", Some("Has a cat called Mina")), Some(3));
        assert_eq!(asked_to_forget(&notes, "Forget that.", None), None);
        assert_eq!(asked_to_forget(&notes, "Forget what is called", None), None);
        assert_eq!(asked_to_forget(&notes, "Don't forget my dog", None), None);
    }

    #[test]
    fn asking_how_the_memory_works_is_heard() {
        assert!(asks_how_it_works("How does your memory work?") && asks_how_it_works("Explain your memory to me"));
        assert!(!asks_how_it_works("How much memory is in use?") && !asks_how_it_works("What is in your memory?"));
    }

    #[test]
    fn asking_what_is_known_is_heard() {
        assert!(asks_what_is_known("What do you know about me? Can you tell me?"));
        assert!(asks_what_is_known("What have you remembered about me?") && asks_what_is_known("What is in your memory? Do you remember me?"));
        assert!(!asks_what_is_known("What do you know about Rome?") && !asks_what_is_known("Tell me about yourself"));
    }

    #[test]
    fn a_fact_must_be_in_the_persons_own_words() {
        let kept = |facts: &str, message: &str| facts_said(&format!("{{\"facts\":[{facts}]}}"), message);
        assert_eq!(kept(r#""Name is not mentioned","Works as a teacher at a school in Pune""#, "I work as a teacher at a school in Pune."), ["Works as a teacher at a school in Pune"]);
        assert_eq!(kept(r#""Is vegetarian.""#, "I'm vegetarian. What can I cook?"), ["Is vegetarian"]);
        assert!(kept(r#""Wants to clean pip's cache""#, "I want to clean pip's cache first.").is_empty());
        assert_eq!(kept(r#""Moved last month","Lives in Kolkata""#, "I moved last month, I live in Kolkata now."), ["Lives in Kolkata"]);
        assert!(kept(r#""Password is tulip42""#, "My password is tulip42").is_empty());
        assert_eq!(kept(r#""Name is Ravi""#, "मेरा नाम रवि है"), ["Name is Ravi"]);
        assert!(facts_said("not json", "I am Ravi").is_empty());
        assert!(about_self("I'm vegetarian") && about_self("मेरा नाम रवि है।") && !about_self("What is the capital of Italy?"));
        assert!(about_self("From now on, answer me in one sentence."));
        for asked in ["In which city do I live?", "What is my dog called?", "Where do I work?"] {
            assert!(!about_self(asked), "{asked}");
        }
        assert!(about_self("What can I cook, I'm vegetarian?") && about_self("I live in Pune. What can I see there?"));
        assert!(!about_self("Can you check my spelling: I lives in London.") && !about_self("Write an email saying I am sick"));
        assert!(!about_self(&format!("I {}", "word ".repeat(300))));
    }

    #[test]
    fn a_new_home_takes_the_old_ones_place() {
        let note = |number, text: &str| Note { number, text: text.into(), kind: Kind::Person, by: By::Chat, made_ms: 1, changed_ms: 1, used_ms: 0 };
        let notes = [note(1, "Lives in Kolkata"), note(2, "Has a dog called Bruno"), note(3, "I like short answers")];
        assert_eq!(as_note(&notes, "Lives in Pune").unwrap()["replaces"], 1);
        let eats = [note(4, "Is vegetarian"), note(5, "Works as a teacher")];
        assert_eq!(as_note(&eats, "Eats chicken").unwrap()["replaces"], 4);
        assert_eq!(as_note(&eats, "Works as a nurse").unwrap()["replaces"], 5);
        assert_eq!(as_note(&notes, "I live in Delhi").unwrap()["replaces"], 1);
        assert_eq!(as_note(&notes, "Prefers detailed answers").unwrap()["replaces"], 3);
        assert!(as_note(&notes, "Has a cat called Mina").unwrap().get("replaces").is_none());
        assert!(as_note(&notes, "Has a dog called Bruno").is_none() && as_note(&notes, "Dog called Bruno").is_none());
    }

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
        Memory { version: VERSION, notes, ..Default::default() }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("loudio-memory-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join(FILE)
    }

    fn page(path: &Path, file: &str) -> PathBuf {
        path.with_file_name(FOLDER).join(file)
    }

    #[test]
    fn each_topic_has_a_file_that_the_person_can_change() {
        let path = folder("pages");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        save_at(&path, None, "Has a dog called Bruno", Kind::Person).unwrap();
        save_at(&path, None, "Works as a nurse", Kind::Work).unwrap();
        let about = page(&path, "about-me.md");
        assert_eq!(fs::read_to_string(&about).unwrap(), "# About me\n\n- Lives in Kolkata\n- Has a dog called Bruno\n");
        assert_eq!(fs::read_to_string(page(&path, "likes.md")).unwrap(), "# Likes\n\n");

        // Changed in an editor: a title of their own, one line reworded, one new and one moved here.
        fs::write(&about, "# About me\r\n\r\n## Home\r\nLives in Pune, near Kolkata Bakery\r\n* Has a dog called Bruno\r\n\r\n## More\r\n- Plays the sitar\r\n- Works as a nurse\r\n").unwrap();
        fs::write(page(&path, "work.md"), "").unwrap();
        let notes = load_from(&path).unwrap().notes;
        let said: Vec<(u32, &str, Kind)> = notes.iter().map(|note| (note.number, note.text.as_str(), note.kind)).collect();
        assert_eq!(said, [
            (1, "Lives in Pune, near Kolkata Bakery", Kind::Person),
            (2, "Has a dog called Bruno", Kind::Person),
            (4, "Plays the sitar", Kind::Person),
            (3, "Works as a nurse", Kind::Person),
        ]);

        // What a chat changes leaves the rest of the file as it was laid out.
        save_at(&path, Some(2), "Has a dog called Max", Kind::Person).unwrap();
        save_at(&path, None, "Speaks Bengali", Kind::Person).unwrap();
        assert_eq!(
            fs::read_to_string(&about).unwrap(),
            "# About me\n\n## Home\nLives in Pune, near Kolkata Bakery\n- Has a dog called Max\n\n## More\n- Plays the sitar\n- Works as a nurse\n- Speaks Bengali\n"
        );
        let before = load_from(&path).unwrap().notes;
        change_at(&path, |_| Ok(())).unwrap();
        assert_eq!(load_from(&path).unwrap().notes, before);
    }

    #[test]
    fn no_line_of_a_file_is_lost() {
        let path = folder("kept");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        // One that is deleted is made again; one that is emptied is empty.
        let about = page(&path, "about-me.md");
        fs::remove_file(&about).unwrap();
        change_at(&path, |_| Ok(())).unwrap();
        assert_eq!(lines_of(&fs::read_to_string(&about).unwrap()), ["Lives in Kolkata"]);

        // A secret stays in the file, and is never told.
        fs::write(&about, "- My password is hunter2\n- Lives in Kolkata\n").unwrap();
        save_at(&path, None, "Speaks Bengali", Kind::Person).unwrap();
        let kept = lines_of(&fs::read_to_string(&about).unwrap());
        assert!(kept.contains(&"My password is hunter2".to_string()) && kept.len() == 3, "{kept:?}");
        let memory = load_from(&path).unwrap();
        assert!(memory.notes.len() == 2 && memory.notes.iter().all(|note| !note.text.contains("hunter2")));
        assert!(!fs::read_to_string(&path).unwrap().contains("hunter2"));
        assert_eq!(pages_of(&memory)[0].left, ["My password is hunter2"]);
        // The rest of that page can still be changed in Settings, and the line taken out.
        let shown = pages_of(&memory)[0].text.clone();
        let pages = save_page_at(&path, Kind::Person, &shown, &format!("{shown}\nPlays the sitar")).unwrap();
        assert!(pages[0].left.len() == 1 && load_from(&path).unwrap().notes.len() == 3);
        let shown = pages[0].text.clone();
        let pages = save_page_at(&path, Kind::Person, &shown, "Lives in Kolkata").unwrap();
        assert!(pages[0].left.is_empty() && !fs::read_to_string(&about).unwrap().contains("hunter2"));

        // Stopped after the files were written and before the index: the files count.
        let index = fs::read(&path).unwrap();
        save_at(&path, None, "Has a cat called Milo", Kind::Person).unwrap();
        fs::write(&path, index).unwrap();
        assert!(load_from(&path).unwrap().notes.iter().any(|note| note.text == "Has a cat called Milo"));

        fs::write(&about, "").unwrap();
        change_at(&path, |_| Ok(())).unwrap();
        assert!(load_from(&path).unwrap().notes.is_empty());
        // One that is not text is left as it is.
        fs::write(&about, [0xff, 0xfe, 0x00]).unwrap();
        assert!(change_at(&path, |_| Ok(())).is_err());
        assert_eq!(fs::read(&about).unwrap(), [0xff, 0xfe, 0x00]);
    }

    #[test]
    fn a_page_is_saved_only_over_what_was_shown() {
        let path = folder("save-page");
        save_at(&path, None, "Lives in Kolkata", Kind::Person).unwrap();
        save_at(&path, None, "Works as a nurse", Kind::Work).unwrap();
        let shown = "Lives in Kolkata";
        let pages = save_page_at(&path, Kind::Person, shown, "Lives in Pune, not Kolkata\n\nPlays the sitar\n").unwrap();
        assert_eq!(pages[0].text, "Lives in Pune, not Kolkata\nPlays the sitar");
        assert_eq!(load_from(&path).unwrap().notes.iter().find(|note| note.number == 1).unwrap().text, "Lives in Pune, not Kolkata");
        // Chat saved something meanwhile; a secret; a line that is on another page.
        assert!(save_page_at(&path, Kind::Person, shown, "Plays the sitar").unwrap_err().to_string().contains("changed while it was open"));
        let shown = pages[0].text.clone();
        assert!(save_page_at(&path, Kind::Person, &shown, "PIN is 4821").is_err());
        assert!(save_page_at(&path, Kind::Person, &shown, "Works as a nurse").unwrap_err().to_string().contains("already in Work"));
        assert_eq!(pages_of(&load_from(&path).unwrap())[0].text, shown);
    }

    #[test]
    fn notes_from_before_the_files_are_sorted_once_and_kept() {
        let path = folder("before");
        let mut notes = vec![note(1, "Name is Ravi", 1), note(2, "Profession is teacher", 1), note(3, "Prefers short answers", 1), note(4, "Likes jazz", 1)];
        notes.iter_mut().take(3).for_each(|note| (note.kind, note.by) = (Kind::Person, By::Chat));
        (notes[3].kind, notes[3].by) = (Kind::Other, By::You);
        let old = serde_json::to_vec(&json!({ "version": 1, "next": 5, "notes": notes })).unwrap();
        fs::write(&path, &old).unwrap();
        change_at(&path, |_| Ok(())).unwrap();
        let kinds: Vec<Kind> = load_from(&path).unwrap().notes.iter().map(|note| note.kind).collect();
        assert_eq!(kinds, [Kind::Person, Kind::Work, Kind::Likes, Kind::Other]);
        assert_eq!(fs::read(path.with_file_name(BEFORE_FILES)).unwrap(), old);
        // Moved by hand, it stays there.
        save_at(&path, Some(2), "Profession is teacher", Kind::Person).unwrap();
        assert_eq!(load_from(&path).unwrap().notes.iter().find(|note| note.number == 2).unwrap().kind, Kind::Person);
    }

    #[test]
    fn a_fact_finds_its_topic() {
        for (fact, kind) in [
            ("Name is Ravi", Kind::Person),
            ("Home address is 5 Lake Road, Kolkata", Kind::Person),
            ("Works as a nurse", Kind::Work),
            ("Prefers short answers", Kind::Likes),
            ("Is building an app called Loudio", Kind::Projects),
            ("Wi-Fi was fixed by restarting the router", Kind::Problems),
        ] {
            assert_eq!(Kind::of(fact), kind, "{fact}");
        }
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
            "PIN code is 700001",
            "UPI pin is 482159, address 5 Lake Road",
            "Address of the bank, card pin code 482159",
            "Door pin code at my address is 482159",
            "Address pin code is 4821",
        ] {
            assert!(checked(secret).is_err(), "{secret}");
        }
        assert_eq!(checked("  Lives in   Kolkata ").unwrap(), "Lives in Kolkata");
        assert!(checked("Born in 1990, has 2 cats").is_ok());
        assert!(checked("Phone +91 98300 12345").is_ok());
        assert!(checked("Address PIN code is 700001").is_ok());
        assert!(checked("Home address is 5 Lake Road, Kolkata, pin code 700001").is_ok());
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
        assert_eq!(told(&notes, &[9, 12]), "What you know about this person, from your memory. Let it shape your answer, without saying it back unless they ask, and call them “you”:\n[9] Likes jazz");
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
        let file = serde_json::to_string(&Memory { version: VERSION, ..memory }).unwrap();
        let (import, rejected, _) = merge(&load_from(&path).unwrap(), &file).unwrap();
        assert_eq!((import.added.len(), import.changed.len(), import.same, rejected.len()), (0, 0, 2, 0));
    }
}
