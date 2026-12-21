//! An answer as Loudio's own voice can say it. The voice says only the words
//! in its word lists and leaves out every other, so numbers and short forms
//! are written out as words, and each word it does not know is given a sound
//! made from the words it is built of.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use anyhow::Result;

/// Words the voice's lists lack, said the way Loudio says them.
const OWN: [(&str, &str); 1] = [("loudio", "l ˈ W d i O")];

/// Short forms the voice's lists lack.
const SHORT: [(&str, &str); 15] = [
    ("kb", "kilobytes"),
    ("mb", "megabytes"),
    ("gb", "gigabytes"),
    ("tb", "terabytes"),
    ("ghz", "gigahertz"),
    ("mhz", "megahertz"),
    ("jan", "January"),
    ("feb", "February"),
    ("apr", "April"),
    ("jul", "July"),
    ("aug", "August"),
    ("sep", "September"),
    ("oct", "October"),
    ("nov", "November"),
    ("dec", "December"),
];

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const GROUPS: [&str; 4] = ["", "thousand", "million", "billion"];

/// `text` with numbers, symbols and short forms written as words.
pub fn text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_ascii_digit() {
            let (said, next) = number(&chars, at);
            push_word(&mut out, &said);
            at = next;
            continue;
        }
        if c.is_alphabetic() {
            let start = at;
            while at < chars.len()
                && (chars[at].is_alphabetic()
                    || (matches!(chars[at], '\'' | '-') && chars.get(at + 1).is_some_and(|c| c.is_alphabetic())))
            {
                at += 1;
            }
            let word: String = chars[start..at].iter().collect();
            let said = short_form(&word, &out).unwrap_or(word);
            push_word(&mut out, &said);
            continue;
        }
        match c {
            '%' => push_word(&mut out, "percent"),
            '&' => push_word(&mut out, "and"),
            '+' => push_word(&mut out, "plus"),
            '=' => push_word(&mut out, "equals"),
            '@' => push_word(&mut out, "at"),
            '°' => push_word(&mut out, "degrees"),
            '.' | ',' | '!' | '?' | ';' | ':' => out.push(c),
            '-' => out.push(','),
            _ => out.push(' '),
        }
        at += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn push_word(out: &mut String, word: &str) {
    if !out.is_empty() && !out.ends_with(' ') {
        out.push(' ');
    }
    out.push_str(word);
}

fn short_form(word: &str, before: &str) -> Option<String> {
    let lower = word.to_lowercase();
    let (_, long) = SHORT.iter().find(|(short, _)| *short == lower)?;
    // One gigabyte, two gigabytes.
    let one = before.trim_end().ends_with("one");
    Some(if one { long.trim_end_matches('s').to_string() } else { long.to_string() })
}

/// The number starting at `at`, said in words, and where it ends.
fn number(chars: &[char], at: usize) -> (String, usize) {
    let digits_from = |start: usize| {
        let end = (start..chars.len()).find(|&i| !chars[i].is_ascii_digit()).unwrap_or(chars.len());
        (chars[start..end].iter().collect::<String>(), end)
    };
    let is_digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    let (mut whole, mut at) = digits_from(at);
    // 12,000
    while chars.get(at) == Some(&',') && (1..=3).all(|k| is_digit(at + k)) && !is_digit(at + 4) {
        whole.extend(&chars[at + 1..at + 4]);
        at += 4;
    }
    let mut parts = Vec::new();
    while chars.get(at) == Some(&'.') && is_digit(at + 1) {
        let (part, next) = digits_from(at + 1);
        parts.push(part);
        at = next;
    }
    let mut words = integer(&whole);
    match parts.as_slice() {
        [] => {}
        // 6.2
        [part] => {
            words.push("point");
            words.extend(part.chars().map(digit));
        }
        // 1.1.0
        many => {
            for part in many {
                words.push("point");
                words.extend(integer(part));
            }
        }
    }
    let mut said = words.join(" ");
    // 21st
    let suffix: String = chars[at..chars.len().min(at + 2)].iter().collect::<String>().to_lowercase();
    if parts.is_empty()
        && ["st", "nd", "rd", "th"].contains(&suffix.as_str())
        && !chars.get(at + 2).is_some_and(|c| c.is_alphanumeric())
    {
        let (head, last) = said.rsplit_once(' ').unwrap_or(("", &said));
        said = format!("{head} {}", ordinal(last)).trim_start().to_string();
        at += 2;
    }
    (said, at)
}

