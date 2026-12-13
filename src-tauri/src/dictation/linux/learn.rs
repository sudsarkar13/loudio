//! Learns from corrections, as on macOS: after a dictation is typed, a word the
//! person fixes in it goes into the Dictionary.
//!
//! Only the field the dictation went into is read, through the Bar's extension,
//! for a short while after it was typed. Password fields are never read. To find
//! the dictation again, and to fix the same word in it from the Bar, a few words
//! on either side are held in memory for two minutes, and never saved.

use std::{
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use tauri::AppHandle;

use super::{
    super::fixes::{describe, enabled, leftovers, mostly_kept, remember, seen_before},
    bar, show,
};

/// How long after typing a correction is still looked for.
const WATCH_FOR: Duration = Duration::from_secs(90);
const POLL: Duration = Duration::from_secs(1);
/// An edit counts once it has stayed the same this many polls.
const SETTLED_POLLS: u32 = 3;
/// How long after a fix its leftovers can still be fixed from the Bar.
const FIX_FOR: Duration = Duration::from_secs(120);
/// A busy app takes a moment to show what was pasted.
const PASTE_SEEN_WITHIN: Duration = Duration::from_secs(4);
/// Characters held on either side of the dictation.
const EDGE: usize = 40;

/// What is just before and just after the dictation, and where it was: the same
/// words can be in the field more than once.
#[derive(Clone)]
struct Edges {
    before: String,
    after: String,
    start: usize,
    length: usize,
}

impl Edges {
    /// Around `length` bytes of `text`, from `start`.
    fn at(text: &str, start: usize, length: usize) -> Self {
        let before: Vec<char> = text[..start].chars().collect();
        Self {
            before: before[before.len().saturating_sub(EDGE)..].iter().collect(),
            after: text[start + length..].chars().take(EDGE).collect(),
            start,
            length,
        }
    }

    /// Where `typed` will be once pasted into `field`. Some apps say nothing of
    /// a paste until the person clicks or types, which is already the fix.
    fn pasting(field: &bar::Field, typed: &str) -> Self {
        let text = [field.before.as_str(), typed, &field.after].concat();
        let start = field.before.len() + typed.len() - typed.trim_start().len();
        Self::at(&text, start, typed.trim().len())
    }

    /// Where `typed` is in `text`: the latest copy is the one just typed.
    fn around(text: &str, typed: &str) -> Option<Self> {
        text.rfind(typed).map(|start| Self::at(text, start, typed.len()))
    }

    /// The dictation as it is in `text` now, and where it starts; `None` when
    /// the text around it was changed, or this is another field.
    fn find<'a>(&self, text: &'a str) -> Option<(usize, &'a str)> {
        let nearest = |text: &str, edge: &str, to: usize| {
            text.char_indices()
                .map(|(at, _)| at)
                .filter(|&at| text[at..].starts_with(edge))
                .min_by_key(|at| at.abs_diff(to))
        };
        let start = if self.before.is_empty() {
            0
        } else {
            nearest(text, &self.before, self.start - self.before.len())? + self.before.len()
        };
        let rest = &text[start..];
        let end = if self.after.is_empty() { rest.len() } else { nearest(rest, &self.after, self.length)? };
        Some((start, &rest[..end]))
    }
}

/// Where the last learned fix was made.
#[derive(Clone)]
struct FixContext {
    edges: Edges,
    heard: String,
    intended: String,
    at: Instant,
}

static FIX_CONTEXT: Mutex<Option<FixContext>> = Mutex::new(None);
/// Text Loudio itself put into the field, which is not a fix to learn.
static TYPED_BY_US: Mutex<Option<String>> = Mutex::new(None);

/// The latest dictation: its number, and the field as it was before it.
static LATEST: Mutex<(u64, String)> = Mutex::new((0, String::new()));
/// The last fix learned, and when.
static LAST_LEARNED: Mutex<Option<(String, String, Instant)>> = Mutex::new(None);

/// Whether `learned` is new. Two dictations in one field are both watched, and
/// a fix in either is seen twice.
fn first_to_see(heard: &str, intended: &str) -> bool {
    let Ok(mut last) = LAST_LEARNED.lock() else {
        return true;
    };
    let seen = last.as_ref().is_some_and(|(last_heard, last_intended, at)| {
        last_heard == heard && last_intended == intended && at.elapsed() < POLL * (SETTLED_POLLS + 2)
    });
    if !seen {
        *last = Some((heard.to_string(), intended.to_string(), Instant::now()));
    }
    !seen
}

