//! Hindsight's notes: one for each matter, not for each time it happens.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::features::{self, Feature};

/// Kept at most. The one not seen for longest goes first.
const MOST_NOTES: usize = 300;
/// Of these, at most so many are messages still to be read.
const MOST_TO_SORT: usize = 100;
/// Times kept of each kind of work, to know what is usual here.
const MOST_TIMES: usize = 30;
/// Fewer say nothing about what is usual.
const ENOUGH_TIMES: usize = 20;
/// Slow is three times as long as usual, and at least this much longer.
const SLOW_BY_MS: u64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Loudio has it, and it failed.
    Problem,
    /// Loudio has it, and the person did not find it.
    HardToFind,
    /// Not on this system yet, as the Feature guide says.
    Known,
    /// Loudio does not have it.
    Missing,
    /// No internet or a full disk: nothing Loudio can mend.
    Outside,
    /// Something said in a chat, for the model to read later.
    ToSort,
}

/// A message in a chat. Its words stay there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub chat: String,
    pub at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub code: String,
    pub kind: Kind,
    pub part: String,
    pub feature: String,
    pub title: String,
    /// Why, or with what, where the code knows. Two reasons are two matters.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// What the last time was like: "Took 21 s, usually 4 s".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_time: Option<String>,
    pub times: u32,
    pub first_ms: u64,
    pub last_ms: u64,
    pub versions: Vec<String>,
    pub system: String,
    /// How often the feature worked since it last happened.
    #[serde(default)]
    pub worked_since: u32,
    /// How often in which chat, to forget it with the chat.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chats: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<Said>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Uses {
    pub times: u32,
    pub last_ms: u64,
}

/// Something seen, before it is written down.
#[derive(Debug, Clone, PartialEq)]
pub struct Matter {
    pub code: String,
    pub kind: Kind,
    pub feature: &'static str,
    pub part: &'static str,
    pub title: String,
    pub detail: String,
    pub last_time: Option<String>,
    pub chat: Option<String>,
    pub said_at: Option<u64>,
}

impl Matter {
    pub fn new(feature: &'static Feature, code: &str, title: &str) -> Self {
        let kind = if features::is_missing_here(feature) { Kind::Known } else { Kind::Problem };
        Self {
            code: code.into(),
            kind,
            feature: feature.id,
            part: feature.part,
            title: title.into(),
            detail: String::new(),
            last_time: None,
            chat: None,
            said_at: None,
        }
    }
}

