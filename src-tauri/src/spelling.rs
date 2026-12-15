//! Fixing words Loudio has learned, in text that is already written: the
//! words a fix was saved for, and words spelled close to a Dictionary term.
//!
//! Only on request ("fix spelling" over a selection, or the Bar's button after
//! a fix), so the person sees what changed and can undo it in their app.

#[cfg(not(windows))]
use std::{collections::HashSet, sync::OnceLock};

use crate::{
    models::LearnedTerm,
    vocabulary::{edit_distance, replace_whole_words_counted, spelling_variants, term_status, with_sentence_case, TermStatus},
};

/// One kind of change made, for the Bar to report.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fix {
    pub from: String,
    pub to: String,
    pub count: usize,
}

/// Shortest word changed for being close to a term: shorter words are too
/// often a different word ("Mir", "Mr").
const MIN_CLOSE_LEN: usize = 4;

/// The system's English word list, lowercased: a word in it is a real word,
/// never "fixed" into a name. Empty where there is none, and then only exact
/// learned fixes are made.
#[cfg(not(windows))]
fn english_words() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        std::fs::read_to_string("/usr/share/dict/words")
            .map(|list| list.lines().map(|word| word.trim().to_lowercase()).collect())
            .unwrap_or_default()
    })
}

/// Whether `word` is an ordinary English word, by the system's list.
#[cfg(not(windows))]
pub fn is_english_word(word: &str) -> bool {
    english_words().contains(&word.to_lowercase())
}

/// Whether the system has a word list, so close matches are safe to make.
#[cfg(not(windows))]
pub fn can_match_close() -> bool {
    !english_words().is_empty()
}

/// Windows has no list to read, but a spell checker to ask.
#[cfg(windows)]
pub use windows_words::{can_match_close, is_english_word};

#[cfg(windows)]
mod windows_words {
    use windows::{
        core::HSTRING,
        Win32::{
            Foundation::S_OK,
            Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory},
            System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
        },
    };

    thread_local! {
        /// For American and British spelling, or whichever English Windows has.
        static CHECKERS: Vec<ISpellChecker> = checkers().unwrap_or_default();
    }

    fn checkers() -> windows::core::Result<Vec<ISpellChecker>> {
        // SAFETY: COM is started on this thread first. If the thread has it
        // already, in either way, that does as well.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: ISpellCheckerFactory = CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)?;
            let english = ["en-US", "en-GB", "en-IN", "en-AU", "en-CA"];
            Ok(english.iter().filter_map(|language| factory.CreateSpellChecker(&HSTRING::from(*language)).ok()).take(2).collect())
        }
    }

    fn passes(checker: &ISpellChecker, word: &str) -> bool {
        // SAFETY: plain calls on an object of this thread; `mistake` outlives its call.
        unsafe {
            let Ok(mistakes) = checker.Check(&HSTRING::from(word)) else { return false };
            let mut mistake = None;
            mistakes.Next(&mut mistake) != S_OK
        }
    }

    /// Whether `word` is an ordinary English word, or a name Windows knows.
    pub fn is_english_word(word: &str) -> bool {
        let lower = word.to_lowercase();
        let mut letters = lower.chars();
        // "friday" is a mistake to Windows, "Friday" is not.
        let name: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
        CHECKERS.with(|all| all.iter().any(|checker| passes(checker, &lower) || passes(checker, &name)))
    }

    /// Whether Windows can check English, so close matches are safe to make.
    pub fn can_match_close() -> bool {
        CHECKERS.with(|all| !all.is_empty())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn windows_tells_words_from_mistakes() {
            // A Windows without English has nothing to ask.
            if !can_match_close() {
                eprintln!("skipped: no English spell checker");
                return;
            }
            // No "colour" or "color": a Windows may have only one kind of English.
            for word in ["report", "Friday", "friday", "window"] {
                assert!(is_english_word(word), "{word}");
            }
            for word in ["Sudipta", "reprot", "loudoi"] {
                assert!(!is_english_word(word), "{word}");
            }
        }
    }
}