/// Fixes every other copy of the last mistake in the dictation. Returns what
/// the Bar says.
pub fn fix_leftovers() -> Result<String, String> {
    const SELECT: &str = "Select the text and say \u{201c}fix spelling\u{201d}.";
    let context = FIX_CONTEXT
        .lock()
        .ok()
        .and_then(|context| context.clone())
        .filter(|context| context.at.elapsed() < FIX_FOR)
        .ok_or(SELECT)?;
    let field = bar::field().ok_or(SELECT)?;
    let text = field.text();
    let (start, region) = context.edges.find(&text).ok_or(SELECT)?;
    let (fixed, fixes) = leftovers(region, &context.heard, &context.intended);
    if fixes.is_empty() {
        return Ok("Nothing left to fix".into());
    }
    if let Ok(mut typed) = TYPED_BY_US.lock() {
        *typed = Some(fixed.clone());
    }
    let start = text[..start].chars().count();
    if bar::replace(start, region, &fixed) {
        Ok(describe(&fixes))
    } else {
        Err(SELECT.into())
    }
}

/// Watches the field `typed` was just typed into, on its own thread. `field` is
/// how it was before. Not one of Loudio's own: a note learns from its lines
/// when they are saved.
pub fn watch(app: &AppHandle, typed: &str, field: Option<bar::Field>) {
    if crate::dictation::own_field::now().is_some() {
        return;
    }
    let app = app.clone();
    let expected = field.as_ref().map(|field| Edges::pasting(field, typed));
    let mut latest = 0;
    if let Ok(mut now) = LATEST.lock() {
        *now = (now.0 + 1, field.map(|field| field.text()).unwrap_or_default());
        latest = now.0;
    }
    let typed = typed.trim().to_string();
    if typed.split_whitespace().count() < 2 {
        return;
    }
    thread::spawn(move || {
        if !enabled(&app) {
            return;
        }
        let started = Instant::now();
        let edges = loop {
            thread::sleep(Duration::from_millis(400));
            if let Some(edges) = bar::field().and_then(|field| Edges::around(&field.text(), &typed)) {
                break edges;
            }
            if started.elapsed() > PASTE_SEEN_WITHIN {
                let Some(expected) = expected else {
                    super::log(&app, "info", "No corrections to learn here: this app does not show its text".into());
                    return;
                };
                break expected;
            }
        };
        // The dictation, or most of it, has been seen in the field.
        let mut seen = false;

        let mut learned_from = typed.clone();
        let mut last_seen = typed.clone();
        let mut unchanged = 0u32;
        // The Bar's "Learning your fix…", while it shows.
        let mut learning: Option<u64> = None;
        let stop_learning = |learning: &mut Option<u64>| {
            if let Some(generation) = learning.take() {
                if bar::is_current(generation) {
                    show("idle", false, None);
                }
            }
        };

        while started.elapsed() < WATCH_FOR {
            thread::sleep(POLL);
            // Dictated again. If this one was no longer there, what is in the
            // field now has nothing to do with it.
            let newer = LATEST.lock().ok().filter(|now| now.0 != latest).map(|now| now.clone());
            if let Some((number, field)) = newer {
                if !field.contains(last_seen.trim()) {
                    break;
                }
                latest = number;
            }
            // Another window or field is in use: the person may come back.
            let Some(field) = bar::field() else {
                continue;
            };
            let text = field.text();
            let Some((_, region)) = edges.find(&text) else {
                continue;
            };
            seen |= mostly_kept(&typed, region);
            if !seen {
                continue;
            }
            // The field emptied: the text was sent (Enter in a chat) or
            // cleared, not corrected. Nothing to learn.
            if region.trim().is_empty() {
                break;
            }
            if region != last_seen {
                last_seen = region.to_string();
                unchanged = 0;
                // Fixed from the Bar: the new starting point, not a fix.
                let ours = TYPED_BY_US
                    .lock()
                    .is_ok_and(|mut typed| typed.as_deref() == Some(region) && typed.take().is_some());
                if ours {
                    learned_from = region.to_string();
                    continue;
                }
                // Words of the dictation being changed, not more typed after
                // it, nor most of it deleted.
                let fixing = region != learned_from
                    && !region.starts_with(learned_from.trim_end())
                    && mostly_kept(&learned_from, region);
                if fixing && learning.is_none() && bar::at_rest() {
                    learning = Some(show("learning", false, Some("Learning your fix…".into())));
                }
                continue;
            }
            unchanged += 1;
            if unchanged != SETTLED_POLLS {
                continue;
            }
            // Undone, never changed, or a field that only looks like this one.
            if region == learned_from || !mostly_kept(&learned_from, region) {
                stop_learning(&mut learning);
                continue;
            }

            let learned: Vec<_> = crate::vocabulary::correction_candidates(&learned_from, region)
                .iter()
                .filter_map(crate::vocabulary::tidy_correction)
                .filter(crate::vocabulary::learnable)
                .filter(|fix| first_to_see(&fix.heard, &fix.intended))
                .collect();
            // Read before saving: whether this fix confirms an earlier one.
            let confirms = learned.first().is_some_and(|first| seen_before(&app, first));
            for candidate in &learned {
                remember(&app, candidate);
            }
            // A dictation started meanwhile keeps the Bar.
            let bar_free = learning.map_or(true, bar::is_current);
            stop_learning(&mut learning);
            // A rewording, not a misheard word, leaves nothing to say.
            if let Some(first) = learned.first().filter(|_| bar_free) {
                if let Ok(mut context) = FIX_CONTEXT.lock() {
                    *context = Some(FixContext {
                        edges: edges.clone(),
                        heard: first.heard.clone(),
                        intended: first.intended.clone(),
                        at: Instant::now(),
                    });
                }
                bar::show_learned(bar::LearnedCard {
                    heard: first.heard.clone(),
                    intended: first.intended.clone(),
                    noted: crate::vocabulary::needs_second_fix(first) && !confirms,
                    text: region.to_string(),
                    leftovers: leftovers(region, &first.heard, &first.intended).1,
                });
            }
            learned_from = region.to_string();
        }
        stop_learning(&mut learning);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dictation_is_found_again_after_a_fix() {
        let before = "Hi Asha.\nShip the Towery build today. Thanks";
        let edges = Edges::around(before, "Ship the Towery build today.").unwrap();
        let fixed = "Hi Asha.\nShip the Tauri build today. Thanks";
        assert_eq!(edges.find(fixed), Some((9, "Ship the Tauri build today.")));

        // Alone in its field, it is everything there.
        let edges = Edges::around("Ship it today.", "Ship it today.").unwrap();
        assert_eq!(edges.find("Ship that today."), Some((0, "Ship that today.")));
        assert_eq!(edges.find(""), Some((0, "")));
    }

    #[test]
    fn another_field_or_changed_surroundings_are_not_it() {
        let edges = Edges::around("Dear Ravi, ship it today. Regards", "ship it today.").unwrap();
        assert_eq!(edges.find("Something else"), None);
        assert_eq!(edges.find("Dear Ravi, ship it today."), None);
        assert!(Edges::around("nothing here", "ship it today.").is_none());
    }

    #[test]
    fn it_is_found_though_the_paste_was_never_seen() {
        let field = bar::Field { before: "Hi Asha,".into(), selected: "old".into(), after: " Thanks".into() };
        let edges = Edges::pasting(&field, " ship the Towery build.");
        assert_eq!(edges.find("Hi Asha, ship the Tauri build. Thanks"), Some((9, "ship the Tauri build.")));
        let empty = bar::Field { before: String::new(), selected: String::new(), after: String::new() };
        assert_eq!(Edges::pasting(&empty, "Ship it.").find("Ship that."), Some((0, "Ship that.")));
    }

    #[test]
    fn one_fix_is_learned_once() {
        assert!(first_to_see("Towery", "Tauri"));
        assert!(!first_to_see("Towery", "Tauri"));
        assert!(first_to_see("Laudio", "Loudio"));
    }

    #[test]
    fn words_that_are_there_twice_are_told_apart() {
        let text = "- call Asha. - ship the Towery build. - call Asha. - rest.";
        let edges = Edges::around(text, "ship the Towery build.").unwrap();
        let fixed = text.replace("Towery", "Tauri");
        assert_eq!(edges.find(&fixed).unwrap().1, "ship the Tauri build.");
    }

    #[test]
    fn the_edges_are_short_and_cut_between_characters() {
        let long = "नमस्ते ".repeat(30);
        let text = format!("{long}ship it today.{long}");
        let edges = Edges::around(&text, "ship it today.").unwrap();
        assert_eq!(edges.before.chars().count(), EDGE);
        assert_eq!(edges.after.chars().count(), EDGE);
        assert_eq!(edges.find(&text).unwrap().1, "ship it today.");
    }
}
