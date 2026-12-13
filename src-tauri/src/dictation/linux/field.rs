//! The field being dictated into. Some apps say nothing of their text
//! (LibreOffice, terminals), and GNOME's own do not say when a paste changed it.
//! So what was typed is remembered, and a dictation that starts before the
//! person does anything else carries on from it.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use super::bar::{self, Field};

/// Enough to tell how the sentence goes on, as the extension gives.
const BEFORE_CHARS: usize = 400;
/// An app that tells of a paste has done so by then.
const NOTICED_WITHIN: Duration = Duration::from_millis(500);

struct Typed {
    /// What the app said just before. The same again means it has not noticed.
    told: Option<Field>,
    /// The field with the last full stop taken off, if it was: GNOME's apps tell
    /// of that, and then not of the paste.
    erased: Option<Field>,
    field: Field,
    /// Whether the app has told of it.
    noticed: bool,
    /// The dictation, with those it was joined to.
    text: String,
}

impl Typed {
    /// Whether `told` is from before the paste.
    fn not_noticed(&self, told: &Option<Field>) -> bool {
        self.told == *told || (told.is_some() && self.erased == *told)
    }
}

static TYPED: Mutex<Option<Typed>> = Mutex::new(None);
static CARRIES_ON: AtomicBool = AtomicBool::new(false);

/// A dictation is starting: whether it carries on from the last one. Asked at
/// once, because the key that started it is all that may have been pressed.
pub fn starting() {
    let typed = TYPED.lock().is_ok_and(|typed| typed.is_some());
    CARRIES_ON.store(typed && bar::untouched(), Ordering::SeqCst);
}

/// Nothing came of this dictation; the next one may still carry on.
pub fn nothing_typed() {
    if CARRIES_ON.load(Ordering::SeqCst) {
        bar::typed();
    }
}

/// The field as it is now, before something is typed into it.
pub struct Now {
    told: Option<Field>,
    /// `None` if nothing is known of it.
    pub field: Option<Field>,
    /// The last dictation, if this one carries on from it.
    last: Option<String>,
    /// Whether this one goes on with its sentence.
    joined: bool,
}

pub fn now() -> Now {
    let told = bar::field();
    // Another window may have come to the front while this one was worked on.
    let carries_on = CARRIES_ON.load(Ordering::SeqCst) && bar::typed_here();
    let typed = TYPED.lock().ok();
    let typed = typed.as_ref().and_then(|typed| typed.as_ref());
    let field = current(&told, typed, carries_on);
    let last = typed.filter(|_| carries_on).map(|typed| typed.text.clone());
    Now { told, field, last, joined: false }
}

fn current(told: &Option<Field>, typed: Option<&Typed>, carries_on: bool) -> Option<Field> {
    let Some(typed) = typed else {
        return told.clone();
    };
    let before_typing = typed.not_noticed(told);
    if carries_on && before_typing {
        return Some(typed.field.clone());
    }
    // Something was done since, and GNOME's apps do not tell of Enter: what is
    // before the cursor is not known.
    let out_of_date = !typed.noticed && (before_typing || told.as_ref() == Some(&typed.field));
    if carries_on || !out_of_date {
        told.clone()
    } else {
        None
    }
}

impl Now {
    /// The end of the text before the cursor.
    pub fn before(&self) -> Option<&str> {
        let before = self.field.as_ref()?.before.as_str();
        let start = before.char_indices().rev().nth(BEFORE_CHARS - 1).map_or(0, |(at, _)| at);
        Some(&before[start..])
    }

    /// Takes off the last dictation's full stop if `text` goes on with its
    /// sentence. Returns how many characters have to go from the app too.
    pub fn join(&mut self, text: &str) -> usize {
        let (Some(last), Some(field)) = (&mut self.last, &mut self.field) else {
            return 0;
        };
        if !field.before.ends_with(last.as_str()) || !field.selected.is_empty() {
            return 0;
        }
        let Some(marks) = crate::vocabulary::marks_to_join(last, text) else {
            return 0;
        };
        let (bytes, count) = (marks.len(), marks.chars().count());
        last.truncate(last.len() - bytes);
        field.before.truncate(field.before.len() - bytes);
        self.joined = true;
        count
    }

