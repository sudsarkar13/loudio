//! Typing a dictation where the cursor is, by pasting it: shared by macOS and
//! Windows. The keys themselves are pressed in each system's own file.

use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use anyhow::Result;
#[cfg(target_os = "macos")]
use arboard::SetExtApple;
#[cfg(windows)]
use arboard::SetExtWindows;

use super::system;

/// A dictation started later than this is not joined to the last one.
const JOIN_WITHIN: Duration = Duration::from_secs(3 * 60);

#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    /// The text went into the focused app.
    Pasted,
    /// It could not be typed, so it is on the clipboard for the person to paste.
    CopiedOnly(String),
}

/// The last dictation as it was typed, with those it was joined to. Kept in
/// memory only, and never one typed into a password field.
static LAST_TYPED: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Types `text` where the cursor is, by pasting. Returns it as it was typed,
/// with the dictation it was joined to.
///
/// The text shows in clipboard history like anything copied, except into a
/// password field. The previous clipboard text is put back once the dictation
/// is seen in the field, and only if the clipboard still holds it. Only text is preserved: an image or file
/// on the clipboard is replaced, and the dictation stays there.
pub fn paste(text: &str, names: &[String]) -> Result<(Typed, String)> {
    let last = LAST_TYPED.lock().ok().and_then(|mut last| last.take());
    let Some(around) = super::learn::text_around_cursor() else {
        return Ok((paste_as_is(text)?, text.to_string()));
    };
    let last = last
        .filter(|(_, at)| at.elapsed() < JOIN_WITHIN && !around.selecting)
        .map(|(last, _)| last)
        .unwrap_or_default();
    let marks = marks_to_take_off(&last, &around.before, text).unwrap_or_default();
    let before = &around.before[..around.before.len() - marks.len()];

    // Continue the text already in the field: a space after a word, a small
    // letter in the middle of a sentence, no full stop before more words.
    let text = crate::vocabulary::fit_to_context(text, before, &around.after, names);
    let typed = if marks.is_empty() {
        text.clone()
    } else {
        super::learn::joining();
        format!("{}{text}", &last[..last.len() - marks.len()])
    };
    let outcome = paste_over(&text, marks.chars().count())?;
    if outcome == Typed::Pasted {
        if let Ok(mut slot) = LAST_TYPED.lock() {
            *slot = Some((typed.clone(), Instant::now()));
        }
    }
    Ok((outcome, typed))
}

/// The marks to take off before `text`, when it goes on with the sentence of the
/// `last` dictation and that is still what is before the cursor. The field is
/// read only so far back, so `before` can also be just the end of it.
fn marks_to_take_off<'a>(last: &'a str, before: &str, text: &str) -> Option<&'a str> {
    let still_there = before.ends_with(last) || last.ends_with(before);
    crate::vocabulary::marks_to_join(last, text).filter(|marks| still_there && before.ends_with(marks))
}

/// The selected text, for apps that do not expose it to accessibility: copied
/// with ⌘C or Ctrl+C, then the clipboard is put back. `None` when nothing is selected.
pub fn copy_selection() -> Option<String> {
    if super::learn::in_password_field() {
        return None;
    }
    if system::typing_blocked().is_some() {
        return None;
    }
    let mut clipboard = arboard::Clipboard::new().ok()?;
    let previous = clipboard.get_text().ok();
    // A marker shows whether it copied anything: with nothing selected, most
    // apps leave the clipboard alone.
    let marker = format!("loudio-selection-{}", uuid::Uuid::new_v4());
    clipboard.set().exclude_from_history().text(marker.clone()).ok()?;
    system::press_copy().ok()?;
    let mut copied = None;
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(40));
        match clipboard.get_text() {
            Ok(current) if current != marker => {
                copied = Some(current);
                break;
            }
            _ => {}
        }
    }
    match previous {
        Some(previous) => {
            let _ = clipboard.set().exclude_from_history().text(previous);
        }
        None => {
            let _ = clipboard.clear();
        }
    }
    copied.filter(|text| !text.trim().is_empty())
}