/// How long a dictation took, and what it was.
#[derive(Debug, Clone, PartialEq)]
pub struct Timed {
    pub feature: &'static str,
    /// "Speech to text with small".
    pub work: String,
    pub sound_ms: u64,
    pub took_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Sight {
    Worked(&'static str),
    Seen(Matter),
    Timed(Timed),
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Book {
    pub notes: Vec<Note>,
    /// How often each feature worked, by version.
    pub worked: BTreeMap<String, BTreeMap<String, Uses>>,
    /// The last times of each kind of work on this computer.
    pub times: BTreeMap<String, Vec<u64>>,
}

impl Book {
    pub fn take(&mut self, sight: Sight, version: &str, now_ms: u64) {
        match sight {
            Sight::Worked(feature) => {
                let uses = self.worked.entry(feature.into()).or_default().entry(version.into()).or_default();
                uses.times += 1;
                uses.last_ms = now_ms;
                for note in self.notes.iter_mut().filter(|note| note.feature == feature) {
                    note.worked_since += 1;
                }
            }
            Sight::Seen(matter) => self.write(matter, version, now_ms),
            Sight::Timed(timed) => {
                if let Some(slow) = self.compare(timed) {
                    self.write(slow, version, now_ms);
                }
            }
        }
    }

    fn write(&mut self, matter: Matter, version: &str, now_ms: u64) {
        let said = matter.said_at.zip(matter.chat.clone()).map(|(at_ms, chat)| Said { chat, at_ms });
        let same = |note: &Note| {
            note.code == matter.code && note.feature == matter.feature && note.kind == matter.kind && note.detail == matter.detail && note.said == said
        };
        let place = self.notes.iter().position(same).unwrap_or_else(|| {
            self.notes.push(Note {
                code: matter.code.clone(),
                kind: matter.kind,
                part: matter.part.into(),
                feature: matter.feature.into(),
                title: matter.title.clone(),
                detail: matter.detail.clone(),
                last_time: None,
                times: 0,
                first_ms: now_ms,
                last_ms: now_ms,
                versions: Vec::new(),
                system: std::env::consts::OS.into(),
                worked_since: 0,
                chats: BTreeMap::new(),
                said: said.clone(),
            });
            self.notes.len() - 1
        });
        let note = &mut self.notes[place];
        note.times += 1;
        note.last_ms = now_ms;
        note.last_time = matter.last_time;
        note.worked_since = 0;
        if !note.versions.iter().any(|known| known == version) {
            note.versions.push(version.into());
        }
        if let Some(chat) = matter.chat {
            *note.chats.entry(chat).or_default() += 1;
        }
        self.drop_oldest(MOST_TO_SORT, |note| note.kind == Kind::ToSort);
        self.drop_oldest(MOST_NOTES, |_| true);
    }

    fn drop_oldest(&mut self, most: usize, counts: impl Fn(&Note) -> bool) {
        while self.notes.iter().filter(|note| counts(note)).count() > most {
            let oldest = self.notes.iter().enumerate().filter(|(_, note)| counts(note)).min_by_key(|(_, note)| note.last_ms);
            let Some((place, _)) = oldest else { return };
            self.notes.remove(place);
        }
    }

    /// Slow, for this computer: compared with the same work on about as much sound.
    fn compare(&mut self, timed: Timed) -> Option<Matter> {
        let (length, most_s) = [("up to 5 s", 5), ("5 to 15 s", 15), ("15 to 40 s", 40)]
            .into_iter()
            .find(|(_, most)| timed.sound_ms <= most * 1_000)
            .unwrap_or(("more than 40 s", 0));
        // Without an upper end, by each minute of sound.
        let share = |ms: u64| if most_s == 0 { ms * 60_000 / timed.sound_ms.max(1) } else { ms };
        let work = format!("{}, {length} of sound", timed.work);
        let times = self.times.entry(work.clone()).or_default();
        let mut sorted = times.clone();
        sorted.sort_unstable();
        times.push(share(timed.took_ms));
        if times.len() > MOST_TIMES {
            times.remove(0);
        }
        if sorted.len() < ENOUGH_TIMES {
            return None;
        }
        let middle = sorted[sorted.len() / 2];
        let usual = if most_s == 0 { middle * timed.sound_ms / 60_000 } else { middle };
        if timed.took_ms < usual * 3 || timed.took_ms < usual + SLOW_BY_MS {
            return None;
        }
        let seconds = |ms: u64| format!("{:.1} s", ms as f64 / 1_000.0);
        let mut slow = Matter::new(features::get(timed.feature), "voice.slow", "It took much longer than it does here");
        slow.detail = work;
        slow.last_time = Some(format!("Took {}, usually {}", seconds(timed.took_ms), seconds(usual)));
        Some(slow)
    }

    /// Deleting a chat deletes what was noted from it.
    pub fn forget_chat(&mut self, chat: &str) -> bool {
        let mut changed = false;
        self.notes.retain_mut(|note| {
            let Some(times) = note.chats.remove(chat) else { return true };
            changed = true;
            note.times = note.times.saturating_sub(times);
            note.times > 0
        });
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(detail: &str, chat: Option<&str>) -> Sight {
        let mut matter = Matter::new(features::get("updates"), "updates.failed", "Loudio could not update itself");
        matter.detail = detail.into();
        matter.chat = chat.map(str::to_string);
        Sight::Seen(matter)
    }

    #[test]
    fn the_same_failure_a_hundred_times_is_one_note() {
        let mut book = Book::default();
        for time in 0..100 {
            book.take(seen("The file could not be read", None), "1.0.0", time);
        }
        book.take(seen("Another reason", None), "1.0.0", 100);
        book.take(seen("The file could not be read", None), "1.1.0", 101);
        assert_eq!(book.notes.len(), 2);
        let note = &book.notes[0];
        assert_eq!((note.times, note.first_ms, note.last_ms), (101, 0, 101));
        assert_eq!(note.versions, ["1.0.0", "1.1.0"]);
    }

    #[test]
    fn uses_without_the_failure_are_counted_anew_after_it() {
        let mut book = Book::default();
        book.take(seen("", None), "1.0.0", 1);
        book.take(Sight::Worked("updates"), "1.0.0", 2);
        book.take(Sight::Worked("updates"), "1.1.0", 3);
        book.take(Sight::Worked("chat"), "1.1.0", 4);
        assert_eq!(book.notes[0].worked_since, 2);
        assert_eq!(book.worked["updates"]["1.1.0"], Uses { times: 1, last_ms: 3 });
        book.take(seen("", None), "1.1.0", 5);
        assert_eq!(book.notes[0].worked_since, 0);
    }

    #[test]
    fn a_deleted_chat_takes_its_share_along() {
        let mut book = Book::default();
        book.take(seen("both", Some("a")), "1", 1);
        book.take(seen("both", Some("a")), "1", 2);
        book.take(seen("both", Some("b")), "1", 3);
        book.take(seen("only a", Some("a")), "1", 4);
        book.take(seen("no chat", None), "1", 5);
        assert!(book.forget_chat("a"));
        assert_eq!(book.notes.iter().map(|note| (note.detail.as_str(), note.times)).collect::<Vec<_>>(), [("both", 1), ("no chat", 1)]);
        assert!(!book.forget_chat("a"));
        assert!(!serde_json::to_string(&book).unwrap().contains("\"a\""));
    }

    #[test]
    fn the_book_does_not_grow_for_ever() {
        let mut book = Book::default();
        for number in 0..500 {
            book.take(seen(&number.to_string(), None), "1", number);
        }
        assert_eq!(book.notes.len(), MOST_NOTES);
        assert_eq!(book.notes[0].detail, "200");
    }

    #[test]
    fn slow_is_what_is_slow_on_this_computer() {
        let mut book = Book::default();
        let mut dictate = |sound_s: u64, took_ms: u64| {
            let timed = Timed { feature: "dictation", work: "Speech to text with small".into(), sound_ms: sound_s * 1_000, took_ms };
            book.take(Sight::Timed(timed), "1", 1);
            book.notes.len()
        };
        // Nothing to compare with yet.
        assert_eq!(dictate(4, 60_000), 0);
        for _ in 0..25 {
            dictate(4, 2_000);
            dictate(120, 24_000);
        }
        // Three times as long, but only 4 s more.
        assert_eq!(dictate(4, 6_500), 0);
        // A long dictation takes long.
        assert_eq!(dictate(600, 130_000), 0);
        assert_eq!(dictate(4, 20_000), 1);
        assert_eq!(dictate(4, 21_000), 1);
        let note = &book.notes[0];
        assert_eq!((note.times, note.last_time.as_deref()), (2, Some("Took 21.0 s, usually 2.0 s")));
        assert_eq!(note.detail, "Speech to text with small, up to 5 s of sound");
    }

    #[test]
    fn a_book_of_an_older_version_still_opens() {
        let book: Book = serde_json::from_str(r#"{"notes":[{"code":"a.b","kind":"problem","part":"Voice","feature":"dictation","title":"T","times":1,"firstMs":1,"lastMs":1,"versions":[],"system":"linux"}]}"#).unwrap();
        assert_eq!(book.notes[0].worked_since, 0);
    }
}
