//! What a day was like and how each feature does, in words. The code writes
//! them from the counts: a model takes part only once it has passed its test
//! (section 11 of the plan).

use serde::Serialize;

use super::{
    book::{Book, Day, Kind, Note},
    features::{self, FEATURES},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// "2026-12-28".
    pub day: String,
    pub text: String,
    /// "64 dictations · 9 answers in Chat".
    pub uses: String,
    /// What happened on it, the most often first.
    pub notes: Vec<String>,
}

pub fn times(count: u32) -> String {
    match count {
        1 => "once".into(),
        2 => "twice".into(),
        _ => format!("{count} times"),
    }
}

fn many(count: usize, one: &str, more: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {more}") }
}

/// Asked for and not there, as opposed to there and failing.
pub fn is_wish(note: &Note) -> bool {
    matches!(note.kind, Kind::Missing | Kind::Wish) || matches!(note.code.as_str(), super::WISH | super::CANNOT)
}

fn write(day: &str, counts: &Day, book: &Book) -> Report {
    let mut seen: Vec<(&Note, u32)> = counts
        .seen
        .iter()
        .filter_map(|(id, count)| {
            let note = book.notes.iter().find(|note| &note.id == id)?;
            // A chat that was deleted took its share of the note along, not of the day.
            Some((note, (*count).min(note.times)))
        })
        .collect();
    seen.sort_by_key(|(note, count)| (std::cmp::Reverse(*count), std::cmp::Reverse(note.last_ms)));
    let of = |fits: &dyn Fn(&Note) -> bool| seen.iter().copied().filter(|(note, _)| fits(note)).collect::<Vec<_>>();

    let failed = of(&|note| note.kind == Kind::Problem && note.feedback.is_none());
    let mut text = Vec::new();
    match failed.as_slice() {
        [] => text.push("Loudio saw nothing fail.".to_string()),
        [(only, count)] => text.push(format!("One thing went wrong: {}, {}.", only.title, times(*count))),
        [(most, count), ..] => text.push(format!("{} things went wrong. The most often: {}, {}.", failed.len(), most.title, times(*count))),
    }
    let missing = of(&|note| note.kind == Kind::Missing);
    for (note, count) in missing.iter().take(2) {
        text.push(format!("{}, {}. Loudio cannot do that yet.", note.title, times(*count)));
    }
    if missing.len() > 2 {
        text.push(format!("{} it cannot do {} asked for.", many(missing.len() - 2, "more thing", "more things"), if missing.len() == 3 { "was" } else { "were" }));
    }
    for (note, _) in of(&|note| note.kind == Kind::HardToFind).iter().take(2) {
        text.push(format!("{}. {}.", note.title, note.detail));
    }
    for (note, _) in of(&|note| note.kind == Kind::Known).iter().take(2) {
        text.push(format!("{}. That is not on this system yet.", note.title));
    }
    // Each message is a note of its own; the day tells them by what they are.
    let mut messages = std::collections::BTreeMap::<&str, u32>::new();
    for (note, count) in of(&|note| note.kind == Kind::ToSort) {
        *messages.entry(&note.title).or_default() += count;
    }
    text.extend(messages.into_iter().map(|(title, count)| format!("{title}, {}.", times(count))));
    let told = of(&|note| note.feedback.is_some()).len();
    if told > 0 {
        text.push(format!("You gave feedback {}.", times(told as u32)));
    }
    let outside: u32 = of(&|note| note.kind == Kind::Outside).iter().map(|(_, count)| count).sum();
    if outside > 0 {
        text.push(format!("Something outside Loudio, such as the internet or a full disk, was in the way {}.", times(outside)));
    }

    let uses = [("dictation", "dictation", "dictations"), ("notes", "note of a call", "notes of calls"), ("chat", "answer in Chat", "answers in Chat"), ("code", "answer in Code", "answers in Code")]
        .into_iter()
        .filter_map(|(feature, one, more)| Some(many(*counts.worked.get(feature)? as usize, one, more)))
        .collect::<Vec<_>>()
        .join(" · ");
    Report { day: day.into(), text: text.join(" "), uses, notes: seen.iter().map(|(note, _)| note.id.clone()).collect() }
}

