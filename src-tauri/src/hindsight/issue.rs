//! What could be told on GitHub, made from the notes by code. The person changes
//! it, or has it worded by the model (`write`), and nothing is posted without
//! their OK.

use serde::Serialize;

use super::{
    book::{Issue, IssueState, Kind, Note},
    features,
    report::{is_wish, times},
};

/// A failure seen once can be chance.
const ENOUGH: u32 = 2;
/// These lose work, so once is enough.
const AT_ONCE: &[&str] = &["app.closed", "app.panic"];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prepared {
    /// Of its note.
    id: String,
    /// Of `features`; empty for the person's own words.
    feature: String,
    #[serde(flatten)]
    issue: Issue,
    is_wish: bool,
    last_ms: u64,
}

/// Whether Loudio offers it by itself. Any other note can be made one by hand.
fn is_ready(note: &Note) -> bool {
    match note.kind {
        _ if note.feedback.is_some() => true,
        Kind::Problem => note.times >= ENOUGH || AT_ONCE.contains(&note.code.as_str()),
        Kind::HardToFind => note.times >= ENOUGH,
        Kind::Missing | Kind::Wish => true,
        // Nothing Loudio can mend, known already, or only the chat says what it is.
        Kind::Outside | Kind::Known | Kind::ToSort => false,
    }
}

/// `None` if it was dropped, or is not ready.
pub fn prepared(note: &Note) -> Option<Prepared> {
    let issue = match &note.issue {
        Some(issue) if issue.state == IssueState::Dropped => return None,
        Some(issue) => issue.clone(),
        None if is_ready(note) => draft(note),
        None => return None,
    };
    Some(Prepared { id: note.id.clone(), feature: note.feature.clone(), issue, is_wish: is_wish(note), last_ms: note.last_ms })
}

pub fn draft(note: &Note) -> Issue {
    let feature = (!note.feature.is_empty()).then(|| features::get(&note.feature));
    let title = match feature {
        // What was asked for says itself where: "Chat was asked to …".
        Some(feature) if note.kind == Kind::Problem => format!("{}: {}", feature.name, note.title),
        _ => note.title.clone(),
    };
    let mut facts = Vec::new();
    if let Some(feature) = feature {
        facts.push(format!("Part: {}", if feature.part == feature.name { feature.name.into() } else { format!("{}, {}", feature.part, feature.name) }));
    }
    if !note.detail.is_empty() {
        facts.push(format!("{}: {}", if note.kind == Kind::HardToFind { "Where it is" } else { "Why, or with what" }, note.detail));
    }
    if let Some(last) = &note.last_time {
        facts.push(format!("The last time: {last}"));
    }
    if note.feedback.is_none() {
        let (first, last) = (date(note.first_ms), date(note.last_ms));
        let often = times(note.times);
        facts.push(if first == last { format!("How often: {often}, on {last}") } else { format!("How often: {often}, from {first} to {last}") });
    }
    if note.kind == Kind::Problem && note.worked_since > 0 {
        facts.push(format!("Since then: it worked {}", times(note.worked_since)));
    }
    let system = match note.system.as_str() {
        "macos" => "macOS",
        "linux" => "Linux",
        "windows" => "Windows",
        other => other,
    };
    facts.push(format!("Seen on: {system}, Loudio {}", note.versions.join(", ")));
    // Feedback has none that says anything.
    if note.feedback.is_none() {
        facts.push(format!("Code: `{}`", note.code));
    }

    let mut text = Vec::new();
    match &note.feedback {
        Some(feedback) if !feedback.words.is_empty() => text.push(feedback.words.clone()),
        Some(_) => {}
        None => text.push(format!("{}.", note.title)),
    }
    text.push(facts.iter().map(|fact| format!("- {fact}")).collect::<Vec<_>>().join("\n"));
    text.push(if note.feedback.is_some() { "Told in Loudio, on its Hindsight page." } else { "Noticed by Loudio itself." }.into());
    Issue { title, text: text.join("\n\n"), pictures: note.pictures().into_iter().cloned().collect(), state: IssueState::Draft, mark: None, posted: None, sent: Vec::new(), begun: false }
}

fn date(ms: u64) -> String {
    chrono::DateTime::from_timestamp_millis(ms as i64).map(|at| at.with_timezone(&chrono::Local).format("%-d %B %Y").to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hindsight::book::{Book, Feedback, Matter, Sight};

    fn seen(count: u32, kind: Kind, code: &str) -> Note {
        let mut book = Book::default();
        for _ in 0..count {
            let mut matter = Matter::new(features::get("dictation"), code, "The words could not be typed into the app");
            matter.kind = kind;
            matter.detail = "No field".into();
            book.take(Sight::Seen(matter), "1.1.0", 1_798_000_000_000);
        }
        book.notes.remove(0)
    }

    #[test]
    fn only_what_loudio_can_mend_and_saw_twice_is_offered() {
        for (count, kind, code, is_offered) in [
            (1, Kind::Problem, "voice.not-typed", false),
            (2, Kind::Problem, "voice.not-typed", true),
            (1, Kind::Problem, "app.closed", true),
            (1, Kind::Missing, "asked.email", true),
            (1, Kind::HardToFind, "asked.file", false),
            (9, Kind::Outside, "voice.not-typed", false),
            (9, Kind::Known, "voice.not-typed", false),
            (9, Kind::ToSort, "said.problem", false),
        ] {
            assert_eq!(prepared(&seen(count, kind, code)).is_some(), is_offered, "{count} {kind:?} {code}");
        }
    }

    #[test]
    fn it_says_what_was_counted_until_the_person_changes_it() {
        let mut note = seen(3, Kind::Problem, "voice.not-typed");
        note.shot = Some("a.jpg".into());
        let made = prepared(&note).unwrap();
        assert_eq!(made.issue.title, "Dictation: The words could not be typed into the app");
        for part in ["Part: Voice, Dictation", "Why, or with what: No field", "3 times, on ", "`voice.not-typed`", "Loudio 1.1.0", "Noticed by Loudio itself."] {
            assert!(made.issue.text.contains(part), "{part} in {}", made.issue.text);
        }
        assert_eq!(made.issue.pictures, ["a.jpg"]);

        note.issue = Some(Issue { title: "Mine".into(), text: "Words".into(), pictures: vec![], state: IssueState::Approved, mark: None, posted: None, sent: Vec::new(), begun: false });
        let kept = prepared(&note).unwrap();
        assert_eq!((kept.issue.title.as_str(), kept.issue.state), ("Mine", IssueState::Approved));
        note.issue.as_mut().unwrap().state = IssueState::Dropped;
        assert!(prepared(&note).is_none());
    }

    #[test]
    fn feedback_keeps_its_own_words() {
        let mut book = Book::default();
        book.tell(Feedback { words: "A darker page\nplease".into(), pictures: vec!["b.jpg".into()] }, true, "1.1.0", 1_798_000_000_000);
        let made = prepared(&book.notes[0]).unwrap();
        assert!(made.is_wish);
        assert_eq!(made.issue.title, "A darker page");
        assert!(made.issue.text.starts_with("A darker page\nplease\n\n- Seen on:"), "{}", made.issue.text);
        assert_eq!(made.issue.pictures, ["b.jpg"]);
    }
}