    /// Remembers `text`, which was just typed into it. Returns it with the
    /// dictation it was joined to, and the field as it was before them, for an
    /// app that tells.
    pub fn typed(self, text: &str) -> (String, Option<Field>) {
        let whole = match self.last {
            Some(last) if self.joined => last + text,
            _ => text.to_string(),
        };
        let old = self.field.unwrap_or_default();
        let erased = self.joined.then(|| old.clone());
        let field = Field { before: old.before.clone() + text, selected: String::new(), after: old.after.clone() };
        let before = field.before[..field.before.len() - whole.len()].to_string();
        let told = self.told.as_ref().map(|_| Field { before, ..old });
        remember(Some(Typed { told: self.told, erased, field, noticed: false, text: whole.clone() }));
        bar::typed();
        thread::spawn(|| {
            thread::sleep(NOTICED_WITHIN);
            let told = bar::field();
            if let Some(typed) = TYPED.lock().ok().as_mut().and_then(|typed| typed.as_mut()) {
                typed.noticed = !typed.not_noticed(&told);
            }
        });
        (whole, told)
    }
}

/// Forgets what was typed, such as a password.
pub fn forget() {
    remember(None);
}

fn remember(typed: Option<Typed>) {
    CARRIES_ON.store(false, Ordering::SeqCst);
    if let Ok(mut slot) = TYPED.lock() {
        *slot = typed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(before: &str) -> Field {
        Field { before: before.into(), selected: String::new(), after: String::new() }
    }

    fn now(before: &str, last: &str) -> Now {
        Now { told: None, field: Some(field(before)), last: Some(last.into()), joined: false }
    }

    #[test]
    fn a_full_stop_goes_only_if_loudio_typed_it() {
        let mut carried_on = now("Hi. We ship on Monday.", "We ship on Monday.");
        assert_eq!(carried_on.join("Because the office is closed."), 1);
        assert_eq!(carried_on.before(), Some("Hi. We ship on Monday"));
        assert_eq!(carried_on.last.as_deref(), Some("We ship on Monday"));

        // Changed since, or a new sentence.
        assert_eq!(now("We ship on Friday.", "We ship on Monday.").join("Because it is ready."), 0);
        assert_eq!(now("We ship on Monday.", "We ship on Monday.").join("The office is closed."), 0);
    }

    #[test]
    fn what_was_typed_stands_in_until_the_app_notices() {
        let typed = |told: Option<Field>, noticed| Typed {
            told,
            erased: Some(field("Hello")),
            field: field("Hello there."),
            noticed,
            text: String::new(),
        };
        // GNOME Text Editor still says what it said before the paste.
        let stale = Some(field(""));
        assert_eq!(current(&stale, Some(&typed(stale.clone(), false)), true), Some(field("Hello there.")));
        // It does say when the full stop was taken off, and then nothing again.
        assert_eq!(current(&Some(field("Hello")), Some(&typed(stale.clone(), false)), true), Some(field("Hello there.")));
        // A terminal says nothing, before or after.
        assert_eq!(current(&None, Some(&typed(None, false)), true), Some(field("Hello there.")));
        // Chrome noticed, and may have changed the text on the way.
        let noticed = Some(field("Hello there. "));
        assert_eq!(current(&noticed, Some(&typed(stale.clone(), true)), true), noticed);

        // Once something else was done, what is out of date is not used.
        assert_eq!(current(&stale, Some(&typed(stale.clone(), false)), false), None);
        assert_eq!(current(&None, Some(&typed(None, false)), false), None);
        // After Enter, Text Editor tells the text as it was before Enter.
        let before_enter = Some(field("Hello there."));
        assert_eq!(current(&before_enter, Some(&typed(stale.clone(), false)), false), None);
        assert_eq!(current(&before_enter, Some(&typed(stale.clone(), true)), false), before_enter);
        // Chrome again, with the dictation undone.
        assert_eq!(current(&stale, Some(&typed(stale.clone(), true)), false), stale);
    }

    #[test]
    fn only_the_end_of_a_long_text_is_looked_at() {
        let long = "é".repeat(BEFORE_CHARS + 5);
        let before = |text: &str| now(text, "").before().map(|text| text.chars().count());
        assert_eq!(before(&long), Some(BEFORE_CHARS));
        assert_eq!(before("Hi"), Some(2));
        assert_eq!(before(""), Some(0));
    }
}