/// The term `word` looks like a misspelling of: same first letter, one letter
/// off (two for long words), not a real word, and closer to one term than to
/// any other.
fn closest_term<'a>(word: &str, targets: &'a [String], is_word: &dyn Fn(&str) -> bool) -> Option<&'a str> {
    let chars: Vec<char> = word.to_lowercase().chars().collect();
    if chars.len() < MIN_CLOSE_LEN || is_word(word) {
        return None;
    }
    if targets.iter().any(|term| term.eq_ignore_ascii_case(word)) {
        return None;
    }
    let mut best: Option<(&str, usize)> = None;
    let mut tied = false;
    for term in targets {
        let term_chars: Vec<char> = term.to_lowercase().chars().collect();
        if term_chars.len() < MIN_CLOSE_LEN
            || term.contains(char::is_whitespace)
            || term_chars.first() != chars.first()
        {
            continue;
        }
        let allowed = if chars.len().min(term_chars.len()) <= 6 { 1 } else { 2 };
        let distance = edit_distance(&chars, &term_chars);
        if distance == 0 || distance > allowed {
            continue;
        }
        match best {
            Some((_, closest)) if distance > closest => {}
            Some((_, closest)) if distance == closest => tied = true,
            _ => {
                best = Some((term, distance));
                tied = false;
            }
        }
    }
    best.filter(|_| !tied).map(|(term, _)| term)
}

