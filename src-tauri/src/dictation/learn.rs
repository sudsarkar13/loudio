//! Learns from corrections: after a dictation is typed, a word the person fixes
//! in it ("Laudio" to "Loudio") goes into the dictionary, so it comes out right
//! next time.
//!
//! Only the text field the dictation was typed into is read, for a short while
//! after it was typed, through what the system offers to screen readers.
//! Password fields are never read. Nothing read around the dictation is kept:
//! only a learned word pair, and the dictation as fixed for the Bar's card,
//! leave this module, and only when it looks like a mishearing
//! ([`crate::vocabulary::learnable`]), never a change of wording. To fix the
//! same word again in that text later, only the length and a fingerprint of
//! the text around it are kept, for two minutes.

use std::{
    hash::{Hash, Hasher},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use tauri::AppHandle;

use super::{
    bar,
    field::{self, Element},
    fixes::{describe, enabled, leftovers, mostly_kept, remember, seen_before},
    own_field, typing,
};

/// How long after typing a correction is still looked for.
const WATCH_FOR: Duration = Duration::from_secs(90);
const POLL: Duration = Duration::from_secs(1);
/// An edit counts once it has stayed the same this many polls.
const SETTLED_POLLS: u32 = 3;
/// How long after a fix its leftovers can still be fixed from the Bar.
const FIX_FOR: Duration = Duration::from_secs(120);

/// Text on either side of the cursor in the focused field.
pub struct AroundCursor {
    /// Up to `BEFORE_UNITS` of the text before the cursor.
    pub before: String,
    /// Up to `AFTER_UNITS` of the text after the cursor, or after the
    /// selection that the dictation will replace.
    pub after: String,
    pub selecting: bool,
}

/// How much is read, in UTF-16 units. Enough to see the sentence the cursor is
/// in and the names used in it; it is only held while the dictation is typed.
pub const BEFORE_UNITS: usize = 600;
pub const AFTER_UNITS: usize = 40;

/// The selected text in the focused field, if the app exposes it. Password
/// fields are never read.
pub fn selected_text() -> Option<String> {
    if let Some(own) = own_field::now() {
        return Some(own.selected).filter(|text| !text.trim().is_empty());
    }
    field::focused()
        .filter(|field| !field.is_secret())?
        .selected_text()
        .filter(|text| !text.trim().is_empty())
}

/// Whether the focused field is a password field.
pub fn in_password_field() -> bool {
    field::focused().is_some_and(|field| field.is_secret())
}

/// The text around the cursor in the focused text field, if it can be read.
/// Password fields are never read.
pub fn text_around_cursor() -> Option<AroundCursor> {
    if let Some(own) = own_field::now() {
        let long = own.before.chars().count().saturating_sub(BEFORE_UNITS);
        return Some(AroundCursor {
            before: own.before.chars().skip(long).collect(),
            after: own.after.chars().take(AFTER_UNITS).collect(),
            selecting: !own.selected.is_empty(),
        });
    }
    field::focused().filter(|field| !field.is_secret())?.around_cursor()
}

/// Where the last learned fix was made, to fix the same word again there
/// from the Bar: the text around the dictation as a length and fingerprint,
/// never the text itself.
#[derive(Clone)]
struct FixContext {
    prefix_units: usize,
    prefix_print: u64,
    suffix_units: usize,
    suffix_print: u64,
    heard: String,
    intended: String,
    at: Instant,
}

static FIX_CONTEXT: Mutex<Option<FixContext>> = Mutex::new(None);
/// Text this module typed into the field itself, which is not a fix to learn.
static TYPED_BY_US: Mutex<Option<String>> = Mutex::new(None);

/// How many dictations were joined to the one before.
static JOINED: AtomicU64 = AtomicU64::new(0);

/// A dictation is about to join the last one: losing its full stop is not a fix
/// to learn, and both are watched together from here on.
pub fn joining() {
    JOINED.fetch_add(1, Ordering::SeqCst);
}

fn fingerprint(units: &[u16]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    units.hash(&mut hasher);
    hasher.finish()
}

/// Fixes, in the field the last fix was made in, every other copy of that
/// mistake in the dictation: selects the dictation and types it again fixed,
/// so the app's Undo takes it back. Returns what the Bar says.
pub fn fix_leftovers() -> Result<String, String> {
    const SELECT: &str = "Select the text and say \u{201c}fix spelling\u{201d}.";
    let context = FIX_CONTEXT
        .lock()
        .ok()
        .and_then(|context| context.clone())
        .filter(|context| context.at.elapsed() < FIX_FOR)
        .ok_or_else(|| SELECT.to_string())?;
    let field: Element = field::focused()
        .filter(|field| !field.is_secret())
        .ok_or_else(|| SELECT.to_string())?;
    let now = field.text().ok_or_else(|| SELECT.to_string())?;
    let units: Vec<u16> = now.encode_utf16().collect();
    let end = units
        .len()
        .checked_sub(context.suffix_units)
        .filter(|&end| end >= context.prefix_units)
        .ok_or_else(|| SELECT.to_string())?;
    // Still the same field, with the same text around the dictation.
    if fingerprint(&units[..context.prefix_units]) != context.prefix_print
        || fingerprint(&units[end..]) != context.suffix_print
    {
        return Err(SELECT.into());
    }
    let region = String::from_utf16(&units[context.prefix_units..end]).map_err(|_| SELECT.to_string())?;
    let (fixed, fixes) = leftovers(&region, &context.heard, &context.intended);
    if fixes.is_empty() {
        return Ok("Nothing left to fix".into());
    }
    if !field.select(context.prefix_units, end - context.prefix_units) {
        return Err(SELECT.into());
    }
    thread::sleep(Duration::from_millis(80));
    // Typed only over exactly the dictation, never over anything else.
    if field.selected_text().as_deref() != Some(region.as_str()) {
        return Err(SELECT.into());
    }
    if let Ok(mut typed) = TYPED_BY_US.lock() {
        *typed = Some(fixed.clone());
    }
    match typing::paste_as_is(&fixed) {
        Ok(typing::Typed::Pasted) => Ok(describe(&fixes)),
        Ok(typing::Typed::CopiedOnly(reason)) => Err(reason),
        Err(error) => Err(format!("Could not type it: {error}")),
    }
}

/// Watches the field `typed` was just typed into, on its own thread. Not one of
/// Loudio's own: a note learns from its lines when they are saved.
pub fn watch(app: &AppHandle, typed: &str) {
    if own_field::now().is_some() {
        return;
    }
    let app = app.clone();
    let typed = typed.trim().to_string();
    if typed.split_whitespace().count() < 2 {
        return;
    }
    let joined = JOINED.load(Ordering::SeqCst);
    thread::spawn(move || {
        if !enabled(&app) {
            return;
        }
        // Let the paste land before reading the field.
        thread::sleep(Duration::from_millis(500));
        let Some(field) = field::focused().filter(|field| !field.is_secret()) else {
            return;
        };
        let Some(before) = field.text() else {
            return;
        };
        // The latest copy of the words is the one just typed.
        let Some(start) = before.rfind(&typed) else {
            return;
        };
        let prefix = before[..start].to_string();
        let suffix = before[start + typed.len()..].to_string();

        let mut learned_from = typed.clone();
        let mut last_seen = typed.clone();
        let mut unchanged = 0u32;
        let started = Instant::now();
        // The Bar's "Learning your fix…", while it shows.
        let mut learning: Option<u64> = None;
        let stop_learning = |app: &AppHandle, learning: &mut Option<u64>| {
            if let Some(generation) = learning.take() {
                if bar::is_current(generation) {
                    bar::hide(app);
                }
            }
        };

        while started.elapsed() < WATCH_FOR {
            thread::sleep(POLL);
            let Some(now) = field.text() else {
                stop_learning(&app, &mut learning);
                return;
            };
            if JOINED.load(Ordering::SeqCst) != joined {
                stop_learning(&app, &mut learning);
                return;
            }
            // Text around the dictation edited too: its words can no longer be
            // told apart reliably, so stop rather than guess.
            let Some(region) = now
                .strip_prefix(prefix.as_str())
                .and_then(|rest| rest.strip_suffix(suffix.as_str()))
            else {
                stop_learning(&app, &mut learning);
                return;
            };
            // The field emptied: the text was sent (Enter in a chat) or
            // cleared, not corrected. Nothing to learn.
            if region.trim().is_empty() {
                stop_learning(&app, &mut learning);
                return;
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
                if fixing && learning.is_none() {
                    learning = Some(bar::show(&app, "learning", false, Some("Learning your fix…".into())));
                }
                continue;
            }
            unchanged += 1;
            if unchanged != SETTLED_POLLS {
                continue;
            }
            if region == learned_from {
                // Undone, or never changed.
                stop_learning(&app, &mut learning);
                continue;
            }

            let learned: Vec<_> = crate::vocabulary::correction_candidates(&learned_from, region)
                .iter()
                .filter_map(crate::vocabulary::tidy_correction)
                .filter(crate::vocabulary::learnable)
                .collect();
            // Read before saving: whether this fix confirms an earlier one.
            let confirms = learned.first().is_some_and(|first| seen_before(&app, first));
            for candidate in &learned {
                remember(&app, candidate);
            }
            // A dictation started meanwhile keeps the Bar.
            let bar_free = learning.map_or(true, bar::is_current);
            match learned.first() {
                Some(first) if bar_free => {
                    let units: Vec<u16> = now.encode_utf16().collect();
                    let prefix_units = prefix.encode_utf16().count();
                    let suffix_units = suffix.encode_utf16().count();
                    if let Ok(mut context) = FIX_CONTEXT.lock() {
                        *context = Some(FixContext {
                            prefix_units,
                            prefix_print: fingerprint(&units[..prefix_units]),
                            suffix_units,
                            suffix_print: fingerprint(&units[units.len() - suffix_units..]),
                            heard: first.heard.clone(),
                            intended: first.intended.clone(),
                            at: Instant::now(),
                        });
                    }
                    bar::show_learned(
                        &app,
                        bar::LearnedCard {
                            heard: first.heard.clone(),
                            intended: first.intended.clone(),
                            noted: crate::vocabulary::needs_second_fix(first) && !confirms,
                            text: region.to_string(),
                            leftovers: leftovers(region, &first.heard, &first.intended).1,
                        },
                    );
                    learning = None;
                }
                // A rewording, not a misheard word: nothing to say.
                _ => stop_learning(&app, &mut learning),
            }
            learned_from = region.to_string();
        }
        stop_learning(&app, &mut learning);
    });
}
