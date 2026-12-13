//! Whether a recording has anyone speaking in it.
//!
//! Over silence or steady room noise Whisper writes something anyway: "Thank
//! you.", "you", "(water running)", or a piece of the vocabulary it was given
//! ("[PoA]"). The text cannot tell these from real speech, the sound can:
//! speech rises and falls with each syllable, steady noise does not.

/// Analysis frames of 20 ms at 16 kHz.
const FRAME: usize = 320;
/// A frame this much louder than the recording's quiet frames is voice. Steady
/// noise never gets there (0.00 s on every noise clip tested, 2026-12-09);
/// stricter, and short words in a loud room are lost.
const ABOVE_FLOOR: f32 = 1.3;
/// Quieter than this is never voice, however quiet the room.
const MIN_VOICE_RMS: f32 = 0.004;
/// Less voice than this is not a word: nothing was said. A clearly spoken
/// "Okay" or "Yes" measured 0.42 s or more.
pub const MIN_VOICE_SECONDS: f32 = 0.12;
/// Below this, a lone "Thank you." or vocabulary word is the speech model's,
/// not the speaker's.
const SHORT_VOICE_SECONDS: f32 = 0.35;

/// What the speech model writes over a pause or a hum, when it stands alone.
const SILENCE_PHRASES: [&str; 8] =
    ["thank you", "thanks", "you", "thanks for watching", "thank you for watching", "thank you so much", "bye", "okay thank you"];

fn rms(frame: &[f32]) -> f32 {
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32).sqrt()
}

/// Seconds of 16 kHz mono audio that sound like a voice: frames well above the
/// recording's own background level.
pub fn voiced_seconds(samples: &[f32]) -> f32 {
    voiced_seconds_above(samples, ABOVE_FLOOR)
}

fn voiced_seconds_above(samples: &[f32], above_floor: f32) -> f32 {
    let levels: Vec<f32> = samples.chunks(FRAME).filter(|frame| frame.len() == FRAME).map(rms).collect();
    if levels.is_empty() {
        return 0.0;
    }
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    // The background: the quietest fifth, between words and around them.
    let floor = sorted[sorted.len() / 5];
    let threshold = (floor * above_floor).max(MIN_VOICE_RMS);
    let voiced = levels.iter().filter(|&&level| level > threshold).count();
    voiced as f32 * FRAME as f32 / 16_000.0
}

/// Whether anyone spoke in the recording.
#[cfg(test)]
fn has_voice(samples: &[f32]) -> bool {
    voiced_seconds(samples) >= MIN_VOICE_SECONDS
}

fn bare(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a transcript was made up rather than said: only a sound label, no
/// voice in the recording, or a lone silence phrase or vocabulary word
/// ("Thank you.", "PoA") over very little voice.
pub fn made_up(text: &str, voiced: f32, terms: &[String]) -> bool {
    if only_a_label(text) || voiced < MIN_VOICE_SECONDS {
        return true;
    }
    if voiced >= SHORT_VOICE_SECONDS {
        return false;
    }
    let said = bare(text);
    if SILENCE_PHRASES.contains(&said.as_str()) {
        return true;
    }
    // A vocabulary word, or the part of one in brackets: "Power of Attorney
    // (PoA)" gives "PoA".
    terms.iter().any(|term| {
        bare(term) == said
            || term
                .split(['(', ')', '[', ']'])
                .skip(1)
                .step_by(2)
                .any(|inside| !inside.trim().is_empty() && bare(inside) == said)
    })
}

/// Letters in what was said: none for a sound label or a video sign-off.
pub fn letters_said(text: &str) -> usize {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if only_a_label(&text) {
        return 0;
    }
    // A Chinese, Japanese or Korean character holds about what 3 letters do.
    let weight = |c: char| if c >= '\u{2E80}' { 3 } else { 1 };
    crate::vocabulary::drop_sign_offs(&text).chars().filter(|c| c.is_alphanumeric()).map(weight).sum()
}

/// Whether the text is far too short for this much speech. On a real call 95%
/// of the stretches had 7 letters a second or more, and all but two of the 12
/// below 6 had lost words.
pub fn is_too_little(text: &str, spoken_seconds: f32) -> bool {
    const SHORTEST: f32 = 2.0;
    const LETTERS_A_SECOND: f32 = 6.0;

    spoken_seconds >= SHORTEST && (letters_said(text) as f32) < spoken_seconds * LETTERS_A_SECOND
}

/// Whether a transcript is only a sound label, which Whisper writes in
/// brackets when it hears no words: "[PoA]", "(water running)", "[BLANK_AUDIO]".
pub fn only_a_label(text: &str) -> bool {
    let text = text.trim().trim_end_matches(['.', '!', '?']).trim();
    let mut depth = 0i32;
    let mut outside = false;
    for c in text.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            _ if depth == 0 && c.is_alphanumeric() => outside = true,
            _ => {}
        }
    }
    !text.is_empty() && !outside && (text.starts_with('[') || text.starts_with('('))
}

