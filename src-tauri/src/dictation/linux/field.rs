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
    field: Field,
    /// Whether the app has told of it.
    noticed: bool,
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
}

pub fn now() -> Now {
    let told = bar::field();
    let typed = TYPED.lock().ok();
    let typed = typed.as_ref().and_then(|typed| typed.as_ref());
    let field = current(&told, typed, CARRIES_ON.load(Ordering::SeqCst));
    Now { told, field }
}

fn current(told: &Option<Field>, typed: Option<&Typed>, carries_on: bool) -> Option<Field> {
    let Some(typed) = typed else {
        return told.clone();
    };
    let before_typing = typed.told == *told;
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

    /// The field as its app told it, for an app that tells.
    pub fn told(self) -> Option<Field> {
        self.told.and(self.field)
    }

    /// Remembers `text`, which was just typed into it.
    pub fn typed(&self, text: &str) {
        let (before, after) = match &self.field {
            Some(field) => (field.before.as_str(), field.after.clone()),
            None => ("", String::new()),
        };
        let field = Field { before: format!("{before}{text}"), selected: String::new(), after };
        remember(Some(Typed { told: self.told.clone(), field, noticed: false }));
        bar::typed();
        thread::spawn(|| {
            thread::sleep(NOTICED_WITHIN);
            let told = bar::field();
            if let Some(typed) = TYPED.lock().ok().as_mut().and_then(|typed| typed.as_mut()) {
                typed.noticed = typed.told != told;
            }
        });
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

    #[test]
    fn what_was_typed_stands_in_until_the_app_notices() {
        let typed = |told: Option<Field>, noticed| Typed { told, field: field("Hello there."), noticed };
        // GNOME Text Editor still says what it said before the paste.
        let stale = Some(field(""));
        assert_eq!(current(&stale, Some(&typed(stale.clone(), false)), true), Some(field("Hello there.")));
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
        let before = |text: &str| Now { told: None, field: Some(field(text)) }.before().map(|text| text.chars().count());
        assert_eq!(before(&long), Some(BEFORE_CHARS));
        assert_eq!(before("Hi"), Some(2));
        assert_eq!(before(""), Some(0));
    }
}
