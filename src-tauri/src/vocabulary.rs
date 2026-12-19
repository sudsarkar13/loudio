//! Domain-vocabulary biasing and learned-correction replay.
//!
//! Two mechanisms, deliberately layered, because neither is sufficient alone:
//!
//! * The initial prompt makes a term *likely* during decoding. It is
//!   probabilistic — it improves the odds, it does not guarantee the result.
//! * The correction pass rewrites what still came out wrong. It is exact, but
//!   only fixes spellings already seen and confirmed.
//!
//! Pure functions over strings, so the behaviour is testable without an engine.

use crate::models::LearnedTerm;

/// whisper.cpp caps the initial prompt at `n_text_ctx / 2` tokens — 224 for the
/// models Loudio ships. Budgeting in characters keeps a safe margin below that
/// without needing a tokenizer, since an unbounded dictionary would otherwise
/// silently truncate and drop terms.
const PROMPT_CHAR_BUDGET: usize = 600;

const PROMPT_LEAD: &str = "Technical vocabulary: ";

/// Terms to bias, most-confirmed first.
///
/// Learned corrections rank ahead of the manual list: a term the user has
/// actually corrected is proven to be misheard, whereas a manually listed one
/// may never have been a problem.
pub fn vocabulary_terms(custom: &str, learned: &[LearnedTerm]) -> Vec<String> {
    let mut ranked: Vec<&LearnedTerm> = learned.iter().collect();
    ranked.sort_by(|a, b| {
        b.hits
            .cmp(&a.hits)
            .then_with(|| a.intended.cmp(&b.intended))
    });

    let mut terms: Vec<String> = Vec::new();
    let push_unique = |value: &str, terms: &mut Vec<String>| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return;
        }
        if !terms
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(trimmed))
        {
            terms.push(trimmed.to_string());
        }
    };

    // Only corrections in use: one still being learned, or a rewording, would
    // bias the engine toward ordinary words, and it repeats them over silence.
    for term in ranked.into_iter().filter(|term| term_status(term) == TermStatus::Active) {
        push_unique(&term.intended, &mut terms);
    }

    // Manual list: newline- or comma-separated, whichever the user typed.
    for line in custom.split(['\n', ',']) {
        push_unique(line, &mut terms);
    }

    terms
}

/// The `--prompt` value, or `None` when there is no vocabulary to bias.
///
/// Terms are appended only while they fit the budget; ranking above decides
/// which survive, so the most-corrected terms are never the ones dropped.
pub fn build_initial_prompt(custom: &str, learned: &[LearnedTerm]) -> Option<String> {
    let terms = vocabulary_terms(custom, learned);
    if terms.is_empty() {
        return None;
    }

    let mut prompt = String::from(PROMPT_LEAD);
    let mut included = 0usize;

    for term in terms {
        let separator = if included == 0 { "" } else { ", " };
        if prompt.len() + separator.len() + term.len() + 1 > PROMPT_CHAR_BUDGET {
            break;
        }
        prompt.push_str(separator);
        prompt.push_str(&term);
        included += 1;
    }

    if included == 0 {
        return None;
    }

    prompt.push('.');
    Some(prompt)
}

/// Case-insensitively replaces whole-word occurrences of `heard` with
/// `intended`.
///
/// Word-bounded on purpose: a naive substring replace would rewrite "supabase"
/// inside "supabaseClient", and turn "base" into "Supabase" everywhere.
fn replace_whole_words(haystack: &str, needle: &str, replacement: &str) -> String {
    replace_whole_words_counted(haystack, needle, replacement).0
}

/// `replace_whole_words`, and how many it replaced.
pub(crate) fn replace_whole_words_counted(haystack: &str, needle: &str, replacement: &str) -> (String, usize) {
    if needle.is_empty() {
        return (haystack.to_string(), 0);
    }
    let mut replaced = 0usize;

    // ASCII-only on purpose: full lowercasing can change a text's length (the
    // Turkish dotted İ grows), which would make the positions found here wrong
    // for the original text and cut it in the middle of a letter.
    let lower_haystack = haystack.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut cursor = 0usize;

    let lower_replacement = replacement.to_ascii_lowercase();

    while let Some(found) = lower_haystack[cursor..].find(&lower_needle) {
        let start = cursor + found;
        let end = start + lower_needle.len();

        // Already written out in full: "acmecloud" inside
        // "AcmeCloud.ai" must not gain a second ".ai". Only its capitals
        // may need putting right.
        if let Some(from) = written_at(&lower_haystack, start, &lower_needle, &lower_replacement)
            .filter(|from| *from >= cursor)
        {
            let to = from + replacement.len();
            result.push_str(&haystack[cursor..from]);
            result.push_str(replacement);
            replaced += usize::from(&haystack[from..to] != replacement);
            cursor = to;
            continue;
        }

        let before_ok = start == 0
            || !lower_haystack[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        let after_ok = end >= lower_haystack.len()
            || !lower_haystack[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric());

        result.push_str(&haystack[cursor..start]);
        if before_ok && after_ok {
            result.push_str(replacement);
            replaced += 1;
        } else {
            result.push_str(&haystack[start..end]);
        }
        cursor = end;
    }

    result.push_str(&haystack[cursor..]);
    (result, replaced)
}

/// Where the whole of `replacement` already stands around the `needle` found at
/// `start`, if it does.
fn written_at(text: &str, start: usize, needle: &str, replacement: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    replacement.match_indices(needle).find_map(|(offset, _)| {
        let from = start.checked_sub(offset)?;
        let to = from + replacement.len();
        if bytes.get(from..to)? != replacement.as_bytes() {
            return None;
        }
        // Whole words only: "Mondays" is not "Monday" written out.
        let part_of_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let joined = part_of_word(text[..from].chars().next_back())
            || part_of_word(text[to..].chars().next());
        (!joined).then_some(from)
    })
}

/// Applies every learned correction to a finished transcript.
///
/// Longest `heard` first, so a multi-word correction wins over a single-word
/// one that overlaps it — otherwise "super" would fire before "super base"
/// ever matched.
pub fn apply_learned_terms(text: &str, learned: &[LearnedTerm]) -> String {
    let mut ordered: Vec<&LearnedTerm> = learned
        .iter()
        .filter(|term| !term.heard.trim().is_empty() && !term.intended.trim().is_empty())
        .filter(|term| term_status(term) == TermStatus::Active)
        .collect();
    ordered.sort_by_key(|term| std::cmp::Reverse(term.heard.len()));

    ordered.iter().fold(text.to_string(), |acc, term| {
        let intended = term.intended.trim();
        spelling_variants(term.heard.trim())
            .iter()
            .fold(acc, |acc, heard| {
                with_sentence_case(&replace_whole_words(&acc, heard, intended), intended)
            })
    })
}

/// A word saved all in lower case ("loudio") still starts a sentence with a
/// capital; a word saved with any capital ("iPhone", "Supabase") is left
/// exactly as saved.
pub(crate) fn with_sentence_case(text: &str, term: &str) -> String {
    // Any capital in it ("iPhone") makes the spelling deliberate.
    if term.is_empty() || term.chars().any(char::is_uppercase) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(term) {
        let (before, from) = rest.split_at(found);
        out.push_str(before);
        let starts_sentence = out
            .trim_end_matches(' ')
            .chars()
            .last()
            .is_none_or(|c| matches!(c, '.' | '!' | '?' | '\n'));
        let after_ok = !from[term.len()..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric);
        let before_ok = !out.chars().last().is_some_and(char::is_alphanumeric);
        if starts_sentence && before_ok && after_ok {
            let mut chars = term.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        } else {
            out.push_str(term);
        }
        rest = &from[term.len()..];
    }
    out.push_str(rest);
    out
}

/// A misheard phrase also comes out joined up or hyphenated: a fix saved for
/// "super base" has to catch "superbase" and "super-base" as well.
pub(crate) fn spelling_variants(heard: &str) -> Vec<String> {
    let words: Vec<&str> = heard.split_whitespace().collect();
    if words.len() < 2 {
        return vec![heard.to_string()];
    }
    vec![heard.to_string(), words.concat(), words.join("-")]
}

/// Whether text typed right after `before` needs a space in front of it:
/// after a word or punctuation yes; after a space, a line break, an opening
/// bracket or quote, or at the start of a field, no.
pub fn needs_space_before(before: Option<char>, text: &str) -> bool {
    let Some(before) = before else {
        return false;
    };
    let Some(first) = text.chars().next() else {
        return false;
    };
    !before.is_whitespace()
        && !"([{\"'“‘«/@#-".contains(before)
        && !first.is_whitespace()
        && !",.;:!?)]}…".contains(first)
}

/// Whether `word` is spelled with a capital on purpose: "I", an acronym or a
/// name like "iPhone", a term the person saved, or a word already written
/// with a capital in the text before.
fn keeps_capital(word: &str, before: &str, names: &[String]) -> bool {
    let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’');
    if bare == "I" || bare.starts_with("I'") || bare.starts_with("I’") {
        return true;
    }
    if bare.chars().skip(1).any(char::is_uppercase) {
        return true;
    }
    let core = bare.split(['\'', '’']).next().unwrap_or(bare);
    if WEEKDAYS_AND_MONTHS.contains(&core.to_lowercase().as_str()) {
        return true;
    }
    names
        .iter()
        .flat_map(|name| name.split_whitespace())
        .any(|name| name == core)
        // "The" has its capital there only for starting a sentence.
        || !is_grammar_word(core)
            && before
                .split(|c: char| !c.is_alphanumeric())
                .any(|seen| seen == core)
}

/// Words no sentence ends with, so one that does was not finished.
const UNFINISHED: &[&str] = &[
    "and", "or", "but", "because", "if", "than", "the", "an", "my", "your", "our", "their", "of", "into",
];
/// Words that go on with a sentence far more often than they start one.
const GOING_ON: &[&str] = &["because", "and", "or", "but", "nor", "so", "which", "who", "whose", "whereas", "than"];
/// These start one too, but then a comma follows: "When you get there, call me."
const CLAUSE: &[&str] = &[
    "if", "when", "while", "where", "once", "since", "although", "though", "before", "after", "until", "unless", "to",
];
/// And these go on with one if no sentence of its own comes after them: not
/// "On Monday we start."
const PHRASE: &[&str] = &[
    "for", "with", "without", "from", "in", "on", "at", "by", "of", "about", "during", "into", "through", "between",
    "under", "near", "including", "except", "instead", "especially",
];
const PHRASE_WORDS: usize = 8;
const OWN_SENTENCE: &[&str] = &[
    "i", "we", "you", "he", "she", "they", "it", "there", "let", "please", "is", "are", "was", "were", "will", "has",
    "have", "can",
];
/// Their full stop is part of the word.
const ABBREVIATIONS: &[&str] = &["etc", "inc", "ltd", "co", "jr", "sr", "mr", "mrs", "ms", "dr", "vs"];

/// The marks that end `last`, if `text`, dictated straight after it, goes on
/// with its sentence: every dictation ends with a full stop, also one that
/// stopped halfway. `None` when it starts a sentence of its own. Where that is
/// not clear, it does.
#[cfg_attr(not(desktop), allow(dead_code))]
pub fn marks_to_join<'a>(last: &'a str, text: &str) -> Option<&'a str> {
    let core = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().replace('’', "'");
    let body = last.trim_end_matches(['.', '…']);
    let marks = &last[body.len()..];
    let word = body.split_whitespace().next_back()?;
    let abbreviated =
        ABBREVIATIONS.contains(&core(word).as_str()) || (word.contains('.') && word.contains(char::is_alphabetic));
    let between_words = body.ends_with(char::is_alphanumeric) && text.starts_with(char::is_alphanumeric);
    if marks.is_empty() || abbreviated || !between_words {
        return None;
    }
    // Whisper writes "..." when the voice trails off.
    let trails_off = matches!(marks, "..." | "…");
    if trails_off || word == "a" || UNFINISHED.contains(&core(word).as_str()) {
        return Some(marks);
    }

    let end = text.find(['.', '?', '!', '\n']).unwrap_or(text.len());
    let (sentence, asks) = (&text[..end], text[end..].starts_with('?'));
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let first = core(words.first()?);
    if asks || words[0].ends_with(',') {
        return None;
    }
    // "We're" and "can't" count as "we" and "can".
    let own_sentence =
        words.iter().any(|word| OWN_SENTENCE.contains(&core(word).split('\'').next().unwrap_or_default()));
    let is_phrase = PHRASE.contains(&first.as_str()) && words.len() <= PHRASE_WORDS && !own_sentence;
    let goes_on = GOING_ON.contains(&first.as_str())
        || (!sentence.contains(',') && (CLAUSE.contains(&first.as_str()) || is_phrase));
    goes_on.then_some(marks)
}