/// `term` in the casing `word` was written in: a term saved with a capital
/// stays as saved; a lower-case term gets the word's opening capital.
fn in_case_of(word: &str, term: &str) -> String {
    if term.chars().any(char::is_uppercase) || !word.chars().next().is_some_and(char::is_uppercase) {
        return term.to_string();
    }
    let mut chars = term.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// Fixes `text`: every `heard` of `pairs` becomes its `intended`, then each
/// word close to one of `targets` becomes that term. Returns the new text and
/// what changed.
pub fn fix(
    text: &str,
    pairs: &[(String, String)],
    targets: &[String],
    is_word: &dyn Fn(&str) -> bool,
) -> (String, Vec<Fix>) {
    let mut fixes: Vec<Fix> = Vec::new();
    let mut note = |from: &str, to: &str, count: usize| {
        if count == 0 {
            return;
        }
        match fixes.iter_mut().find(|fix| fix.from.eq_ignore_ascii_case(from) && fix.to == to) {
            Some(fix) => fix.count += count,
            None => fixes.push(Fix { from: from.to_string(), to: to.to_string(), count }),
        }
    };

    // Longest first, so "super base" is fixed before "super".
    let mut ordered: Vec<&(String, String)> = pairs
        .iter()
        .filter(|(heard, intended)| !heard.trim().is_empty() && !intended.trim().is_empty())
        .collect();
    ordered.sort_by_key(|(heard, _)| std::cmp::Reverse(heard.len()));
    let mut out = text.to_string();
    for (heard, intended) in ordered {
        let intended = intended.trim();
        for variant in spelling_variants(heard.trim()) {
            let (next, count) = replace_whole_words_counted(&out, &variant, intended);
            if count > 0 {
                out = with_sentence_case(&next, intended);
                note(&variant, intended, count);
            }
        }
    }

    if targets.is_empty() {
        return (out, fixes);
    }
    let mut result = String::with_capacity(out.len());
    let mut word = String::new();
    let mut flush = |word: &mut String, result: &mut String| {
        if word.is_empty() {
            return;
        }
        match closest_term(word, targets, is_word) {
            Some(term) => {
                let replacement = in_case_of(word, term);
                note(word, &replacement, 1);
                result.push_str(&replacement);
            }
            None => result.push_str(word),
        }
        word.clear();
    };
    for c in out.chars() {
        if c.is_alphanumeric() || (c == '\'' && !word.is_empty()) {
            word.push(c);
        } else {
            flush(&mut word, &mut result);
            result.push(c);
        }
    }
    flush(&mut word, &mut result);
    (result, fixes)
}

/// What "fix spelling" changes: every learned fix in use, and words close to
/// the Dictionary's terms.
pub fn fix_all(text: &str, learned: &[LearnedTerm], terms: &[String], is_word: &dyn Fn(&str) -> bool) -> (String, Vec<Fix>) {
    let pairs: Vec<(String, String)> = learned
        .iter()
        .filter(|term| term_status(term) == TermStatus::Active)
        .map(|term| (term.heard.clone(), term.intended.clone()))
        .collect();
    fix(text, &pairs, terms, is_word)
}

/// What "fix Mir" changes: the fixes saved for that term, even one still
/// being learned (it was asked for by name), and, with `close`, words
/// spelled close to it.
pub fn fix_term(
    text: &str,
    term: &str,
    learned: &[LearnedTerm],
    close: bool,
    is_word: &dyn Fn(&str) -> bool,
) -> (String, Vec<Fix>) {
    let pairs: Vec<(String, String)> = learned
        .iter()
        .filter(|saved| saved.intended.trim().eq_ignore_ascii_case(term.trim()))
        .map(|saved| (saved.heard.clone(), saved.intended.clone()))
        .collect();
    let targets = if close { vec![term.to_string()] } else { Vec::new() };
    fix(text, &pairs, &targets, is_word)
}

/// What a spoken command over selected text asks to fix: `Some(None)` for
/// every learned word ("fix spelling"), `Some(Some(term))` for one ("fix
/// Mir"), `None` when it is not such a command.
pub fn command(spoken: &str, learned: &[LearnedTerm], terms: &[String]) -> Option<Option<String>> {
    let mut words: Vec<String> = spoken
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    let lead = match words.as_slice() {
        [first, second, ..] if first == "hey" && second == "loudio" => 2,
        [first, ..] if first == "loudio" || first == "please" => 1,
        _ => 0,
    };
    words.drain(..lead);
    if words.first().is_some_and(|word| word == "please") {
        words.remove(0);
    }
    let (verb, rest) = words.split_first()?;

    // "Spell check", "spellcheck this".
    let filler = ["the", "my", "this", "it", "here", "all", "of", "in", "a", "every", "any", "and"];
    if (verb == "spellcheck" && rest.iter().all(|word| filler.contains(&word.as_str())))
        || (verb == "spell" && rest.first().is_some_and(|word| word == "check")
            && rest[1..].iter().all(|word| filler.contains(&word.as_str())))
    {
        return Some(None);
    }
    if !matches!(verb.as_str(), "fix" | "correct" | "check") {
        return None;
    }
    // "Fix the spelling", "correct my spelling mistakes", "check spelling".
    let spelling_words = ["spelling", "spellings", "mistakes", "errors", "words", "typos"];
    if rest.iter().any(|word| word.starts_with("spelling"))
        && rest
            .iter()
            .all(|word| filler.contains(&word.as_str()) || spelling_words.contains(&word.as_str()))
    {
        return Some(None);
    }
    if verb == "check" {
        return None;
    }

    // "Fix Mir", "fix the word Mir", "correct every Supabase".
    let named: Vec<&String> = rest
        .iter()
        .skip_while(|word| matches!(word.as_str(), "the" | "word" | "every" | "all" | "each" | "name"))
        .collect();
    if named.is_empty() || named.len() > 4 {
        return None;
    }
    let squash = |text: &str| -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let said = named.iter().map(|word| word.as_str()).collect::<String>();
    if let Some(term) = terms.iter().find(|term| squash(term) == said) {
        return Some(Some(term.clone()));
    }
    // The name misheard again, as the word it was learned from: "fix Meer".
    learned
        .iter()
        .find(|term| squash(&term.heard) == said)
        .map(|term| Some(term.intended.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn learned(heard: &str, intended: &str, hits: u32) -> LearnedTerm {
        LearnedTerm { heard: heard.into(), intended: intended.into(), hits, manual: false }
    }

    fn real_word(word: &str) -> bool {
        ["audio", "there", "mere", "spelling", "the", "with", "said", "about", "plan"]
            .contains(&word.to_lowercase().as_str())
    }

    #[test]
    fn learned_fixes_and_close_spellings_are_fixed_and_counted() {
        let (text, fixes) = fix(
            "Meer said Meer and Loudeo will fix the audio.",
            &[("Meer".into(), "Mir".into())],
            &["Loudio".into()],
            &real_word,
        );
        assert_eq!(text, "Mir said Mir and Loudio will fix the audio.");
        assert_eq!(
            fixes,
            vec![
                Fix { from: "Meer".into(), to: "Mir".into(), count: 2 },
                Fix { from: "Loudeo".into(), to: "Loudio".into(), count: 1 },
            ]
        );
    }

    #[test]
    fn real_words_short_words_and_other_first_letters_are_left_alone() {
        let targets = vec!["Loudio".to_string(), "Theresa".to_string(), "Mira".to_string()];
        let (text, fixes) = fix("Audio there, Mire and Moira.", &[], &targets, &real_word);
        // "Audio": a real word, and another first letter. "there": a real word.
        // "Mire" → "Mira" is one letter off; "Moira" too.
        assert_eq!(text, "Audio there, Mira and Mira.");
        assert_eq!(fixes.len(), 2);
    }

    #[test]
    fn a_word_as_close_to_two_terms_is_left_alone() {
        let targets = vec!["Sarah".to_string(), "Sarai".to_string()];
        let (text, fixes) = fix("Saran said hi", &[], &targets, &real_word);
        assert_eq!(text, "Saran said hi");
        assert!(fixes.is_empty());
    }

    #[test]
    fn lower_case_terms_take_the_words_capital() {
        let (text, _) = fix("Kubernetis and kubernetis", &[], &["kubernetes".into()], &real_word);
        assert_eq!(text, "Kubernetes and kubernetes");
    }

    #[test]
    fn fixing_one_term_uses_only_its_fixes() {
        let saved = vec![learned("Meer", "Mir", 1), learned("super base", "Supabase", 3)];
        let (text, fixes) = fix_term("Meer uses super base", "Mir", &saved, true, &real_word);
        assert_eq!(text, "Mir uses super base");
        assert_eq!(fixes.len(), 1);
    }

    #[test]
    fn fix_all_skips_fixes_still_being_learned() {
        let saved = vec![learned("Meer", "Mir", 1), learned("super base", "Supabase", 3)];
        let (text, _) = fix_all("Meer uses super base", &saved, &[], &real_word);
        assert_eq!(text, "Meer uses Supabase");
    }

    #[test]
    fn spelling_commands_are_recognised() {
        let saved = vec![learned("Meer", "Mir", 1)];
        let terms = vec!["Mir".to_string(), "Supabase".to_string()];
        for spoken in ["Fix spelling.", "Fix the spelling", "Loudio, correct my spelling mistakes.", "Spell check this", "Spellcheck.", "Check the spelling"] {
            assert_eq!(command(spoken, &saved, &terms), Some(None), "{spoken}");
        }
        assert_eq!(command("Fix Mir.", &saved, &terms), Some(Some("Mir".into())));
        assert_eq!(command("Fix the word Supa base", &saved, &terms), Some(Some("Supabase".into())));
        // Misheard as the very word it was learned from.
        assert_eq!(command("Fix Meer.", &saved, &terms), Some(Some("Mir".into())));
        for spoken in ["Fix the bug in login", "Fix the grammar", "Check the logs", "Make it shorter"] {
            assert_eq!(command(spoken, &saved, &terms), None, "{spoken}");
        }
    }
}