/// Today first, then the earlier days on which there was something to tell.
pub fn reports(book: &Book, today: &str) -> Vec<Report> {
    let mut reports = vec![write(today, book.days.get(today).unwrap_or(&Day::default()), book)];
    reports.extend(book.days.iter().rev().filter(|(day, counts)| day.as_str() < today && !counts.seen.is_empty()).map(|(day, counts)| write(day, counts, book)));
    reports
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Works,
    /// Fails in one of ten uses or more.
    Weak,
    Broken,
    /// Not on this system yet.
    Missing,
    Untried,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Working {
    pub part: &'static str,
    pub name: &'static str,
    pub state: State,
    pub worked: u32,
    pub failed: u32,
}

fn state(worked: u32, failed: u32) -> State {
    match (worked, failed) {
        (0, 0) => State::Untried,
        // One failure is too little to call it broken.
        (0, 2..) => State::Broken,
        _ if failed * 10 >= worked + failed => State::Weak,
        _ => State::Works,
    }
}

/// How each feature does in this version, on this computer.
pub fn workings(book: &Book, version: &str) -> Vec<Working> {
    FEATURES
        .iter()
        .map(|feature| {
            let worked = book.worked.get(feature.id).and_then(|by| by.get(version)).map_or(0, |uses| uses.times);
            let failed = book.failed.get(feature.id).and_then(|by| by.get(version)).copied().unwrap_or_default();
            let state = if features::is_missing_here(feature) { State::Missing } else { state(worked, failed) };
            Working { part: feature.part, name: feature.name, state, worked, failed }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hindsight::book::{day_of, Feedback, Matter, Sight};

    fn seen(feature: &str, code: &str, title: &str, kind: Kind) -> Sight {
        let mut matter = Matter::new(features::get(feature), code, title);
        matter.kind = kind;
        Sight::Seen(matter)
    }

    #[test]
    fn a_day_is_told_from_its_counts() {
        let mut book = Book::default();
        let today = day_of(1_000);
        assert_eq!(reports(&book, &today)[0].text, "Loudio saw nothing fail.");
        let mut chats = Book::default();
        for at in [1, 2] {
            let Sight::Seen(mut matter) = seen("chat", crate::hindsight::PROBLEM, "A problem was told in a chat", Kind::ToSort) else { unreachable!() };
            (matter.chat, matter.said_at) = (Some("c1".into()), Some(at));
            chats.take(Sight::Seen(matter), "1", 1_000);
        }
        assert_eq!(chats.notes.len(), 2);
        assert_eq!(reports(&chats, &today)[0].text, "Loudio saw nothing fail. A problem was told in a chat, twice.");
        for _ in 0..3 {
            book.take(seen("updates", "updates.failed", "Loudio could not update itself", Kind::Problem), "1", 1_000);
        }
        book.take(seen("dictation", "voice.not-typed", "The words could not be typed into the app", Kind::Problem), "1", 1_000);
        book.take(seen("chat", "asked.email", "Chat was asked to send an e-mail", Kind::Missing), "1", 1_000);
        book.take(seen("updates", "updates.failed", "Loudio could not update itself", Kind::Outside), "1", 1_000);
        book.take(Sight::Worked("dictation"), "1", 1_000);
        book.tell(Feedback { words: "Private words".into(), pictures: Vec::new() }, false, "1", 1_000);
        let report = &reports(&book, &today)[0];
        assert_eq!(
            report.text,
            "2 things went wrong. The most often: Loudio could not update itself, 3 times. Chat was asked to send an e-mail, once. Loudio cannot do that yet. \
             You gave feedback once. Something outside Loudio, such as the internet or a full disk, was in the way once."
        );
        assert_eq!((report.uses.as_str(), report.notes.len()), ("1 dictation", 5));
    }

    #[test]
    fn earlier_days_are_there_when_something_happened() {
        const DAY: u64 = 24 * 60 * 60 * 1_000;
        let mut book = Book::default();
        book.take(seen("updates", "updates.failed", "Loudio could not update itself", Kind::Problem), "1", DAY);
        book.take(Sight::Worked("dictation"), "1", 3 * DAY);
        let days: Vec<_> = reports(&book, &day_of(5 * DAY)).into_iter().map(|report| report.day).collect();
        assert_eq!(days, [day_of(5 * DAY), day_of(DAY)]);
    }

    #[test]
    fn a_feature_is_judged_by_its_uses_in_this_version() {
        assert_eq!([state(0, 0), state(0, 1), state(0, 2), state(9, 1), state(10, 1), state(5, 0)], [State::Untried, State::Weak, State::Broken, State::Weak, State::Works, State::Works]);
        let mut book = Book::default();
        book.take(Sight::Worked("dictation"), "1", 1);
        let of = |version: &str| workings(&book, version).into_iter().find(|working| working.name == "Dictation").unwrap().state;
        assert_eq!((of("1"), of("2")), (State::Works, State::Untried));
    }

    #[test]
    fn what_was_asked_for_is_a_wish() {
        let mut book = Book::default();
        book.take(seen("chat", "asked.email", "", Kind::Missing), "1", 1);
        book.take(seen("chat", crate::hindsight::CANNOT, "", Kind::ToSort), "1", 1);
        book.take(seen("chat", crate::hindsight::PROBLEM, "", Kind::ToSort), "1", 1);
        assert_eq!(book.notes.iter().map(is_wish).collect::<Vec<_>>(), [true, true, false]);
    }
}