/// Fits dictated text to what is already around the cursor, so dictating in
/// the middle of writing reads as one piece:
///
/// - a space after a word or punctuation, none after a space or line break;
/// - a small letter when the cursor is in the middle of a sentence, and a
///   capital after a full stop, a line break or at the start of the field;
/// - no full stop at the end when more of the sentence follows the cursor,
///   and a space before the words that follow;
/// - a full stop in front only to end a sentence that nothing follows: the
///   rewrite sees only what is before the cursor, and may end that first.
///
/// `names` are terms spelled with capitals on purpose, kept as they are.
pub fn fit_to_context(text: &str, before: &str, after: &str, names: &[String]) -> String {
    let body = text.trim_start_matches(' ');
    if body.trim().is_empty() {
        return text.to_string();
    }
    let next = after.chars().next();
    let sentence_goes_on = after
        .trim_start_matches([' ', '\t'])
        .chars()
        .next()
        .is_some_and(|c| c.is_lowercase() || c.is_ascii_digit() || matches!(c, ',' | ';' | ':'));

    let last_mark = before.trim_end_matches([' ', '\t']).chars().last();
    let mid_sentence =
        last_mark.is_some_and(|c| c.is_alphanumeric() || matches!(c, ',' | ';' | ':' | '-' | '–' | '—'));
    let ends_sentence = mid_sentence && !sentence_goes_on;
    let mut out = if ends_sentence { body } else { body.strip_prefix(". ").unwrap_or(body) }.to_string();
    let starts_sentence = last_mark.is_none_or(|c| matches!(c, '.' | '!' | '?' | '\n' | '…'));

    if let Some(first) = out.chars().next() {
        let word = out.split_whitespace().next().unwrap_or_default();
        if mid_sentence && first.is_uppercase() && !keeps_capital(word, before, names) {
            out = first.to_lowercase().chain(out.chars().skip(1)).collect();
        } else if starts_sentence && first.is_lowercase() {
            out = first.to_uppercase().chain(out.chars().skip(1)).collect();
        }
    }

    let continues = sentence_goes_on || next.is_some_and(|c| matches!(c, '.' | '!' | '?'));
    if continues && out.ends_with('.') && !out.ends_with("..") {
        out.pop();
    }
    if next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '(' | '"' | '“')) {
        out.push(' ');
    }

    if needs_space_before(before.chars().last(), &out) {
        out.insert(0, ' ');
    }
    out
}

/// Spoken "new line" and "new paragraph" become line breaks, when said as a
/// command: on their own, after a pause or a sentence. "A new line of
/// products" is left alone.
pub fn apply_voice_commands(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    let bare = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_ascii_lowercase()
    };
    let ends_clause = |w: &str| w.ends_with(['.', ',', '!', '?', ':', ';']);

    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < words.len() {
        let word = words[index];
        let command = if bare(word) == "new" && index + 1 < words.len() {
            match bare(words[index + 1]).as_str() {
                "line" => Some("\n"),
                "paragraph" => Some("\n\n"),
                _ => None,
            }
        } else {
            None
        };
        let at_boundary = index == 0 || ends_clause(words[index - 1]);
        let next_starts_fresh = words
            .get(index + 2)
            .is_none_or(|next| next.chars().next().is_some_and(char::is_uppercase))
            || ends_clause(words[index + 1]);

        match command {
            Some(breaks) if at_boundary && next_starts_fresh => {
                // "Thanks, new line" should not leave "Thanks," behind.
                while out.ends_with([' ', ',']) {
                    out.pop();
                }
                out.push_str(breaks);
                index += 2;
            }
            _ => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                // After a break, a new line starts with a capital.
                if out.ends_with('\n') {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        out.extend(first.to_uppercase());
                        out.push_str(chars.as_str());
                    }
                } else {
                    out.push_str(word);
                }
                index += 1;
            }
        }
    }
    out
}