fn digit(c: char) -> &'static str {
    ONES[c.to_digit(10).unwrap_or(0) as usize]
}

/// Long numbers and ones that start with a zero are said digit by digit.
fn integer(digits: &str) -> Vec<&'static str> {
    if digits.len() > 12 || (digits.len() > 1 && digits.starts_with('0')) {
        return digits.chars().map(digit).collect();
    }
    let mut n: u64 = digits.parse().unwrap_or(0);
    if n == 0 {
        return vec!["zero"];
    }
    let mut groups = Vec::new();
    while n > 0 {
        groups.push(n % 1000);
        n /= 1000;
    }
    let mut words = Vec::new();
    for (place, &group) in groups.iter().enumerate().rev() {
        if group == 0 {
            continue;
        }
        if group >= 100 {
            words.extend([ONES[(group / 100) as usize], "hundred"]);
        }
        let rest = group % 100;
        if rest >= 20 {
            words.push(TENS[(rest / 10) as usize]);
            if rest % 10 > 0 {
                words.push(ONES[(rest % 10) as usize]);
            }
        } else if rest > 0 {
            words.push(ONES[rest as usize]);
        }
        if place > 0 {
            words.push(GROUPS[place]);
        }
    }
    words
}

fn ordinal(word: &str) -> String {
    match word {
        "one" => "first".to_string(),
        "two" => "second".to_string(),
        "three" => "third".to_string(),
        "five" => "fifth".to_string(),
        "eight" => "eighth".to_string(),
        "nine" => "ninth".to_string(),
        "twelve" => "twelfth".to_string(),
        _ if word.ends_with('y') => format!("{}ieth", &word[..word.len() - 1]),
        _ => format!("{word}th"),
    }
}

/// The voice's word lists: each word and its sounds, the first list first.
pub struct Words(HashMap<String, String>);

impl Words {
    pub fn load(files: &[PathBuf]) -> Result<Self> {
        let mut known = HashMap::new();
        for file in files {
            for line in std::fs::read_to_string(file)?.lines() {
                if let Some((word, sounds)) = line.split_once(' ') {
                    known.entry(word.to_string()).or_insert_with(|| sounds.trim().to_string());
                }
            }
        }
        Ok(Self(known))
    }

    fn say(&self, word: &str) -> Option<String> {
        let key = word.to_lowercase();
        if let Some((_, sounds)) = OWN.iter().find(|(own, _)| *own == key) {
            return Some(sounds.to_string());
        }
        if let Some(sounds) = self.0.get(&key) {
            return Some(sounds.clone());
        }
        if word.contains('-') {
            let parts: Option<Vec<String>> = word.split('-').filter(|part| !part.is_empty()).map(|part| self.say(part)).collect();
            return parts.map(|parts| parts.join(" "));
        }
        // Loudio's, models
        let stem = word.strip_suffix("'s").or_else(|| word.strip_suffix("’s"));
        let stem = stem.map(|stem| (stem, self.say(stem))).or_else(|| {
            let stem = word.strip_suffix('s').filter(|stem| stem.chars().count() > 1)?;
            let lower = stem.to_lowercase();
            let known = OWN.iter().find(|(own, _)| *own == lower).map(|(_, sounds)| sounds.to_string());
            Some((stem, known.or_else(|| self.0.get(&lower).cloned())))
        });
        if let Some((_, Some(sounds))) = stem {
            let quiet = sounds.rsplit(' ').next().is_some_and(|last| ["p", "t", "k", "f", "θ"].contains(&last));
            return Some(format!("{sounds} {}", if quiet { "s" } else { "z" }));
        }
        // GPU, VRAM
        if word.chars().count() <= 6 && word.chars().all(char::is_uppercase) {
            return self.letters(&key);
        }
        self.pieces(&key).or_else(|| self.letters(&key))
    }

    fn letters(&self, word: &str) -> Option<String> {
        let sounds: Vec<&str> = word.chars().filter_map(|c| self.0.get(&c.to_string()).map(String::as_str)).collect();
        (!sounds.is_empty()).then(|| sounds.join(" "))
    }