/// Words that make a bracket a caption of a sound, not something said.
const SOUNDS: [&str; 52] = [
    "applause", "audio", "background", "barking", "beep", "beeping", "birds", "blank", "breathing",
    "buzzing", "chatter", "chirping", "chuckles", "clapping", "clears", "clicking", "coughing", "coughs",
    "crickets", "crying", "footsteps", "gasps", "groans", "humming", "inaudible", "indistinct", "instrumental",
    "keyboard", "laughing", "laughs", "laughter", "music", "noise", "pause", "ringing", "rustling", "screaming",
    "sighs", "silence", "singing", "sniffing", "sniffs", "sound", "sounds", "static", "tapping", "thunder",
    "typing", "unintelligible", "whistling", "whooshing", "yawns",
];

/// `text` without the sounds Whisper captions between the words, as a film's
/// subtitles do: "Look at my screen. (crickets chirping)". Only brackets that
/// name a sound, or come in square ones; "sign it (PoA)" is left.
pub fn without_sounds(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(['(', '[', '♪']) {
        let close = match rest[start..].chars().next() {
            Some('(') => ')',
            Some('[') => ']',
            _ => '♪',
        };
        let inside_at = start + rest[start..].chars().next().map_or(1, char::len_utf8);
        let Some(length) = rest[inside_at..].find(close) else {
            break;
        };
        let inside = &rest[inside_at..inside_at + length];
        let after = &rest[inside_at + length + close.len_utf8()..];
        let is_sound = inside.split_whitespace().count() <= 6
            && bare(&inside.replace('_', " ")).split(' ').any(|word| SOUNDS.contains(&word));
        if is_sound {
            out.push_str(rest[..start].trim_end());
            // Its own full stop goes with it, unless the sentence needs one.
            let after = after.strip_prefix('.').filter(|_| out.is_empty() || out.ends_with(['.', '!', '?'])).unwrap_or(after);
            let after = after.trim_start_matches(' ');
            if !out.is_empty() && after.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '(' | '[' | '"' | '“')) {
                out.push(' ');
            }
            rest = after;
        } else {
            let kept = inside_at + length + close.len_utf8();
            out.push_str(&rest[..kept]);
            rest = &rest[kept..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_little_text_for_the_speech_is_noticed() {
        // From a real call, 2026-12-09: what came back, and for how long a speech.
        assert!(is_too_little("(PoA)\n", 17.0));
        assert!(is_too_little("Thanks for watching.", 6.0));
        assert!(is_too_little("I am saying only when they click yearly.", 13.0));
        assert!(is_too_little("", 3.0));
        // Only the end of it came back.
        assert!(is_too_little("It is also going in that day, but there is no WhatsApp updates regarding this.", 16.4));
        for (text, spoken) in [
            ("If you have technical queries, our legal team will join on the call.", 5.0),
            ("Okay, let them have the account.", 3.0),
            ("(PoA)", 0.6),
            ("", 1.0),
            ("我们下周再开会讨论这个问题。", 3.5),
        ] {
            assert!(!is_too_little(text, spoken), "{text}");
        }
    }

    #[test]
    fn captions_of_sounds_are_not_words() {
        for (heard, said) in [
            ("Look at my screen. (crickets chirping)", "Look at my screen."),
            ("I wanted a small model for (eerie music). Having vision", "I wanted a small model for. Having vision"),
            ("So (upbeat music) the next one", "So the next one"),
            ("[BLANK_AUDIO] Hello there.", "Hello there."),
            ("(music).", ""),
            ("Sign it (PoA) today, then (see page 4) call.", "Sign it (PoA) today, then (see page 4) call."),
            ("An open (bracket stays", "An open (bracket stays"),
            ("नमस्ते (music) ठीक", "नमस्ते ठीक"),
        ] {
            assert_eq!(without_sounds(heard), said);
        }
    }

    fn noise(seconds: f32, level: f32, seed: u32) -> Vec<f32> {
        // A small repeatable noise: a linear congruential generator.
        let mut state = seed;
        (0..(seconds * 16_000.0) as usize)
            .map(|_| {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                ((state >> 16) as f32 / 32_768.0 - 1.0) * level
            })
            .collect()
    }

    /// Syllables: bursts of tone 150 ms long with short gaps, over noise.
    fn speech(syllables: usize, level: f32, room: f32) -> Vec<f32> {
        let mut out = noise(0.3, room, 7);
        for index in 0..syllables {
            let burst: Vec<f32> = (0..2_400)
                .map(|i| level * ((i as f32) * 0.12 + index as f32).sin() * (std::f32::consts::PI * i as f32 / 2_400.0).sin())
                .collect();
            let gap = noise(0.08, room, 11 + index as u32);
            out.extend(burst.iter().zip(noise(0.15, room, 3)).map(|(a, b)| a + b));
            out.extend(gap);
        }
        out.extend(noise(0.4, room, 13));
        out
    }

    #[test]
    fn silence_and_steady_noise_have_no_voice() {
        assert!(!has_voice(&vec![0.0; 24_000]));
        assert!(!has_voice(&noise(2.0, 0.002, 1)));
        assert!(!has_voice(&noise(3.0, 0.03, 2)), "loud steady hiss is not a voice");
    }

    #[test]
    fn a_short_word_has_a_voice() {
        // "Okay": two syllables, normal level, quiet room.
        assert!(has_voice(&speech(2, 0.1, 0.002)));
        // Quiet speech in a noisy room.
        assert!(has_voice(&speech(3, 0.05, 0.008)));
    }

    #[test]
    fn made_up_text_is_told_from_speech() {
        let terms = vec!["Power of Attorney (PoA)".to_string(), "Qwen".to_string()];
        // Over a hum or a pause.
        assert!(made_up("Thank you.", 0.2, &terms));
        assert!(made_up("(PoA)", 1.0, &terms));
        assert!(made_up("PoA.", 0.2, &terms));
        assert!(made_up("Qwen.", 0.1, &terms));
        assert!(made_up("Anything at all", 0.05, &terms));
        // Said: enough voice, or more than a stock phrase.
        assert!(!made_up("Thank you.", 0.5, &terms));
        assert!(!made_up("Thank you for the update.", 0.3, &terms));
        assert!(!made_up("Qwen", 0.45, &terms));
        assert!(!made_up("Okay.", 0.2, &terms));
    }

    #[test]
    fn a_line_in_brackets_is_a_label() {
        for label in ["[PoA]", "(water running)", "[BLANK_AUDIO]", " (music) ", "[ Silence ]."] {
            assert!(only_a_label(label), "{label}");
        }
        for words in ["Thank you.", "Sign it (PoA) today.", "Done (finally)", "PoA", ""] {
            assert!(!only_a_label(words), "{words}");
        }
    }
}