/// Puts the engine's segments back together as continuous text.
///
/// Speech is decoded a few seconds at a time, and whisper.cpp's text output
/// puts each piece on its own line, so a sentence spoken across a boundary was
/// typed with a line break in the middle of it.
pub fn join_segments(text: &str) -> String {
    let joined = strip_non_speech(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    drop_invented_outro(&joined)
}

/// Verbs that start an instruction to change selected text.
const EDIT_VERBS: &[&str] = &[
    "make", "rewrite", "rephrase", "reword", "fix", "correct", "shorten", "summarize",
    "summarise", "translate", "expand", "simplify", "turn", "convert", "change", "format",
    "polish", "improve", "proofread", "capitalize", "capitalise", "tidy", "clean",
];

/// Words that point at the selection, or at a property of it.
const EDIT_REFERENCES: &[&str] = &[
    "this", "it", "that", "these", "them", "everything", "text", "selection", "grammar",
    "spelling", "punctuation", "tone", "wording", "paragraph", "paragraphs", "sentence",
    "sentences", "list", "bullets", "email", "message", "up",
];

/// The instruction in a dictation said over selected text, if it is one.
///
/// Dictating over a selection normally replaces it, so only clear instructions
/// count: anything starting "Loudio, …"; a lone command ("Summarize."); or a
/// command verb with a word pointing at the text within its first few words
/// ("make this shorter", "fix the grammar", "translate to Spanish"). "Fix the
/// bug in login" is dictation.
pub fn edit_instruction(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() || words.len() > 30 {
        return None;
    }
    let clean = |text: &str| text.trim().trim_end_matches(['.', '!']).trim().to_string();

    // "Loudio, make it formal" or "Hey Loudio, …".
    let skip = match words.first().map(String::as_str) {
        Some("loudio") => Some(1),
        Some("hey") if words.get(1).is_some_and(|w| w == "loudio") => Some(2),
        _ => None,
    };
    if let Some(skip) = skip {
        if words.len() == skip {
            return None;
        }
        let rest = text
            .split_whitespace()
            .skip(skip)
            .collect::<Vec<_>>()
            .join(" ");
        let rest = rest.trim_start_matches([',', ':', ' ']);
        return Some(clean(rest));
    }

    // "Please make this shorter", "Can you fix the grammar?": a tone that
    // rewrites dictation can add these too.
    let polite = match (words[0].as_str(), words.get(1).map(String::as_str)) {
        ("please", _) => 1,
        ("can" | "could" | "would", Some("you")) => {
            if words.get(2).is_some_and(|w| w == "please") { 3 } else { 2 }
        }
        _ => 0,
    };
    let words = &words[polite..];
    if words.is_empty() || !EDIT_VERBS.contains(&words[0].as_str()) {
        return None;
    }
    let lone = words.len() == 1;
    let points_at_text = words
        .iter()
        .skip(1)
        .take(4)
        .any(|word| EDIT_REFERENCES.contains(&word.as_str()));
    let translate_to = words[0] == "translate"
        && words.iter().skip(1).take(3).any(|word| word == "to" || word == "into");
    (lone || points_at_text || translate_to).then(|| clean(text).trim_end_matches('?').to_string())
}

/// Whether a word is noise the speech model made up: one short run of
/// characters repeated, such as "ప్ల్ల్ల్ల్ల్ల్".
fn is_garbage_word(word: &str) -> bool {
    let core: Vec<char> = word
        .trim_matches(|c: char| c.is_ascii_punctuation())
        .chars()
        .collect();
    let mut distinct = core.clone();
    distinct.sort_unstable();
    distinct.dedup();
    core.len() >= 8 && distinct.len() <= 3
}

/// Removes what the speech model invents over silence from the vocabulary it
/// was given: sentences that are only the listed terms ("Pricing, Supabase,
/// via the."), the "Technical vocabulary:" lead itself, and noise words.
pub fn drop_prompt_echo(text: &str, terms: &[String]) -> String {
    let is_term = |piece: &str| terms.iter().any(|term| term.eq_ignore_ascii_case(piece));
    let kept: Vec<String> = split_sentences(text)
        .into_iter()
        .filter_map(|sentence| {
            let words: Vec<&str> = sentence
                .split_whitespace()
                .filter(|word| !is_garbage_word(word))
                .collect();
            let sentence = words.join(" ");
            if !sentence.chars().any(char::is_alphanumeric) {
                return None;
            }
            if sentence.to_lowercase().contains("technical vocabulary") {
                return None;
            }
            let pieces: Vec<&str> = sentence
                .trim_end_matches(['.', '!', '?'])
                .split(',')
                .map(str::trim)
                .filter(|piece| !piece.is_empty())
                .collect();
            let echo = pieces.len() >= 2 && pieces.iter().all(|piece| is_term(piece));
            (!echo).then_some(sentence)
        })
        .collect();
    kept.join(" ")
}

/// Splits text after each ".", "!" or "?" that ends a sentence.
pub(crate) fn split_sentences(text: &str) -> Vec<&str> {
    let mut sentences = Vec::new();
    let mut start = 0;
    for (index, c) in text.char_indices() {
        if matches!(c, '.' | '!' | '?') {
            let end = index + c.len_utf8();
            if end == text.len() || text[end..].starts_with(' ') {
                sentences.push(text[start..end].trim());
                start = end;
            }
        }
    }
    if start < text.len() && !text[start..].trim().is_empty() {
        sentences.push(text[start..].trim());
    }
    sentences
}

/// Lines the speech model writes over silence, learned from video subtitles.
/// Matched in lower case anywhere in a sentence at the end of a dictation.
const OUTRO_PHRASES: &[&str] = &[
    "that's it for this video",
    "that's all for this video",
    "in the next video",
    "subscribe to my channel",
    "subscribe to the channel",
    "like and subscribe",
    "subtitles by",
    "captions by",
    "amara.org",
    "transcribed by",
];

/// The same, but only when the sentence ends with them: "thanks for watching
/// the kids" is a real sentence.
const OUTRO_ENDINGS: &[&str] = &["thanks for watching", "thank you for watching", "so much for watching", "very much for watching"];

/// Short goodbyes, removed only together with an outro.
const FAREWELLS: &[&str] = &["bye", "bye bye", "bye-bye", "goodbye", "see you"];

/// Removes the sentences at the end that the speech model made up over
/// silence, such as "That's it for this video. Thank you for watching. Bye!".
/// Only a run at the very end goes, and only if it has an outro in it: a
/// dictation that ends "Okay, bye." keeps it.
pub fn drop_invented_outro(text: &str) -> String {
    let mut sentences: Vec<&str> = Vec::new();
    let mut start = 0;
    for (index, c) in text.char_indices() {
        if matches!(c, '.' | '!' | '?') {
            let end = index + c.len_utf8();
            if end == text.len() || text[end..].starts_with(' ') {
                sentences.push(&text[start..end]);
                start = end;
            }
        }
    }
    if start < text.len() {
        sentences.push(&text[start..]);
    }

    let bare = |sentence: &str| {
        sentence
            .trim()
            .trim_end_matches(['.', '!', '?'])
            .to_lowercase()
            .replace('’', "'")
    };
    let is_outro = |words: &str| {
        OUTRO_PHRASES.iter().any(|phrase| words.contains(phrase))
            || OUTRO_ENDINGS.iter().any(|ending| words.ends_with(ending))
    };

    let mut keep = sentences.len();
    let mut found = false;
    while keep > 0 {
        let words = bare(sentences[keep - 1]);
        if is_outro(&words) {
            found = true;
        } else if !FAREWELLS.contains(&words.as_str()) {
            break;
        }
        keep -= 1;
    }
    if !found {
        return text.to_string();
    }
    sentences[..keep].concat().trim().to_string()
}

/// More of the same, which nobody says in a meeting but which a person may
/// dictate, so only notes leave them out.
const SIGN_OFF_PHRASES: &[&str] = &[
    "like button",
    "please subscribe",
    "share and subscribe",
    "end of this video",
    "end of the video",
    "today's video",
    "enjoyed this video",
    "enjoyed the video",
    "watching this video",
    "subsedit.com",
];

/// A note's line without the video sign-offs the speech model made up. What
/// is left is dropped too if it only says goodbye or thanks.
pub fn drop_sign_offs(text: &str) -> String {
    let bare = |sentence: &str| sentence.trim_end_matches(['.', '!', '?']).to_lowercase().replace('’', "'");
    let sentences = split_sentences(text);
    let is_sign_off = |sentence: &&str| {
        let words = bare(sentence);
        OUTRO_PHRASES.iter().chain(SIGN_OFF_PHRASES).any(|phrase| words.contains(phrase))
            || OUTRO_ENDINGS.iter().any(|ending| words.ends_with(ending))
    };
    let kept: Vec<&str> = sentences.iter().copied().filter(|sentence| !is_sign_off(sentence)).collect();
    if kept.len() == sentences.len() {
        return text.to_string();
    }
    let only_polite = kept.iter().all(|sentence| {
        let words = bare(sentence);
        FAREWELLS.contains(&words.as_str()) || matches!(words.as_str(), "thank you" | "thanks" | "okay" | "so")
    });
    if only_polite {
        return String::new();
    }
    kept.join(" ")
}

/// Removes `*sound*` labels: a short run of words between asterisks. Text with
/// a single asterisk, or a long stretch between two, is left alone.
fn strip_asterisk_sounds(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('*') {
        let after = &rest[open + 1..];
        match after.find('*') {
            Some(close) if close > 0 && after[..close].split_whitespace().count() <= 4 => {
                out.push_str(&rest[..open]);
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Sounds Whisper labels rather than words, when written in round brackets.
const NON_SPEECH_WORDS: [&str; 12] = [
    "silence", "music", "applause", "laughter", "laughs", "inaudible", "noise",
    "coughing", "coughs", "sighs", "background noise", "upbeat music",
];

/// Removes the labels Whisper writes for silence and noise: `[BLANK_AUDIO]`,
/// `[ Silence ]`, `(music)`. Square brackets are never dictated text, so all
/// of them go; round brackets go only around a known label, since people do
/// dictate parentheses.
fn strip_non_speech(text: &str) -> String {
    // Music notes, and sounds written between asterisks: *humming*, *sighs*.
    let cleaned = strip_asterisk_sounds(&text.replace(['♪', '♫'], " "));
    let text = cleaned.as_str();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find(['[', '(']) {
        let (before, from) = rest.split_at(open);
        out.push_str(before);
        let closing = if from.starts_with('[') { ']' } else { ')' };
        match from.find(closing) {
            Some(close) => {
                let label = from[1..close].trim().to_ascii_lowercase();
                let is_label = closing == ']'
                    || NON_SPEECH_WORDS.contains(&label.as_str());
                if !is_label {
                    out.push_str(&from[..=close]);
                }
                rest = &from[close + 1..];
            }
            None => {
                out.push_str(from);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The words of `text` as byte ranges, split on white space.
fn word_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, c) in text.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(index),
            (true, Some(from)) => {
                spans.push((from, index));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        spans.push((from, text.len()));
    }
    spans
}

/// A word's letters and digits, in lower case: how triggers are compared, so
/// the comma or capital a punctuation pass added never hides one.
fn bare_word(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Words that only name what a snippet already is: "my work email address"
/// says the same as a trigger "my work email", so one snippet covers both.
const TRIGGER_TAILS: [&str; 6] = ["address", "id", "handle", "number", "link", "url"];

/// Where `trigger` is said in `text`: ranges of word indexes, in order, not
/// overlapping. A `TRIGGER_TAILS` word right after the trigger belongs to it.
fn trigger_runs(words: &[String], trigger: &str) -> Vec<std::ops::Range<usize>> {
    let wanted: Vec<String> = trigger.split_whitespace().map(bare_word).filter(|w| !w.is_empty()).collect();
    let mut runs = Vec::new();
    if wanted.is_empty() {
        return runs;
    }
    let mut index = 0;
    while index + wanted.len() <= words.len() {
        if words[index..index + wanted.len()] == wanted[..] {
            let mut end = index + wanted.len();
            let ends_in_tail = wanted.last().is_some_and(|last| TRIGGER_TAILS.contains(&last.as_str()));
            if !ends_in_tail && words.get(end).is_some_and(|next| TRIGGER_TAILS.contains(&next.as_str())) {
                end += 1;
            }
            runs.push(index..end);
            index = end;
        } else {
            index += 1;
        }
    }
    runs
}

fn usable_snippets(snippets: &[crate::models::Snippet]) -> Vec<&crate::models::Snippet> {
    let mut usable: Vec<&crate::models::Snippet> = snippets
        .iter()
        .filter(|snippet| !bare_word(&snippet.trigger).is_empty() && !snippet.expansion.is_empty())
        .collect();
    usable.sort_by_key(|snippet| std::cmp::Reverse(snippet.trigger.split_whitespace().count()));
    usable
}

/// Whether the text says one of the snippets' triggers.
pub fn has_snippet_trigger(text: &str, snippets: &[crate::models::Snippet]) -> bool {
    let words: Vec<String> = word_spans(text).iter().map(|&(a, b)| bare_word(&text[a..b])).collect();
    usable_snippets(snippets).iter().any(|snippet| !trigger_runs(&words, &snippet.trigger).is_empty())
}

/// Replaces each spoken trigger with its saved text. Triggers match word for
/// word, ignoring capitals and the punctuation between and around the words.
///
/// When the whole utterance is just the trigger, the sentence punctuation Whisper
/// added around it is dropped too: saying "my email address" should type the
/// address, not the address and a full stop.
pub fn apply_snippets(text: &str, snippets: &[crate::models::Snippet]) -> String {
    let usable = usable_snippets(snippets);
    let spans = word_spans(text);
    let words: Vec<String> = spans.iter().map(|&(a, b)| bare_word(&text[a..b])).collect();
    let spoken: Vec<&String> = words.iter().filter(|w| !w.is_empty()).collect();

    if let Some(whole) = usable.iter().find(|snippet| {
        let wanted: Vec<String> = snippet.trigger.split_whitespace().map(bare_word).filter(|w| !w.is_empty()).collect();
        spoken.len() == wanted.len() && spoken.iter().zip(&wanted).all(|(a, b)| *a == b)
    }) {
        return whole.expansion.clone();
    }

    // A snippet that ends the dictation ends it as saved: the full stop added
    // after its trigger must not land after, say, a signature.
    let ends_with_trigger = usable.iter().any(|snippet| {
        trigger_runs(&words, &snippet.trigger).last().is_some_and(|run| run.end == words.len())
    });
    let text = if ends_with_trigger { text.trim_end().trim_end_matches(['.', '!', '?']) } else { text };

    // Triggers become placeholders first and expansions go in last, so one
    // snippet's text is never rewritten by another snippet's trigger.
    let mut marked = text.to_string();
    for (index, snippet) in usable.iter().enumerate() {
        let spans = word_spans(&marked);
        let words: Vec<String> = spans.iter().map(|&(a, b)| bare_word(&marked[a..b])).collect();
        // From the end, so earlier positions stay valid.
        for run in trigger_runs(&words, &snippet.trigger).into_iter().rev() {
            let (first, last) = (spans[run.start], spans[run.end - 1]);
            // Keep the marks before the first word and after the last.
            let start = first.0 + marked[first.0..first.1].find(|c: char| c.is_alphanumeric()).unwrap_or(0);
            let end = marked[last.0..last.1]
                .rfind(|c: char| c.is_alphanumeric())
                .map_or(last.1, |at| {
                    last.0 + at + marked[last.0 + at..].chars().next().map_or(1, char::len_utf8)
                });
            marked.replace_range(start..end, &placeholder(index));
        }
    }
    usable
        .iter()
        .enumerate()
        .fold(marked, |acc, (index, snippet)| acc.replace(&placeholder(index), &snippet.expansion))
}

/// Private-use characters never appear in dictated text.
fn placeholder(index: usize) -> String {
    format!("\u{E000}{index}\u{E001}")
}

/// Words that carry no meaning when dictated.
const FILLERS: [&str; 7] = ["um", "umm", "uh", "uhh", "uhm", "er", "erm"];

/// Doubled words that are real English, and so must not be collapsed.
const LEGITIMATE_REPEATS: [&str; 7] = ["had", "that", "very", "bye", "no", "so", "yes"];

fn is_filler(token: &str) -> bool {
    let word = token
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    FILLERS.contains(&word.as_str())
}

fn is_sentence_end(c: char) -> bool {
    matches!(c, '.' | '!' | '?')
}

/// The light clean-up: fillers and accidental repeats come out, and the text
/// starts with a capital. Nothing is reworded.
pub fn tidy_light(text: &str) -> String {
    let mut kept: Vec<String> = Vec::new();

    for token in text.split_whitespace() {
        if is_filler(token) {
            // "Well um." should not lose its full stop along with the filler.
            if let Some(end) = token.chars().last().filter(|&c| is_sentence_end(c)) {
                if let Some(previous) = kept.last_mut() {
                    if !previous.ends_with(is_sentence_end) {
                        // "all, uh." must become "all.", not "all,.".
                        while previous.ends_with([',', ';']) {
                            previous.pop();
                        }
                        previous.push(end);
                    }
                }
            }
            continue;
        }

        if let Some(previous) = kept.last() {
            let word = |t: &str| {
                t.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase()
            };
            let (current, before) = (word(token), word(previous));
            // Punctuation between two words means they are not an accidental
            // repeat: "No. No way." and "no, no" are both deliberate.
            let plain_join = previous.ends_with(|c: char| c.is_alphanumeric());
            let repeated = plain_join
                && !current.is_empty()
                && current == before
                && !LEGITIMATE_REPEATS.contains(&current.as_str())
                && !current.chars().all(|c| c.is_ascii_digit());
            if repeated {
                // Keep the later token's punctuation: "the the," -> "the,".
                let last = kept.len() - 1;
                kept[last] = token.to_string();
                continue;
            }
        }
        kept.push(token.to_string());
    }

    let mut result = kept.join(" ");
    // A leading comma is what is left when the text began with a filler.
    result = result.trim_start_matches([',', ';', ' ']).to_string();
    let mut chars = result.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => result,
    }
}

/// Everything done to transcribed text before the user sees it, in one place so
/// every engine does the same.
pub fn finish_text(text: &str, settings: &crate::models::AppSettings) -> String {
    apply_snippets(&prepare_text(text, settings), &settings.snippets)
}

/// Character pairs of a sentence, lower case, letters and digits only: how
/// alike two sentences are, forgiving the small spelling changes Whisper makes
/// when it writes the same words twice ("आज हमे" then "अज हमें").
fn letter_pairs(sentence: &str) -> Vec<(char, char)> {
    let letters: Vec<char> = sentence.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    letters.windows(2).map(|pair| (pair[0], pair[1])).collect()
}

fn alike(a: &str, b: &str) -> bool {
    let (a, b) = (letter_pairs(a), letter_pairs(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let mut rest = b.clone();
    let shared = a
        .iter()
        .filter(|pair| rest.iter().position(|other| other == *pair).map(|at| rest.swap_remove(at)).is_some())
        .count();
    shared * 2 * 10 >= (a.len() + b.len()) * 8
}

/// Whisper now and then writes a dictation in capitals ("SHIP THE TAURI
/// BUILD TODAY."). Nearly all capitals over three or more words is that, not
/// speech: it goes back to lower case, sentence starts are capitalised later,
/// and the person's own terms and "I" keep their spelling.
fn calm_capitals(text: &str, terms: &[String]) -> String {
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    let upper = letters.iter().filter(|c| c.is_uppercase()).count();
    if text.split_whitespace().count() < 3 || letters.len() < 8 || upper * 10 < letters.len() * 9 {
        return text.to_string();
    }
    let bare = |word: &str| -> String { word.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let lowered = text.to_lowercase();
    lowered
        .split(' ')
        .map(|word| {
            let core = bare(word);
            if let Some(term) = terms.iter().find(|term| !term.contains(' ') && bare(term) == core && !core.is_empty()) {
                // The term's spelling, keeping the marks around the word.
                let start = word.find(|c: char| c.is_alphanumeric()).unwrap_or(0);
                let end = word.rfind(|c: char| c.is_alphanumeric()).map_or(word.len(), |i| i + 1);
                return format!("{}{}{}", &word[..start], term, &word[end..]);
            }
            if core == "i" || (word.starts_with("i'") || word.starts_with("i\u{2019}")) {
                let mut chars = word.chars();
                return chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();
            }
            word.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A word or a phrase of up to three words repeated this many times in a row
/// is Whisper stuck in a loop, not speech: "Done, done, done, done, done…"
/// for a short "done, but". Twice or three times can be what was said.
const LOOP_REPEATS: usize = 4;

/// One copy of anything Whisper repeated `LOOP_REPEATS` or more times in a
/// row, ending with the mark the last copy ended with.
fn drop_word_loops(text: &str) -> String {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let bare = |token: &str| -> String {
        token.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let words: Vec<String> = tokens.iter().map(|token| bare(token)).collect();
    let mut kept: Vec<String> = Vec::new();
    let mut index = 0;
    let mut changed = false;
    'outer: while index < tokens.len() {
        for unit in 1..=3 {
            if words[index..].len() < unit * LOOP_REPEATS || words[index..index + unit].iter().any(String::is_empty) {
                continue;
            }
            let mut copies = 1;
            while index + (copies + 1) * unit <= tokens.len()
                && words[index + copies * unit..index + (copies + 1) * unit] == words[index..index + unit]
            {
                copies += 1;
            }
            if copies >= LOOP_REPEATS {
                let end = index + copies * unit;
                // The first copy's words, with the last copy's closing mark.
                let mut copy: Vec<String> = tokens[index..index + unit].iter().map(|t| t.to_string()).collect();
                let closing: String = tokens[end - 1].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<String>().chars().rev().collect();
                if let Some(last) = copy.last_mut() {
                    let word: String = last.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
                    *last = word + &closing;
                }
                kept.extend(copy);
                index = end;
                changed = true;
                continue 'outer;
            }
        }
        kept.push(tokens[index].to_string());
        index += 1;
    }
    if changed {
        kept.join(" ")
    } else {
        text.to_string()
    }
}

/// Whisper sometimes writes a sentence twice in a row, the second time with
/// slightly different spelling, most often over Hindi and other Indian
/// languages. The second copy goes. Sentences under four words are left alone:
/// "Okay. Okay." is often what was said.
fn drop_repeated_sentences(text: &str) -> String {
    // Sentence ends, also where Whisper left out the space after one.
    let mut sentences: Vec<&str> = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (position, &(index, c)) in chars.iter().enumerate() {
        if !matches!(c, '.' | '?' | '!' | '\u{0964}') {
            continue;
        }
        let next = chars.get(position + 1).map(|&(_, next)| next);
        let ends = match next {
            None => true,
            Some(next) => next.is_whitespace() || (next.is_alphabetic() && !next.is_ascii_lowercase()),
        };
        if ends {
            let end = index + c.len_utf8();
            sentences.push(&text[start..end]);
            start = end;
        }
    }
    if start < text.len() {
        sentences.push(&text[start..]);
    }
    let mut kept: Vec<&str> = Vec::new();
    for sentence in sentences {
        let repeated = kept.last().is_some_and(|before| {
            before.split_whitespace().count() >= 4 && alike(before, sentence)
        });
        if !repeated {
            kept.push(sentence);
        }
    }
    let joined: Vec<&str> = kept.iter().map(|sentence| sentence.trim()).filter(|s| !s.is_empty()).collect();
    if joined.len() == kept.len() && kept.concat() == text {
        return text.to_string();
    }
    joined.join(" ")
}

/// Words that come with quotation or exclamation marks: reported speech and
/// exclamations. Without them a rewrite's own punctuation is enough, and the
/// slower marks-only pass is skipped.
const MARK_CUES: [&str; 18] = [
    "said", "says", "say", "asked", "asks", "told", "tells", "replied", "shouted", "wrote", "quote",
    "wow", "congratulations", "congrats", "amazing", "awesome", "hooray", "finally",
];

/// Whether a rewritten dictation may need quotation or exclamation marks.
pub fn may_need_marks(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("well done")
        || lower.contains("great job")
        || lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| MARK_CUES.contains(&word))
}

/// Everything before snippets are expanded. A rewrite (Clearer, Shorter) runs
/// between this and the snippets, so the user's saved text is never reworded.
pub fn prepare_text(text: &str, settings: &crate::models::AppSettings) -> String {
    let terms = vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms);
    let heard = drop_prompt_echo(
        &calm_capitals(&drop_repeated_sentences(&drop_word_loops(&join_segments(text))), &terms),
        &terms,
    );
    let corrected = apply_learned_terms(&heard, &settings.learned_terms);
    let tidied = match settings.cleanup_level.as_str() {
        "exact" => corrected,
        // Light, and the rewriting tones, whose rules-only fallback is Light.
        _ => tidy_light(&corrected),
    };
    finish_sentences(&apply_voice_commands(&apply_spoken_punctuation(&tidied)))
}

/// What a spoken punctuation command becomes.
#[derive(Clone, Copy)]
enum Mark {
    /// Joined to the word before: "," "." "?" "!" ":" ";" and a closing quote
    /// or bracket.
    After(char),
    /// Put in front of the next word: an opening quote or bracket.
    Before(char),
}

/// Spoken punctuation, longest first. Ambiguous single words ("period",
/// "colon") have their own checks below.
const SPOKEN_MARKS: &[(&[&str], Mark)] = &[
    (&["exclamation", "mark"], Mark::After('!')),
    (&["exclamation", "point"], Mark::After('!')),
    (&["question", "mark"], Mark::After('?')),
    (&["full", "stop"], Mark::After('.')),
    (&["semi", "colon"], Mark::After(';')),
    (&["open", "quote"], Mark::Before('"')),
    (&["begin", "quote"], Mark::Before('"')),
    (&["start", "quote"], Mark::Before('"')),
    (&["close", "quote"], Mark::After('"')),
    (&["end", "quote"], Mark::After('"')),
    (&["open", "bracket"], Mark::Before('(')),
    (&["open", "parenthesis"], Mark::Before('(')),
    (&["open", "paren"], Mark::Before('(')),
    (&["close", "bracket"], Mark::After(')')),
    (&["close", "parenthesis"], Mark::After(')')),
    (&["close", "paren"], Mark::After(')')),
    (&["unquote"], Mark::After('"')),
    (&["comma"], Mark::After(',')),
    (&["semicolon"], Mark::After(';')),
    (&["period"], Mark::After('.')),
    (&["colon"], Mark::After(':')),
];

/// Turns spoken punctuation into marks: "hello comma how are you question
/// mark" is "hello, how are you?", and "open quote this is final close quote"
/// puts quotation marks round "this is final". Whatever punctuation the
/// speech engine already put round the spoken words is replaced, so "Hello,
/// comma, how" does not become "Hello,, how".
pub fn apply_spoken_punctuation(text: &str) -> String {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut opening: Option<char> = None;
    let mut capital_next = false;
    let mut index = 0;

    while index < tokens.len() {
        let matched = SPOKEN_MARKS.iter().find_map(|(words, mark)| {
            let fits = words.iter().enumerate().all(|(offset, word)| {
                tokens.get(index + offset).is_some_and(|token| bare(token) == *word)
            });
            fits.then_some((words.len(), *mark))
        });
        let matched = matched.filter(|(length, mark)| {
            let single = *length == 1;
            let word = bare(tokens[index]);
            // "the trial period", "the colon": words, not marks. Only taken as
            // marks at the end, or before a word starting a new sentence.
            if single && (word == "period" || word == "colon") {
                let last = index + 1 == tokens.len();
                let before_new_sentence = tokens
                    .get(index + 1)
                    .and_then(|next| next.chars().next())
                    .is_some_and(char::is_uppercase);
                let after_article = out.last().is_some_and(|previous| {
                    matches!(bare(previous).as_str(), "the" | "a" | "this" | "that" | "my" | "your")
                });
                return (last || before_new_sentence) && !after_article;
            }
            // A mark needs a word to join to.
            !matches!(mark, Mark::After(_)) || !out.is_empty()
        });

        match matched {
            Some((length, Mark::After(mark))) => {
                if let Some(previous) = out.last_mut() {
                    // The engine's own guess at punctuation gives way to the
                    // spoken mark; a closing quote keeps what is inside it.
                    if mark != '"' && mark != ')' {
                        while previous.ends_with([',', '.', ';', ':', '!', '?']) {
                            previous.pop();
                        }
                    }
                    previous.push(mark);
                }
                capital_next = matches!(mark, '.' | '?' | '!');
                index += length;
            }
            Some((length, Mark::Before(mark))) => {
                opening = Some(mark);
                index += length;
            }
            None => {
                let mut word = tokens[index].to_string();
                if capital_next || opening == Some('"') {
                    let mut chars = word.chars();
                    if let Some(first) = chars.next() {
                        word = first.to_uppercase().chain(chars).collect();
                    }
                }
                if let Some(mark) = opening.take() {
                    word.insert(0, mark);
                }
                capital_next = false;
                out.push(word);
                index += 1;
            }
        }
    }
    out.join(" ")
}

/// Puts the punctuation of `punctuated`, a tidied copy of `exact`, back onto
/// `exact`'s own words: Exact keeps every "um" and repeated word, which the
/// model drops when asked to punctuate, so the Light text is punctuated and
/// its marks and capitals are carried over word by word. `None` when the two
/// cannot be lined up.
pub fn transfer_punctuation(exact: &str, punctuated: &str) -> Option<String> {
    let core = |token: &str| {
        token
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
            .to_lowercase()
    };
    let marked: Vec<&str> = punctuated.split_whitespace().collect();
    let sentence_start = |index: usize| index == 0 || marked[index - 1].trim_end_matches(['"', ')']).ends_with(['.', '?', '!']);
    let mut out: Vec<String> = Vec::new();
    let mut next = 0;
    let mut previous_core = String::new();
    for token in exact.split_whitespace() {
        let matches = marked.get(next).is_some_and(|candidate| core(candidate) == core(token));
        if !matches {
            // Only what Light takes out may be missing: a filler or a repeat.
            if !is_filler(token) && core(token) != previous_core {
                return None;
            }
            out.push(token.trim_matches(|c: char| matches!(c, ',' | '.' | '?' | '!')).to_string());
            previous_core = core(token);
            continue;
        }
        previous_core = core(token);
        let mut word = marked[next].to_string();
        // A capital the model gave only for starting its sentence goes, when a
        // kept filler now starts that sentence instead ("Um so, can you").
        let starts_sentence_here = out
            .last()
            .is_none_or(|previous| previous.trim_end_matches(['"', ')']).ends_with(['.', '?', '!']));
        let original_lower = token.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_lowercase);
        if sentence_start(next) && !starts_sentence_here && original_lower {
            if let Some(position) = word.find(char::is_alphabetic) {
                let lower: String = word[position..].chars().take(1).flat_map(char::to_lowercase).collect();
                let rest_start = position + word[position..].chars().next().map_or(0, char::len_utf8);
                word = format!("{}{}{}", &word[..position], lower, &word[rest_start..]);
            }
        }
        out.push(word);
        next += 1;
    }
    if next != marked.len() {
        return None;
    }
    // One word out for each word in, so the line breaks go back where they were.
    let mut words = out.into_iter();
    let lines: Vec<String> = exact
        .split('\n')
        .map(|line| words.by_ref().take(line.split_whitespace().count()).collect::<Vec<_>>().join(" "))
        .collect();
    Some(finish_sentences(&lines.join("\n")))
}

const WEEKDAYS_AND_MONTHS: &[&str] = &[
    "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january",
    "february", "april", "june", "july", "september", "october", "november", "december",
];

/// Every tone ends with sentences: a capital at the start of each, "I" and
/// the days and months with capitals, and a mark at the end. ("May", "March"
/// and "August" are left alone: they are also ordinary words.)
pub fn finish_sentences(text: &str) -> String {
    let trimmed = text.trim_end();
    if !trimmed.chars().any(char::is_alphanumeric) {
        return text.to_string();
    }
    let mut out = String::with_capacity(trimmed.len() + 1);
    let mut start_of_sentence = true;
    for (index, piece) in trimmed.split(' ').enumerate() {
        if index > 0 {
            out.push(' ');
        }
        // A piece can hold line breaks from "new line".
        for (line_index, token) in piece.split('\n').enumerate() {
            if line_index > 0 {
                out.push('\n');
                start_of_sentence = true;
            }
            let core = token.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase();
            let capital = start_of_sentence
                || matches!(core.as_str(), "i" | "i'm" | "i'll" | "i've" | "i'd")
                || WEEKDAYS_AND_MONTHS.contains(&core.as_str());
            if capital {
                let lead = token.len() - token.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
                let (before, rest) = token.split_at(lead);
                let mut chars = rest.chars();
                out.push_str(before);
                if let Some(first) = chars.next() {
                    out.extend(first.to_uppercase());
                }
                out.push_str(chars.as_str());
            } else {
                out.push_str(token);
            }
            if token.chars().any(char::is_alphanumeric) {
                start_of_sentence = token
                    .trim_end_matches(['"', ')', '\''])
                    .ends_with(['.', '?', '!']);
            }
        }
    }
    // A sentence ends with a mark; a trailing comma becomes a full stop.
    while out.ends_with([',', ';', ':']) {
        out.pop();
    }
    if out.chars().last().is_some_and(|c| c.is_alphanumeric()) {
        out.push('.');
    }
    // A "new line" said last moves the cursor down for what comes next.
    out.extend(text[trimmed.len()..].chars().filter(|&c| c == '\n'));
    out
}

/// A correction the user might want to keep, derived from their edit.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionCandidate {
    pub heard: String,
    pub intended: String,
}

/// Adds a fix to the Dictionary, or counts it once more: the same fix again
/// confirms it, a different fix for the same words starts over.
pub fn merge_learned(terms: &mut Vec<LearnedTerm>, heard: &str, intended: &str) {
    match terms.iter_mut().find(|term| term.heard.eq_ignore_ascii_case(heard)) {
        Some(term) if term.intended.eq_ignore_ascii_case(intended) => {
            term.intended = intended.to_string();
            term.hits += 1;
        }
        Some(term) => {
            term.intended = intended.to_string();
            term.hits = 1;
            term.manual = false;
        }
        None => terms.push(LearnedTerm { heard: heard.to_string(), intended: intended.to_string(), hits: 1, manual: false }),
    }
}

/// Whether a correction looks like a misheard word, safe to apply to every
/// later dictation, rather than a change of wording.
///
/// Learned on its own, "send" -> "email" would rewrite every "send" from then
/// on. A mishearing either sounds and spells alike ("Laudio" -> "Loudio",
/// "flat pack" -> "Flatpak"), or turns into a term with capitals inside it,
/// digits or symbols ("CACD" -> "CI/CD").
/// Grammar words. A correction made only of these is rewording ("why are
/// the" to "via the"), never a misheard term.
const GRAMMAR_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "nor", "of", "to", "in", "on", "at", "for", "with",
    "by", "via", "from", "as", "is", "are", "was", "were", "be", "been", "being", "am", "it",
    "its", "this", "that", "these", "those", "i", "you", "he", "she", "we", "they", "me", "him",
    "her", "us", "them", "my", "your", "our", "their", "his", "do", "does", "did", "not", "no",
    "so", "if", "then", "than", "too", "very", "just", "why", "what", "who", "how", "when",
    "where", "which", "there", "here", "up", "out", "about", "into", "over", "can", "will",
    "would", "should", "could", "have", "has", "had", "all", "some", "any",
];

fn is_grammar_word(word: &str) -> bool {
    GRAMMAR_WORDS.contains(&normalize(word).as_str())
}

/// The correction without grammar words it shares at either end: "The Atonic"
/// to "The Attorney" is "Atonic" to "Attorney". `None` when either side is
/// only grammar words.
pub fn tidy_correction(candidate: &CorrectionCandidate) -> Option<CorrectionCandidate> {
    let mut heard: Vec<&str> = candidate.heard.split_whitespace().collect();
    let mut intended: Vec<&str> = candidate.intended.split_whitespace().collect();
    while heard.len() > 1
        && intended.len() > 1
        && is_grammar_word(heard[0])
        && normalize(heard[0]) == normalize(intended[0])
    {
        heard.remove(0);
        intended.remove(0);
    }
    while heard.len() > 1
        && intended.len() > 1
        && is_grammar_word(heard[heard.len() - 1])
        && normalize(heard[heard.len() - 1]) == normalize(intended[intended.len() - 1])
    {
        heard.pop();
        intended.pop();
    }
    let only_grammar = |words: &[&str]| words.iter().all(|word| is_grammar_word(word));
    if heard.is_empty() || intended.is_empty() || only_grammar(&heard) || only_grammar(&intended) {
        return None;
    }
    Some(CorrectionCandidate { heard: heard.join(" "), intended: intended.join(" ") })
}

/// Whether a correction swaps one ordinary word for another ("Cloud" to
/// "Claude", "spicing" to "pricing"). Learned at once, it would rewrite every
/// later "cloud", so it waits until the same fix is made a second time. A term
/// with capitals inside, digits or symbols, or words run together ("super
/// base" to "Supabase"), is clear enough to use at once.
pub fn needs_second_fix(candidate: &CorrectionCandidate) -> bool {
    let plain = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        !word.is_empty()
            && word.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '’')
            && !word.chars().skip(1).any(char::is_uppercase)
    };
    let single = |text: &str| text.split_whitespace().count() == 1;
    single(&candidate.heard)
        && single(&candidate.intended)
        && plain(&candidate.heard)
        && plain(&candidate.intended)
}

/// Whether a saved correction is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TermStatus {
    /// Applied to dictation and given to the speech engine as vocabulary.
    Active,
    /// Seen once; used after the same fix is made again.
    Learning,
    /// A rewording rather than a misheard term: kept, but not used.
    Ignored,
}

pub fn term_status(term: &LearnedTerm) -> TermStatus {
    if term.manual {
        return TermStatus::Active;
    }
    let candidate = CorrectionCandidate { heard: term.heard.clone(), intended: term.intended.clone() };
    let Some(tidied) = tidy_correction(&candidate).filter(learnable) else {
        return TermStatus::Ignored;
    };
    if needs_second_fix(&tidied) && term.hits < 2 {
        TermStatus::Learning
    } else {
        TermStatus::Active
    }
}

/// A file name or path ("./app_arm64.deb", "src/main.rs") is something
/// typed once, not a word the person says. One learned from a pasted command
/// was then written into meeting transcripts.
fn is_file_or_path(text: &str) -> bool {
    // Not "js": Node.js and Next.js are names people say.
    const EXTENSIONS: &[&str] = &[
        "deb", "dmg", "exe", "msi", "rpm", "snap", "zip", "gz", "tar", "json", "toml", "yml",
        "yaml", "md", "txt", "log", "csv", "pdf", "doc", "docx", "xlsx", "pptx", "png", "jpg",
        "jpeg", "gif", "svg", "mp3", "mp4", "wav", "rs", "ts", "tsx", "jsx", "py", "sh", "html",
        "css", "gguf", "bin",
    ];
    text.split_whitespace().any(|word| {
        let word = word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'']);
        word.contains('\\')
            || ["./", "../", "~/"].iter().any(|start| word.starts_with(start))
            || (word.len() > 1 && word.starts_with('/'))
            || word.rsplit_once('.').is_some_and(|(name, extension)| {
                !name.is_empty() && EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
            })
    })
}

/// Only days, months, times and numbers ("Thursday", "10", "five lakh").
fn is_when_or_how_many(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february",
        "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
        "today", "tomorrow", "yesterday", "tonight", "morning", "afternoon", "evening", "night", "noon",
        "midnight", "am", "pm", "day", "days", "week", "weeks", "month", "months", "year", "years", "hour",
        "hours", "minute", "minutes", "zero", "one", "two", "three", "four", "five", "six", "seven", "eight",
        "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen",
        "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
        "hundred", "thousand", "lakh", "lakhs", "crore", "crores", "million", "billion", "percent", "first",
        "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
    ];
    /// What may follow a figure: "5pm", "3rd", "10k".
    const ENDINGS: &[&str] = &["", "am", "pm", "st", "nd", "rd", "th", "k", "m"];

    let mut words = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).peekable();
    words.peek().is_some()
        && words.all(|word| {
            let word = word.to_lowercase();
            let letters = word.trim_start_matches(|c: char| c.is_ascii_digit());
            WORDS.contains(&word.as_str()) || (letters.len() < word.len() && ENDINGS.contains(&letters))
        })
}

pub fn learnable(candidate: &CorrectionCandidate) -> bool {
    if is_file_or_path(&candidate.intended) {
        return false;
    }
    // "Thursday" made "Friday" is another day, not a word heard wrong.
    if is_when_or_how_many(&candidate.heard) && is_when_or_how_many(&candidate.intended) {
        return false;
    }
    let letters = |text: &str| -> Vec<char> {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let (heard, intended) = (letters(&candidate.heard), letters(&candidate.intended));
    if heard.len() < 2 || intended.len() < 2 {
        return false;
    }
    if heard == intended {
        // Only spacing changed: words run together or split apart ("note
        // taker" to "NoteTaker") is a term; a change of case alone is not.
        let words = |text: &str| text.split_whitespace().count();
        return words(&candidate.heard) != words(&candidate.intended);
    }
    // "Clothing" made "Clothing668" is a number typed after the word, not a
    // word heard wrong.
    if intended.starts_with(&heard) && intended[heard.len()..].iter().all(char::is_ascii_digit) {
        return false;
    }
    let distance = edit_distance(&heard, &intended);
    let similar = (distance as f32) <= heard.len().max(intended.len()) as f32 * 0.5;

    let looks_like_a_term = candidate
        .intended
        .chars()
        .skip(1)
        .any(|c| c.is_uppercase() || c.is_ascii_digit() || "/.-_+#&".contains(c));
    similar || (looks_like_a_term && intended.len() >= 2)
}

pub(crate) fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current.push((previous[j] + cost).min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[b.len()]
}

/// Longest word runs that differ between the engine output and the user's edit.
///
/// Suggestions only — nothing is learned without confirmation. Blind diffing
/// would absorb rephrasings and typos as vocabulary and poison the dictionary,
/// so candidates are deliberately narrow:
///
/// * bounded length, because a rewritten sentence is editing, not a term
/// * both sides non-empty, so pure insertions and deletions are ignored
/// * unchanged when the two sides differ only in case or punctuation
pub fn correction_candidates(original: &str, edited: &str) -> Vec<CorrectionCandidate> {
    /// A term is a few words at most; anything longer is a rewrite.
    const MAX_RUN_WORDS: usize = 4;

    let old_words: Vec<&str> = original.split_whitespace().collect();
    let new_words: Vec<&str> = edited.split_whitespace().collect();

    // Common prefix and suffix, so only the changed middle is considered.
    let mut start = 0usize;
    while start < old_words.len()
        && start < new_words.len()
        && normalize(old_words[start]) == normalize(new_words[start])
    {
        start += 1;
    }

    let mut old_end = old_words.len();
    let mut new_end = new_words.len();
    while old_end > start
        && new_end > start
        && normalize(old_words[old_end - 1]) == normalize(new_words[new_end - 1])
    {
        old_end -= 1;
        new_end -= 1;
    }

    let heard = old_words[start..old_end].join(" ");
    let intended = new_words[start..new_end].join(" ");

    if heard.trim().is_empty() || intended.trim().is_empty() {
        return Vec::new();
    }
    if old_end - start > MAX_RUN_WORDS || new_end - start > MAX_RUN_WORDS {
        return Vec::new();
    }
    if normalize(&heard) == normalize(&intended) {
        return Vec::new();
    }

    vec![CorrectionCandidate { heard, intended }]
}

/// Every fix in an edited line, where several words may have been put right:
/// the words are lined up, and each run that differs is one. Empty when the
/// line was rewritten rather than corrected.
pub fn line_corrections(original: &str, edited: &str) -> Vec<CorrectionCandidate> {
    const MAX_RUN_WORDS: usize = 4;
    const MAX_WORDS: usize = 600;

    let (old, new): (Vec<&str>, Vec<&str>) =
        (original.split_whitespace().collect(), edited.split_whitespace().collect());
    if old.is_empty() || new.is_empty() || old.len() > MAX_WORDS || new.len() > MAX_WORDS {
        return Vec::new();
    }
    let same = |i: usize, j: usize| normalize(old[i]) == normalize(new[j]);
    // The most words the rests of both lines share, from each pair of places.
    let mut shared = vec![vec![0u16; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            shared[i][j] =
                if same(i, j) { shared[i + 1][j + 1] + 1 } else { shared[i + 1][j].max(shared[i][j + 1]) };
        }
    }
    if old.len() > MAX_RUN_WORDS && usize::from(shared[0][0]) * 2 < old.len() {
        return Vec::new();
    }

    let mut found = Vec::new();
    let mut add = |heard: &[&str], intended: &[&str]| {
        let fits = |words: &[&str]| (1..=MAX_RUN_WORDS).contains(&words.len());
        if fits(heard) && fits(intended) {
            let trim = |words: &[&str]| {
                words.join(" ").trim_matches(|c: char| !c.is_alphanumeric() && !"/@#+".contains(c)).to_string()
            };
            let candidate = CorrectionCandidate { heard: trim(heard), intended: trim(intended) };
            if !candidate.heard.is_empty() && !candidate.intended.is_empty() && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    };
    let (mut i, mut j) = (0, 0);
    let (mut from_i, mut from_j) = (0, 0);
    while i < old.len() && j < new.len() {
        if same(i, j) {
            add(&old[from_i..i], &new[from_j..j]);
            (i, j) = (i + 1, j + 1);
            (from_i, from_j) = (i, j);
        } else if shared[i + 1][j] >= shared[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    add(&old[from_i..], &new[from_j..]);
    found
}

/// Lowercased with surrounding punctuation stripped, so "Supabase," and
/// "supabase" compare equal.
fn normalize(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_pass_runs_only_when_marks_may_be_needed() {
        assert!(may_need_marks("She said we need the slides by Tuesday."));
        assert!(may_need_marks("Great job everyone, we finally did it."));
        assert!(!may_need_marks("Ship the Tauri build today and tell the team."));
        assert!(!may_need_marks("Send the notes to the whole team before lunch."));
    }

    #[test]
    fn a_word_already_written_in_full_is_not_added_to_again() {
        let term = |heard: &str, intended: &str| LearnedTerm {
            heard: heard.into(),
            intended: intended.into(),
            hits: 1,
            manual: true,
        };
        let learned = [
            term("acme cloud", "AcmeCloud.ai"),
            term("statement of work", "Statement of Work (SoW)"),
        ];
        let fix = |text: &str| apply_learned_terms(text, &learned);
        assert_eq!(fix("AcmeCloud.ai is live"), "AcmeCloud.ai is live");
        assert_eq!(fix("acmecloud.ai is live"), "AcmeCloud.ai is live");
        assert_eq!(fix("acme cloud is live"), "AcmeCloud.ai is live");
        assert_eq!(fix("Sign the Statement of Work (SoW) today"), "Sign the Statement of Work (SoW) today");
        assert_eq!(fix("Sign the statement of work today"), "Sign the Statement of Work (SoW) today");
        // A word that only starts the same way is still replaced.
        assert_eq!(
            replace_whole_words_counted("go to the shop", "go", "go to"),
            ("go to the shop".to_string(), 0)
        );
        assert_eq!(
            replace_whole_words_counted("go together", "go", "go to"),
            ("go to together".to_string(), 1)
        );
    }

    #[test]
    fn file_names_and_paths_are_never_learned() {
        let learns = |heard: &str, intended: &str| {
            learnable(&CorrectionCandidate { heard: heard.into(), intended: intended.into() })
        };
        assert!(!learns("./example", "./Example_2.0_arm64.deb"));
        assert!(!learns("main dot rs", "src/main.rs"));
        assert!(!learns("read me", "README.md"));
        assert!(!learns("downloads", "~/Downloads"));
        assert!(learns("CACD", "CI/CD"));
        assert!(learns("node js", "Node.js"));
        assert!(learns("AcmeClaud.ai", "AcmeCloud.ai"));
    }

    #[test]
    fn a_number_typed_after_a_word_is_not_learned() {
        let learns = |heard: &str, intended: &str| {
            learnable(&CorrectionCandidate { heard: heard.into(), intended: intended.into() })
        };
        assert!(!learns("Clothing", "Clothing668"));
        assert!(!learns("Clothing", "Clothing 668"));
        assert!(!learns("order", "order 42."));
        assert!(learns("Jemma", "Gemma"));
        assert!(learns("Clothing", "Clothings"));
    }

    #[test]
    fn another_day_or_number_is_not_a_spelling() {
        let learns = |heard: &str, intended: &str| {
            learnable(&CorrectionCandidate { heard: heard.into(), intended: intended.into() })
        };
        for (heard, intended) in [
            ("Thursday", "Friday"),
            ("Thursday,", "Friday."),
            ("June", "July"),
            ("10", "15"),
            ("3:30", "4:30"),
            ("5pm", "6pm"),
            ("fifteen", "50"),
            ("two weeks", "three weeks"),
            ("13th", "30th"),
        ] {
            assert!(!learns(heard, intended), "{heard} -> {intended}");
        }
        // Names and terms with a number or a day in them still are.
        for (heard, intended) in [("one plus", "OnePlus"), ("mp 3", "MP3"), ("h 264", "H.264"), ("mundey", "Monday")] {
            assert!(learns(heard, intended), "{heard} -> {intended}");
        }
        // One learned before this rule is no longer used.
        let old = LearnedTerm { heard: "Thursday".into(), intended: "Friday".into(), hits: 3, manual: false };
        assert_eq!(term_status(&old), TermStatus::Ignored);
    }

    #[test]
    fn every_fix_in_a_line_is_found() {
        let fixes = |original: &str, edited: &str| -> Vec<(String, String)> {
            line_corrections(original, edited).into_iter().map(|fix| (fix.heard, fix.intended)).collect()
        };
        let pair = |heard: &str, intended: &str| (heard.to_string(), intended.to_string());
        assert_eq!(
            fixes(
                "Maybe keerty will join, and the backend runs on super base, right?",
                "Maybe Keerthi will join, and the backend runs on Supabase, right?"
            ),
            [pair("keerty", "Keerthi"), pair("super base", "Supabase")]
        );
        assert_eq!(fixes("Laudio.", "Loudio."), [pair("Laudio", "Loudio")]);
        // Words only added or taken out, marks and capitals teach nothing.
        assert!(fixes("we meet on monday", "We meet on Monday, at ten.").is_empty());
        assert!(fixes("um we meet on Monday", "we meet on Monday").is_empty());
        // Another sentence altogether.
        assert!(fixes("the plan is ready for the client today", "please call Asha about her invoice tomorrow").is_empty());
        assert!(fixes("", "Hello").is_empty());
    }

    #[test]
    fn video_sign_offs_are_left_out_of_notes() {
        // All written over a silent microphone in real meetings, December 2026.
        for made_up in [
            "Thanks for watching, please subscribe and hit that like button.",
            "So, this is the end of this video. Thank you for watching. Please subscribe if you like this video. Thank you.",
            "Well, that's it for today's video, thanks for watching and I'll see you in the next one!",
            "Thank you for watching this video, don't forget to like, share and subscribe.",
            "Www.subsedit.com.",
        ] {
            assert_eq!(drop_sign_offs(made_up), "", "{made_up}");
        }
        assert_eq!(drop_sign_offs("And grow. This is the end of this video."), "And grow.");
        for said in [
            "Thank you. Bye.",
            "They can subscribe for a year, or only file one application.",
            "The next video is about the price.",
            "Thanks for watching the demo with us, any questions?",
        ] {
            assert_eq!(drop_sign_offs(said), said);
        }
    }

    #[test]
    fn a_fix_is_added_or_counted_again() {
        let mut terms = Vec::new();
        merge_learned(&mut terms, "Quen", "Qwen");
        merge_learned(&mut terms, "quen", "Qwen");
        assert_eq!((terms.len(), terms[0].hits), (1, 2));
        merge_learned(&mut terms, "Quen", "Kwen");
        assert_eq!((terms[0].intended.as_str(), terms[0].hits), ("Kwen", 1));
        merge_learned(&mut terms, "Tori", "Tauri");
        assert_eq!(terms.len(), 2);
    }

    #[test]
    fn a_dictation_whisper_wrote_in_capitals_is_calmed() {
        let terms = vec!["REA".to_string(), "PatentProtector.ai".to_string()];
        // From the user's History, 2026-12-07.
        assert_eq!(calm_capitals("SHIP THE TOWERY BUILD TODAY.", &terms), "ship the towery build today.");
        assert_eq!(
            calm_capitals("I THINK REA SHOULD CHECK PATENTPROTECTOR.AI, I'M SURE.", &terms),
            "I think REA should check PatentProtector.ai, I'm sure."
        );
        // Ordinary text and short acronyms stay.
        for said in ["Ask REA and the AI team about the API.", "OK, done.", "Send the PDF to HR."] {
            assert_eq!(calm_capitals(said, &terms), said);
        }
    }

    #[test]
    fn a_word_whisper_looped_on_is_kept_once() {
        // From the user's History, 2026-12-07, for a short "done, but".
        assert_eq!(drop_word_loops("Done, done, done, done, done, done, done, done, done."), "Done.");
        assert_eq!(drop_word_loops("Okay send it send it send it send it now"), "Okay send it now");
        // What people say twice or three times stays.
        for said in [
            "No, no, no.",
            "very, very much changes",
            "okay, why you should join, okay, why you should join",
            "Ha ha ha.",
        ] {
            assert_eq!(drop_word_loops(said), said);
        }
    }

    #[test]
    fn a_sentence_whisper_wrote_twice_is_kept_once() {
        // Whisper's output for one Hindi phrase, 2026-12-06.
        let twice = "आज हमे वेबिनार पेज पर काम करना है, और सारिब तेमपलिप तयार करने है.अज हमें वेबिनार पेच पर काम करना है, और सारिब तेमपलिप तयार करने है.";
        assert_eq!(
            drop_repeated_sentences(twice),
            "आज हमे वेबिनार पेज पर काम करना है, और सारिब तेमपलिप तयार करने है."
        );
        let english = "Send the notes to the whole team. Send the notes to the whole team. Then check the icons.";
        assert_eq!(drop_repeated_sentences(english), "Send the notes to the whole team. Then check the icons.");
        // What people really say twice, and what only looks alike, stays.
        for said in [
            "Okay. Okay.",
            "Yes, send it. Yes, send it.",
            "Test it on the cloud as well. Test the input while staying in the cloud as well.",
            "Version 2.5 is out. It works.",
        ] {
            assert_eq!(drop_repeated_sentences(said), said);
        }
    }

    fn term(heard: &str, intended: &str, hits: u32) -> LearnedTerm {
        LearnedTerm {
            manual: false,
            heard: heard.into(),
            intended: intended.into(),
            hits,
        }
    }

    #[test]
    fn builds_a_prompt_from_both_sources() {
        let prompt =
            build_initial_prompt("Tauri\nAppStream", &[term("super base", "Supabase", 3)]).unwrap();
        assert!(prompt.starts_with("Technical vocabulary: "));
        assert!(prompt.contains("Supabase"));
        assert!(prompt.contains("Tauri"));
        assert!(prompt.ends_with('.'));
    }

    #[test]
    fn no_vocabulary_means_no_prompt_flag() {
        assert!(build_initial_prompt("", &[]).is_none());
        assert!(build_initial_prompt("   \n  ,  ", &[]).is_none());
    }

    #[test]
    fn ranks_most_corrected_terms_first() {
        let learned = vec![
            term("see eye see dee", "CI/CD", 9),
            term("flat pack", "Flatpak", 2),
        ];
        let terms = vocabulary_terms("Zzz", &learned);
        assert_eq!(terms[0], "CI/CD", "most-confirmed term must rank first");
        assert_eq!(terms[1], "Flatpak");
        assert_eq!(
            terms[2], "Zzz",
            "manual entries rank after proven corrections"
        );
    }

    #[test]
    fn drops_lowest_ranked_terms_when_over_budget() {
        let learned: Vec<LearnedTerm> = (0..200)
            .map(|i| term(&format!("h{i}"), &format!("Term{i:03}"), 500 - i))
            .collect();
        let prompt = build_initial_prompt("", &learned).unwrap();
        assert!(
            prompt.len() <= PROMPT_CHAR_BUDGET,
            "prompt exceeded the budget"
        );
        // Highest-hit term survives; the tail is what gets cut.
        assert!(prompt.contains("Term000"));
        assert!(!prompt.contains("Term199"));
    }

    #[test]
    fn deduplicates_case_insensitively() {
        let terms = vocabulary_terms("supabase\nSUPABASE", &[term("x", "Supabase", 1)]);
        assert_eq!(
            terms
                .iter()
                .filter(|t| t.eq_ignore_ascii_case("supabase"))
                .count(),
            1
        );
    }

    #[test]
    fn corrects_whole_words_only() {
        let learned = vec![term("super base", "Supabase", 1)];
        assert_eq!(
            apply_learned_terms("I use super base for auth", &learned),
            "I use Supabase for auth"
        );
        // Case-insensitive match, canonical replacement.
        assert_eq!(
            apply_learned_terms("Super Base rocks", &learned),
            "Supabase rocks"
        );
    }

    #[test]
    fn never_rewrites_inside_a_larger_word() {
        // A rule this broad is only ever one the person added.
        let mut base = term("base", "Supabase", 1);
        base.manual = true;
        let learned = vec![base];
        assert_eq!(
            apply_learned_terms("the codebase and database", &learned),
            "the codebase and database",
            "substring matches must not fire"
        );
        assert_eq!(
            apply_learned_terms("the base layer", &learned),
            "the Supabase layer"
        );
    }

    #[test]
    fn longer_corrections_win_over_overlapping_shorter_ones() {
        let learned = vec![term("super", "Super", 1), term("super base", "Supabase", 1)];
        assert_eq!(
            apply_learned_terms("super base is up", &learned),
            "Supabase is up"
        );
    }

    #[test]
    fn rewording_and_one_off_word_swaps_are_not_used() {
        let status = |heard: &str, intended: &str, hits: u32| term_status(&term(heard, intended, hits));
        // The entries a real Dictionary had picked up.
        assert_eq!(status("why are the", "via the", 1), TermStatus::Ignored);
        assert_eq!(status("Cloud", "Claude", 1), TermStatus::Learning);
        assert_eq!(status("spicing", "pricing", 1), TermStatus::Learning);
        assert_eq!(status("Whisper", "Wisper", 1), TermStatus::Learning);
        assert_eq!(status("The Atonic", "The Attorney", 1), TermStatus::Learning);
        // Made twice, a word swap is used.
        assert_eq!(status("Cloud", "Claude", 2), TermStatus::Active);
        // Clear terms are used at once.
        assert_eq!(status("super base", "supabase", 1), TermStatus::Active);
        assert_eq!(status("note taker", "NoteTaker", 1), TermStatus::Active);
        assert_eq!(status("Ria Skills", "REA Skills", 1), TermStatus::Active);
        assert_eq!(status("whisper flow", "Wisper flow", 1), TermStatus::Active);
        assert_eq!(status("CACD", "CI/CD", 1), TermStatus::Active);
        // What the person adds themselves is trusted.
        let mut manual = term("Cloud", "Claude", 1);
        manual.manual = true;
        assert_eq!(term_status(&manual), TermStatus::Active);
        // Unused corrections change nothing and are not given to the engine.
        let learned = [term("spicing", "pricing", 1), term("super base", "Supabase", 1)];
        assert_eq!(apply_learned_terms("the spicing on super base", &learned), "the spicing on Supabase");
        assert_eq!(vocabulary_terms("", &learned), vec!["Supabase".to_string()]);
    }

    #[test]
    fn only_mishearings_are_learned_not_rewording() {
        let case = |heard: &str, intended: &str| {
            learnable(&CorrectionCandidate { heard: heard.into(), intended: intended.into() })
        };
        assert!(case("Laudio", "Loudio"));
        assert!(case("flat pack", "Flatpak"));
        assert!(case("CACD", "CI/CD"));
        assert!(case("super base", "Supabase"));
        assert!(case("Riya", "Priya"));
        // Rewording is editing, not a mishearing.
        assert!(!case("send", "email"));
        assert!(!case("quickly", "soon"));
        assert!(!case("Send", "Email"));
        assert!(!case("a", "an"));
    }

    #[test]
    fn suggests_the_term_the_user_actually_fixed() {
        let got = correction_candidates(
            "I will use super base for the backend",
            "I will use Supabase for the backend",
        );
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].heard, "super base");
        assert_eq!(got[0].intended, "Supabase");
    }

    #[test]
    fn suggests_nothing_for_a_rewrite() {
        // A reworded sentence is editing, not a vocabulary correction.
        let got = correction_candidates(
            "the release details are not written anywhere at all",
            "I could not find any release notes on the published page",
        );
        assert!(got.is_empty(), "a rewrite must not become vocabulary");
    }

    #[test]
    fn ignores_pure_insertions_and_deletions() {
        assert!(correction_candidates("run the pipeline", "run the pipeline now").is_empty());
        assert!(correction_candidates("run the whole pipeline", "run the pipeline").is_empty());
    }

    #[test]
    fn ignores_punctuation_and_case_only_edits() {
        assert!(correction_candidates("we use supabase", "we use Supabase.").is_empty());
    }

    #[test]
    fn handles_identical_text() {
        assert!(correction_candidates("nothing changed", "nothing changed").is_empty());
    }

    #[test]
    fn finds_the_real_misrecognitions_from_the_recorded_sample() {
        // Both taken from an actual Loudio transcript of the maintainer's voice.
        let flatpak = correction_candidates(
            "the snap store or any flat pack that I have opened",
            "the snap store or any Flatpak that I have opened",
        );
        assert_eq!(flatpak[0].intended, "Flatpak");

        let cicd = correction_candidates(
            "published the package yet from the CACD pipeline",
            "published the package yet from the CI/CD pipeline",
        );
        assert_eq!(cicd[0].heard, "CACD");
        assert_eq!(cicd[0].intended, "CI/CD");
    }

    #[test]
    fn leaves_text_untouched_without_learned_terms() {
        assert_eq!(
            apply_learned_terms("nothing to do here", &[]),
            "nothing to do here"
        );
    }

    #[test]
    fn a_trigger_inside_a_sentence_is_replaced() {
        let snippets = vec![crate::models::Snippet {
            trigger: "my email".into(),
            expansion: "me@example.com".into(),
        }];
        assert_eq!(
            apply_snippets("Send it to my email please.", &snippets),
            "Send it to me@example.com please."
        );
    }

    #[test]
    fn a_trigger_said_alone_drops_the_added_punctuation() {
        let snippets = vec![crate::models::Snippet {
            trigger: "my email address".into(),
            expansion: "me@example.com".into(),
        }];
        assert_eq!(apply_snippets("My email address.", &snippets), "me@example.com");
        assert_eq!(apply_snippets("my email address", &snippets), "me@example.com");
    }

    #[test]
    fn the_longer_trigger_wins_when_two_overlap() {
        let snippets = vec![
            crate::models::Snippet { trigger: "my email".into(), expansion: "SHORT".into() },
            crate::models::Snippet { trigger: "my email address".into(), expansion: "LONG".into() },
        ];
        assert_eq!(apply_snippets("My email address.", &snippets), "LONG");
    }

    #[test]
    fn empty_triggers_and_expansions_are_ignored() {
        let snippets = vec![
            crate::models::Snippet { trigger: " ".into(), expansion: "x".into() },
            crate::models::Snippet { trigger: "hello".into(), expansion: String::new() },
        ];
        assert_eq!(apply_snippets("hello there", &snippets), "hello there");
    }

    #[test]
    fn light_tidy_removes_fillers_and_doubled_words() {
        assert_eq!(
            tidy_light("um so can you send me the the report by uh friday afternoon thanks"),
            "So can you send me the report by friday afternoon thanks"
        );
    }

    #[test]
    fn light_tidy_keeps_the_punctuation_around_a_filler() {
        assert_eq!(tidy_light("Hey Sam, um, I wanted to ask."), "Hey Sam, I wanted to ask.");
        assert_eq!(tidy_light("That is all, uh."), "That is all.");
        assert_eq!(tidy_light("Um, hello there."), "Hello there.");
    }

    #[test]
    fn light_tidy_leaves_real_repeats_and_numbers_alone() {
        assert_eq!(tidy_light("he had had enough"), "He had had enough");
        assert_eq!(tidy_light("I said that that is fine"), "I said that that is fine");
        assert_eq!(tidy_light("call 55 55 now"), "Call 55 55 now");
    }

    #[test]
    fn light_tidy_does_not_touch_words_that_only_contain_a_filler() {
        assert_eq!(tidy_light("the umbrella is here"), "The umbrella is here");
        assert_eq!(tidy_light("her herb garden"), "Her herb garden");
    }

    #[test]
    fn light_tidy_of_nothing_is_nothing() {
        assert_eq!(tidy_light(""), "");
        assert_eq!(tidy_light("um uh"), "");
    }

    #[test]
    fn finishing_text_follows_the_chosen_level() {
        let mut settings: crate::models::AppSettings = serde_json::from_str(
            r#"{"profileId":"p","language":"auto","task":"transcribe","autoCopy":false,
                "temperature":0.0,"beamSize":5}"#,
        )
        .unwrap();
        // Exact keeps every word; like every tone it ends with a sentence.
        assert_eq!(finish_text("um hello hello", &settings), "Um hello hello.");
        settings.cleanup_level = "light".into();
        assert_eq!(finish_text("um hello hello", &settings), "Hello.");
    }

    #[test]
    fn light_tidy_does_not_merge_across_sentences() {
        assert_eq!(tidy_light("I said no. No way."), "I said no. No way.");
        assert_eq!(tidy_light("Thank you. You are welcome"), "Thank you. You are welcome");
        assert_eq!(tidy_light("no, no, that is wrong"), "No, no, that is wrong");
        assert_eq!(tidy_light("very very good, bye bye"), "Very very good, bye bye");
    }

    #[test]
    fn saved_text_is_not_changed_by_the_light_clean_up() {
        let mut settings: crate::models::AppSettings = serde_json::from_str(
            r#"{"profileId":"p","language":"auto","task":"transcribe","autoCopy":false,
                "temperature":0.0,"beamSize":5,"cleanupLevel":"light",
                "snippets":[{"trigger":"my email","expansion":"john@x.com\nSecond line, um"}]}"#,
        )
        .unwrap();
        assert_eq!(
            finish_text("Send it to my email", &settings),
            "Send it to john@x.com\nSecond line, um"
        );
        settings.cleanup_level = "exact".into();
        assert_eq!(
            finish_text("Send it to my email", &settings),
            "Send it to john@x.com\nSecond line, um"
        );
    }

    #[test]
    fn a_trigger_survives_punctuation_and_capitals() {
        let snippets = vec![
            crate::models::Snippet { trigger: "my email address".into(), expansion: "me@example.com".into() },
            crate::models::Snippet { trigger: "my work email address".into(), expansion: "me@work.ai".into() },
        ];
        assert_eq!(apply_snippets("Send it to my work, email address, today.", &snippets), "Send it to me@work.ai, today.");
        assert_eq!(apply_snippets("Send it to My Work Email Address.", &snippets), "Send it to me@work.ai");
        assert_eq!(apply_snippets("My work email address?", &snippets), "me@work.ai");
        assert_eq!(apply_snippets("Mail my email address\nthen my work email address", &snippets), "Mail me@example.com\nthen me@work.ai");
        // Not the trigger: left alone.
        assert_eq!(apply_snippets("I will check my work email later.", &snippets), "I will check my work email later.");
        assert!(has_snippet_trigger("send it to my work email address", &snippets));
        assert!(!has_snippet_trigger("check my work email", &snippets));
    }

    #[test]
    fn one_snippet_covers_the_same_words_with_address_after() {
        let snippets = vec![crate::models::Snippet { trigger: "my work email".into(), expansion: "me@work.ai".into() }];
        assert_eq!(apply_snippets("Send it to my work email address.", &snippets), "Send it to me@work.ai");
        assert_eq!(apply_snippets("Send it to my work email, please.", &snippets), "Send it to me@work.ai, please.");
        assert_eq!(apply_snippets("My work email address", &snippets), "me@work.ai");
        // Only that one word: the next ones stay.
        assert_eq!(apply_snippets("my work email address book", &snippets), "me@work.ai book");
    }

    #[test]
    fn one_snippets_text_is_never_rewritten_by_another_trigger() {
        let snippets = vec![
            crate::models::Snippet { trigger: "alpha".into(), expansion: "beta here".into() },
            crate::models::Snippet { trigger: "beta".into(), expansion: "GAMMA".into() },
        ];
        assert_eq!(apply_snippets("say alpha", &snippets), "say beta here");
        assert_eq!(apply_snippets("say beta", &snippets), "say GAMMA");
    }

    #[test]
    fn a_lower_case_term_is_capitalised_only_at_a_sentence_start() {
        // A one-word swap is used once it has been made twice.
        let learned = vec![term("lowdio", "loudio", 2), term("i phone", "iPhone", 1)];
        assert_eq!(
            apply_learned_terms("Lowdio is ready. I use lowdio daily on my i phone.", &learned),
            "Loudio is ready. I use loudio daily on my iPhone."
        );
        // Capitals as saved are kept even mid-sentence.
        assert_eq!(apply_learned_terms("i phone first", &learned), "iPhone first");
    }

    #[test]
    fn a_space_goes_between_earlier_text_and_new_dictation() {
        assert!(needs_space_before(Some('.'), "Hi there"));
        // Spoken punctuation, including what the engine half-converted.
        assert_eq!(apply_spoken_punctuation("Hello comma how are you question mark."), "Hello, how are you?");
        assert_eq!(apply_spoken_punctuation("Hello, comma, how are you?"), "Hello, how are you?");
        assert_eq!(
            apply_spoken_punctuation("Open quote this is final close quote he told me"),
            "\"This is final\" he told me"
        );
        assert_eq!(apply_spoken_punctuation("great job exclamation mark see you"), "great job! See you");
        assert_eq!(apply_spoken_punctuation("The trial period ends soon"), "The trial period ends soon");
        assert_eq!(apply_spoken_punctuation("That is all period"), "That is all.");
        assert_eq!(apply_spoken_punctuation("The colon is part of the gut"), "The colon is part of the gut");
        // Light's punctuation carried onto Exact's own words.
        assert_eq!(
            transfer_punctuation(
                "Um so can you send me the the report by uh Friday afternoon, no wait, Thursday morning at 10, and copy priya on it thanks.",
                "So, can you send me the report by Friday afternoon? No, wait, Thursday morning at 10, and copy Priya on it, thanks."
            )
            .as_deref(),
            Some("Um so, can you send me the the report by uh Friday afternoon? No, wait, Thursday morning at 10, and copy Priya on it, thanks.")
        );
        assert_eq!(transfer_punctuation("hello there friend", "Hello, there."), None);
        // Sentences finished in every tone.
        assert_eq!(finish_sentences("we meet on monday and i will bring it"), "We meet on Monday and I will bring it.");
        assert_eq!(finish_sentences("Done. then we go,"), "Done. Then we go.");
        assert_eq!(finish_sentences("Is it ready?"), "Is it ready?");
        assert_eq!(finish_sentences("Thanks\nsee you"), "Thanks\nSee you.");
        assert_eq!(finish_sentences("first point\n"), "First point.\n");
        assert_eq!(finish_sentences("\"This is final\""), "\"This is final\"");
        assert_eq!(finish_sentences("you may go in march"), "You may go in march.");
        // Lines made up over silence go; the same words said earlier stay.
        assert_eq!(
            drop_invented_outro(
                "We can hide the app and go back into the app. That's it for this video. Thank you so much for watching. I'll see you in the next video. Bye!"
            ),
            "We can hide the app and go back into the app."
        );
        assert_eq!(drop_invented_outro("Thanks for watching!"), "");
        // The vocabulary hint read back over silence, and noise words.
        let terms: Vec<String> = ["pricing", "The Attorney", "Wisper flow", "REA Skills", "via the", "supabase"]
            .iter()
            .map(|t| t.to_string())
            .collect();
        assert_eq!(
            drop_prompt_echo(
                "The Attorney, Wisper flow, pricing, supabase, via the. REA Skills, The Attorney, Wisper flow, pricing, supabase, via the. ప్ల్ల్ల్ల్ల్ల్. Make this shorter man.",
                &terms
            ),
            "Make this shorter man."
        );
        // A real list that happens to use the terms is kept when it says more.
        assert_eq!(
            drop_prompt_echo("We compared pricing, Supabase and Firebase.", &terms),
            "We compared pricing, Supabase and Firebase."
        );
        assert_eq!(drop_prompt_echo("Okay. Sounds good!", &terms), "Okay. Sounds good!");
        // Instructions over selected text, and dictation that is not one.
        assert_eq!(edit_instruction("Make this shorter.").as_deref(), Some("Make this shorter"));
        assert_eq!(edit_instruction("Fix the grammar.").as_deref(), Some("Fix the grammar"));
        assert_eq!(edit_instruction("Translate to Spanish.").as_deref(), Some("Translate to Spanish"));
        assert_eq!(edit_instruction("Summarize.").as_deref(), Some("Summarize"));
        assert_eq!(
            edit_instruction("Could you please fix the spelling?").as_deref(),
            Some("Could you please fix the spelling")
        );
        assert_eq!(edit_instruction("Please make it more formal.").as_deref(), Some("Please make it more formal"));
        assert_eq!(
            edit_instruction("Loudio, write it as a friendly reply.").as_deref(),
            Some("write it as a friendly reply")
        );
        assert_eq!(edit_instruction("Fix the bug in login before Friday."), None);
        assert_eq!(edit_instruction("Make sure Priya gets the invite."), None);
        assert_eq!(edit_instruction("Thanks, see you tomorrow."), None);
        assert_eq!(edit_instruction("Loudio."), None);
        assert_eq!(drop_invented_outro("Okay, bye."), "Okay, bye.");
        for kept in [
            "Thanks for watching the kids. Bye.",
            "I'll send you this video tonight.",
            "Subscribe to the newsletter first, then we send the invite.",
        ] {
            assert_eq!(drop_invented_outro(kept), kept);
        }
        let none: [String; 0] = [];
        let names = ["Priya".to_string(), "Loudio".to_string()];
        // A new sentence after a full stop: a space, and the capital stays.
        assert_eq!(fit_to_context("Hi there.", "That was better.", "", &none), " Hi there.");
        // In the middle of a sentence: a small letter.
        assert_eq!(fit_to_context("Before Friday.", "Send the plan", "", &none), " before Friday.");
        assert_eq!(fit_to_context("And more.", "apples, pears,", "", &none), " and more.");
        // Names, "I" and acronyms keep their capitals.
        assert_eq!(fit_to_context("Priya will send it.", "I think", "", &names), " Priya will send it.");
        assert_eq!(fit_to_context("I agree.", "Honestly", "", &none), " I agree.");
        assert_eq!(fit_to_context("API keys.", "the", "", &none), " API keys.");
        assert_eq!(fit_to_context("Ravi said so.", "Ask Ravi and", "", &none), " Ravi said so.");
        assert_eq!(fit_to_context("The numbers.", "The report and", "", &none), " the numbers.");
        assert_eq!(fit_to_context("Monday works.", "I think", "", &none), " Monday works.");
        // At the start of the field or a new line: a capital, no space.
        assert_eq!(fit_to_context("hello there.", "", "", &none), "Hello there.");
        assert_eq!(fit_to_context("hello.", "Dear team,\n", "", &none), "Hello.");
        // Inserted before more of the sentence: no full stop, a space after.
        assert_eq!(fit_to_context("Really.", "It is ", "good news.", &none), "really ");
        assert_eq!(fit_to_context("Today.", "We ship", ", then rest.", &none), " today");
        // The rewrite ended the sentence before the cursor, but it goes on.
        assert_eq!(fit_to_context(". With everyone.", "We start at ten", " in the hall.", &none), " with everyone");
        assert_eq!(fit_to_context(". We start soon.", "Come at ten", "", &none), ". We start soon.");
        assert_eq!(fit_to_context(". We start soon.", "Come at ten", " Bring tea.", &none), ". We start soon.");
        // Pasted again somewhere else, there is no sentence to end.
        assert_eq!(fit_to_context(". We start soon.", "", "", &none), "We start soon.");
        assert_eq!(fit_to_context(". We start soon.", "Come at ten.", "", &none), " We start soon.");
        // Before a new sentence the full stop stays.
        assert_eq!(fit_to_context("Done.", "", "Next we test.", &none), "Done. ");
        assert!(needs_space_before(Some('d'), "and more"));
        assert!(!needs_space_before(Some(' '), "Hi"));
        assert!(!needs_space_before(Some('\n'), "Hi"));
        assert!(!needs_space_before(Some('('), "see below"));
        assert!(!needs_space_before(None, "Hi"));
        assert!(!needs_space_before(Some('d'), ", and more"));
    }

    #[test]
    fn a_dictation_that_goes_on_with_the_last_one_joins_it() {
        let joins = |last: &str, text: &str| marks_to_join(last, text).map(str::len);
        for text in [
            "Because the office is closed on Friday.",
            "And tell the whole team about it.",
            "Which is too late for us.",
            "When you get back to the office.",
            "At the Bandra office with Rahul and Meera.",
            "To make sure they are ready.",
        ] {
            assert_eq!(joins("The meeting is on Monday.", text), Some(1), "{text}");
        }
        // Stopped halfway, whatever comes next.
        assert_eq!(joins("I looked at the report and.", "The numbers are wrong."), Some(1));
        assert_eq!(joins("The meeting is on Monday, and...", "The contract is ready."), Some(3));
        assert_eq!(joins("I think we should…", "Wait."), Some("…".len()));

        for text in [
            "The contract is ready to sign.",
            "When you get there, call me.",
            "Which one do you want?",
            "And, by the way, thanks.",
            "On Monday we start.",
            "In March the numbers are wrong.",
            "For example, the login page.",
            "\nBecause it is ready.",
        ] {
            assert_eq!(joins("The meeting is on Monday.", text), None, "{text}");
        }
        assert_eq!(joins("Is it ready?", "Because we need it."), None);
        assert_eq!(joins("We close at 5 p.m.", "Because of the rain."), None);
        assert_eq!(joins("Bring pens, paper, etc.", "And the contract."), None);
        assert_eq!(joins("It costs 3.50.", "And that is cheap."), Some(1));
        assert_eq!(joins("", "And more."), None);
    }

    #[test]
    fn spoken_new_line_and_new_paragraph_break_the_text() {
        assert_eq!(
            apply_voice_commands("Thanks for the update. New line. Regards, Sudeepta"),
            "Thanks for the update.\nRegards, Sudeepta"
        );
        assert_eq!(
            apply_voice_commands("First point. New paragraph. second point."),
            "First point.\n\nSecond point."
        );
        assert_eq!(apply_voice_commands("Thanks, new line, bye"), "Thanks\nBye");
        // Said as part of a sentence, it stays.
        assert_eq!(
            apply_voice_commands("We launched a new line of products"),
            "We launched a new line of products"
        );
    }

    #[test]
    fn whispers_labels_for_silence_and_noise_are_removed() {
        assert_eq!(
            join_segments("and answering a few questions. [BLANK_AUDIO]"),
            "and answering a few questions."
        );
        assert_eq!(join_segments("[ Silence ] Hello (music) there"), "Hello there");
        // Dictated brackets that are not labels stay.
        assert_eq!(
            join_segments("Send it (by Friday) please"),
            "Send it (by Friday) please"
        );
        assert_eq!(join_segments("[BLANK_AUDIO]"), "");
        assert_eq!(join_segments("[humming] [train] okay [wind]"), "okay");
        assert_eq!(join_segments("*humming* send it ♪ now *sighs*"), "send it now");
        // A lone asterisk is dictated, not a label.
        assert_eq!(join_segments("rate it 5* please"), "rate it 5* please");
        assert_eq!(join_segments("an open ( bracket"), "an open ( bracket");
    }

    #[test]
    fn segments_are_joined_into_continuous_text() {
        let engine_output = " So what it opens is a good size window and\n then it gets compact.\n The upper bar\n is there.\n";
        assert_eq!(
            join_segments(engine_output),
            "So what it opens is a good size window and then it gets compact. The upper bar is there."
        );
        let settings = crate::models::AppSettings::defaults();
        assert_eq!(finish_text("one\ntwo\r\nthree", &settings), "One two three.");
    }

    #[test]
    fn a_snippets_line_breaks_survive_segment_joining() {
        let mut settings = crate::models::AppSettings::defaults();
        settings.snippets = vec![crate::models::Snippet {
            trigger: "sign off".into(),
            expansion: "Thanks,\nSudeepta".into(),
        }];
        assert_eq!(finish_text("Okay\n sign off", &settings), "Okay Thanks,\nSudeepta");
    }

    #[test]
    fn a_fix_for_a_phrase_also_catches_it_joined_or_hyphenated() {
        let learned = vec![term("super base", "Supabase", 1)];
        assert_eq!(
            apply_learned_terms("superbase, super-base and Super Base", &learned),
            "Supabase, Supabase and Supabase"
        );
        // Still whole words only.
        assert_eq!(apply_learned_terms("superbases", &learned), "superbases");
    }

    #[test]
    fn replacing_in_text_with_letters_that_change_length_when_lowercased_is_safe() {
        let learned = vec![LearnedTerm {
            heard: "super base".into(),
            intended: "Supabase".into(),
            hits: 1,
            manual: false,
        }];
        assert_eq!(
            apply_learned_terms("İstanbul uses super base", &learned),
            "İstanbul uses Supabase"
        );
        assert_eq!(apply_learned_terms("K is the Kelvin sign", &learned), "K is the Kelvin sign");
    }
}