    /// The fewest known words `word` is made of, a lone letter counting as three.
    fn pieces(&self, word: &str) -> Option<String> {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() > 40 {
            return None;
        }
        // For each end, the lowest cost and where its last piece starts.
        let mut best: Vec<Option<(usize, usize)>> = vec![None; chars.len() + 1];
        best[0] = Some((0, 0));
        for end in 1..=chars.len() {
            for start in end.saturating_sub(24)..end {
                let Some((cost, _)) = best[start] else { continue };
                let piece: String = chars[start..end].iter().collect();
                if !self.0.contains_key(&piece) {
                    continue;
                }
                let cost = cost + if end - start == 1 { 3 } else { 1 };
                if best[end].is_none() || best[end].is_some_and(|(lowest, _)| cost < lowest) {
                    best[end] = Some((cost, start));
                }
            }
        }
        let mut sounds = Vec::new();
        let mut end = chars.len();
        while end > 0 {
            let (_, start) = best[end]?;
            sounds.push(self.0.get(&chars[start..end].iter().collect::<String>())?.as_str());
            end = start;
        }
        sounds.reverse();
        Some(sounds.join(" "))
    }
}

/// Lines for a word list with the words of `text` the voice does not know.
pub fn unknown_words(text: &str, words: &Words) -> String {
    let mut lines = String::new();
    let mut seen = HashSet::new();
    for word in text.split(|c: char| !(c.is_alphabetic() || c == '\'' || c == '-')) {
        let word = word.trim_matches(['\'', '-']);
        let key = word.to_lowercase();
        if key.is_empty() || words.0.contains_key(&key) || !seen.insert(key.clone()) {
            continue;
        }
        if let Some(sounds) = words.say(word) {
            lines.push_str(&format!("{key} {sounds}\n"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        let list = [
            ("loud", "l ˈ W d"),
            ("io", "ˈ I ˌ O"),
            ("test", "t ˈ ɛ s t"),
            ("hog", "h ˈ ɔ ɡ"),
            ("g", "ʤ ˈ i"),
            ("p", "p ˈ i"),
            ("u", "j ˈ u"),
            ("q", "k j ˈ u"),
            ("wen", "w ˈ ɛ n"),
            ("model", "m ˈ ɑ d ᵊ l"),
            ("chat", "ʧ ˈ æ t"),
            ("e", "ˈ i"),
            ("mail", "m ˈ A l"),
        ];
        Words(list.into_iter().map(|(word, sounds)| (word.to_string(), sounds.to_string())).collect())
    }

    #[test]
    fn numbers_become_words() {
        assert_eq!(text("Chrome uses 6.2 GB."), "Chrome uses six point two gigabytes.");
        assert_eq!(text("[4] has 1 GB and 25%"), "four has one gigabyte and twenty five percent");
        assert_eq!(text("12,000 files on 21 Dec 2026"), "twelve thousand files on twenty one December two thousand twenty six");
        assert_eq!(text("the 21st and 3rd"), "the twenty first and third");
        assert_eq!(text("v1.1.0, 007, Qwen2.5"), "v one point one point zero, zero zero seven, Qwen two point five");
        assert_eq!(text("1,000,000"), "one million");
    }

    #[test]
    fn symbols_are_said_or_left_out() {
        assert_eq!(text("I have closed `loudiotesthog` for you."), "I have closed loudiotesthog for you.");
        assert_eq!(text("A & B - done"), "A and B , done");
        assert_eq!(text("don't stop-and-go"), "don't stop-and-go");
    }

    #[test]
    fn unknown_words_are_made_of_known_ones() {
        let list = unknown_words("I closed loudiotesthog, said Loudio. Loudio's GPU.", &words());
        assert!(list.contains("loudiotesthog l ˈ W d ˈ I ˌ O t ˈ ɛ s t h ˈ ɔ ɡ\n"));
        assert!(list.contains("loudio l ˈ W d i O\n"));
        assert!(list.contains("loudio's l ˈ W d i O z\n"));
        assert!(list.contains("gpu ʤ ˈ i p ˈ i j ˈ u\n"));
    }

    #[test]
    fn plurals_hyphens_and_letters() {
        let list = unknown_words("models chats e-mail Qwen", &words());
        assert!(list.contains("models m ˈ ɑ d ᵊ l z\n"));
        assert!(list.contains("chats ʧ ˈ æ t s\n"));
        assert!(list.contains("e-mail ˈ i m ˈ A l\n"));
        assert!(list.contains("qwen k j ˈ u w ˈ ɛ n\n"));
    }
}