/// Types `text` exactly as given, by pasting.
pub fn paste_as_is(text: &str) -> Result<Typed> {
    paste_over(text, 0)
}

/// Types `text` in place of the `erase` characters before the cursor.
fn paste_over(text: &str, erase: usize) -> Result<Typed> {
    let mut clipboard = arboard::Clipboard::new()?;
    let previous = clipboard.get_text().ok();
    // Dictations show in clipboard history like anything copied, so they can
    // be found again there; not into a password field, which stays private.
    if super::learn::in_password_field() {
        clipboard.set().exclude_from_history().text(text.to_string())?;
    } else {
        clipboard.set_text(text.to_string())?;
    }

    if let Some(reason) = system::typing_blocked() {
        return Ok(Typed::CopiedOnly(reason.into()));
    }

    thread::sleep(Duration::from_millis(40));
    system::press_paste(erase)?;

    // The app reads the clipboard when it gets to the paste, which a busy app
    // does late. Putting the old clipboard back before then makes it paste
    // the old text instead of the dictation. So it goes back only once the
    // dictation can be seen in the field; if that cannot be told, the
    // dictation stays on the clipboard rather than risk a wrong paste.
    // Waited for off this thread, so the Bar can say "done" at once.
    if let Some(previous) = previous {
        let text = text.to_string();
        thread::spawn(move || {
            if pasted_into_field(&text) {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    // Not if something newer is on the clipboard now.
                    if clipboard.get_text().is_ok_and(|current| current == text) {
                        let _ = clipboard.set_text(previous);
                    }
                }
            }
        });
    }
    Ok(Typed::Pasted)
}

/// Waits up to three seconds to see `text` end the text before the cursor.
fn pasted_into_field(text: &str) -> bool {
    const STEP: Duration = Duration::from_millis(100);
    const WAIT: Duration = Duration::from_secs(3);
    let started = std::time::Instant::now();
    thread::sleep(Duration::from_millis(150));
    while started.elapsed() < WAIT {
        if super::learn::text_around_cursor().is_some_and(|around| ends_with_text(&around.before, text)) {
            return true;
        }
        thread::sleep(STEP);
    }
    false
}

/// Whether `before` ends with `text`, comparing letters and digits only (the
/// app may change spacing or line endings), over the last 120 of them: the
/// field is read only so far back.
fn ends_with_text(before: &str, text: &str) -> bool {
    let letters = |s: &str| -> Vec<char> { s.chars().filter(|c| c.is_alphanumeric()).collect() };
    let (before, text) = (letters(before), letters(text));
    if text.is_empty() {
        return false;
    }
    let tail = &text[text.len().saturating_sub(120)..];
    before.ends_with(tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_stop_is_taken_off_only_after_the_last_dictation() {
        let (last, next) = ("We ship on Monday.", "Because the office is closed.");
        assert_eq!(marks_to_take_off(last, "Hi. We ship on Monday.", next), Some("."));
        // A long one, read only so far back.
        assert_eq!(marks_to_take_off(last, "on Monday.", next), Some("."));
        assert_eq!(marks_to_take_off(last, "We ship on Friday.", next), None);
        assert_eq!(marks_to_take_off(last, "We ship on Monday.\n", next), None);
        assert_eq!(marks_to_take_off(last, "", next), None);
        assert_eq!(marks_to_take_off("", "We ship on Monday.", next), None);
        assert_eq!(marks_to_take_off(last, "We ship on Monday.", "The office is closed."), None);
    }

    #[test]
    fn a_paste_is_seen_in_the_field() {
        assert!(ends_with_text("Hello there. Send it to me@work.ai", "Send it to me@work.ai"));
        assert!(ends_with_text("Line one\r\nShip the  Tauri build today.", " Ship the Tauri\nbuild today."));
        assert!(!ends_with_text("Hello there. Old clipboard text", "Send it to me@work.ai"));
        assert!(!ends_with_text("anything", "  "));
    }
}
