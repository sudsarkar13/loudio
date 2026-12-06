//! Splits speech at its pauses, so each phrase can be heard in its own
//! language.
//!
//! Whisper picks one language per recording. In a recording that moves from
//! Hindi to English, Auto Detect hears Hindi and drops the English entirely,
//! and a fixed language turns the other one into itself. Transcribed phrase by
//! phrase, each keeps its own language. The limit: a switch with no pause in
//! between stays in one phrase.

use std::ops::Range;

pub const SAMPLE_RATE: usize = 16_000;

/// Analysis frames of 30 ms.
const FRAME: usize = SAMPLE_RATE * 30 / 1000;
/// A gap this long between words counts as a pause between phrases.
const MIN_PAUSE_FRAMES: usize = 12;
/// Shorter pieces are joined to a neighbour: too little audio for Whisper to
/// tell its language, and every piece costs one more pass of the model.
const MIN_PIECE_SAMPLES: usize = SAMPLE_RATE * 3 / 2;
/// Below this the recording is silence, and there is nothing to split.
const MIN_SPEECH_RMS: f32 = 0.003;

fn rms(frame: &[f32]) -> f32 {
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32).sqrt()
}

/// The phrases of 16 kHz mono speech, in order and covering every sample.
/// One range means there is nothing worth splitting.
pub fn split_at_pauses(samples: &[f32]) -> Vec<Range<usize>> {
    let whole = vec![0..samples.len()];
    if samples.len() < MIN_PIECE_SAMPLES * 2 {
        return whole;
    }

    let levels: Vec<f32> = samples.chunks(FRAME).map(rms).collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let quiet = sorted[sorted.len() / 10];
    let loud = sorted[sorted.len() * 9 / 10];
    if loud < MIN_SPEECH_RMS {
        return whole;
    }
    // Relative to this recording, so a noisy room and a quiet one both work.
    let threshold = quiet + (loud - quiet) * 0.2;

    // Cut in the middle of every long enough run of quiet frames.
    let mut cuts = Vec::new();
    let mut run_start: Option<usize> = None;
    for (index, &level) in levels.iter().enumerate() {
        match (level < threshold, run_start) {
            (true, None) => run_start = Some(index),
            (false, Some(start)) => {
                if index - start >= MIN_PAUSE_FRAMES && start > 0 {
                    cuts.push(((start + index) / 2) * FRAME);
                }
                run_start = None;
            }
            _ => {}
        }
    }

    let mut pieces: Vec<Range<usize>> = Vec::new();
    let mut from = 0;
    for cut in cuts.into_iter().chain(std::iter::once(samples.len())) {
        if cut > from {
            pieces.push(from..cut);
            from = cut;
        }
    }

    // Join short pieces to the previous one, or to the next when first.
    let mut joined: Vec<Range<usize>> = Vec::new();
    for piece in pieces {
        match joined.last_mut() {
            Some(last) if piece.len() < MIN_PIECE_SAMPLES || last.len() < MIN_PIECE_SAMPLES => {
                last.end = piece.end;
            }
            _ => joined.push(piece),
        }
    }
    if joined.len() > 1 && joined.last().is_some_and(|last| last.len() < MIN_PIECE_SAMPLES) {
        let last = joined.pop().expect("checked above");
        if let Some(previous) = joined.last_mut() {
            previous.end = last.end;
        }
    }
    joined
}

/// How much audio whisper.cpp should encode per piece (its `-ac` option, in
/// 20 ms steps), or `None` for the full 30 s window.
///
/// Every piece is otherwise encoded as a full 30 s window, which made a split
/// dictation up to twice as slow. Enough context for the longest piece, and
/// never under 20 s: at 10 s Whisper wrote a Hindi sentence twice and heard
/// Hindi worse (tested 2026-12-06). Six phrases took 5.6 s at 20 s, 4.1 s at
/// 10 s and 7.1 s at the full 30 s.
pub fn audio_context_for(pieces: &[Range<usize>]) -> Option<u32> {
    let longest = pieces.iter().map(|piece| piece.len()).max()?;
    let frames = (longest / (SAMPLE_RATE / 50)) as u32 + 64;
    let frames = frames.max(1000);
    (frames < 1500).then_some(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(seconds: f32) -> Vec<f32> {
        (0..(seconds * SAMPLE_RATE as f32) as usize)
            .map(|i| 0.3 * ((i as f32) * 0.07).sin() * (1.0 + 0.5 * ((i as f32) * 0.001).sin()))
            .collect()
    }

    fn pause(seconds: f32) -> Vec<f32> {
        (0..(seconds * SAMPLE_RATE as f32) as usize)
            .map(|i| 0.0005 * ((i as f32) * 1.3).sin())
            .collect()
    }

    fn join(parts: &[Vec<f32>]) -> Vec<f32> {
        parts.concat()
    }

    fn covers_everything(pieces: &[Range<usize>], len: usize) -> bool {
        pieces.first().is_some_and(|p| p.start == 0)
            && pieces.last().is_some_and(|p| p.end == len)
            && pieces.windows(2).all(|w| w[0].end == w[1].start)
    }

    #[test]
    fn two_phrases_with_a_pause_become_two_pieces() {
        let audio = join(&[speech(4.0), pause(0.6), speech(3.0)]);
        let pieces = split_at_pauses(&audio);
        assert_eq!(pieces.len(), 2, "{pieces:?}");
        assert!(covers_everything(&pieces, audio.len()));
        // The cut falls inside the pause, not inside a word.
        let cut = pieces[0].end as f32 / SAMPLE_RATE as f32;
        assert!((4.0..4.6).contains(&cut), "cut at {cut}s");
    }

    #[test]
    fn a_short_breath_does_not_split() {
        let audio = join(&[speech(3.0), pause(0.15), speech(3.0)]);
        assert_eq!(split_at_pauses(&audio).len(), 1);
    }

    #[test]
    fn a_short_phrase_is_joined_to_its_neighbour() {
        let audio = join(&[speech(4.0), pause(0.6), speech(0.8), pause(0.6), speech(4.0)]);
        let pieces = split_at_pauses(&audio);
        assert!(pieces.iter().all(|p| p.len() >= MIN_PIECE_SAMPLES), "{pieces:?}");
        assert!(covers_everything(&pieces, audio.len()));
    }

    #[test]
    fn short_or_silent_audio_is_left_whole() {
        assert_eq!(split_at_pauses(&speech(2.0)).len(), 1);
        assert_eq!(split_at_pauses(&pause(8.0)).len(), 1);
        assert_eq!(split_at_pauses(&[]), vec![0..0]);
    }

    #[test]
    fn leading_and_trailing_silence_is_not_a_phrase_boundary() {
        let audio = join(&[pause(1.0), speech(4.0), pause(1.0)]);
        assert_eq!(split_at_pauses(&audio).len(), 1);
    }

    #[test]
    fn context_fits_the_longest_piece() {
        let short = vec![0..SAMPLE_RATE * 4, SAMPLE_RATE * 4..SAMPLE_RATE * 7];
        assert_eq!(audio_context_for(&short), Some(1000));
        let long = vec![0..SAMPLE_RATE * 20];
        assert_eq!(audio_context_for(&long), Some(1064));
        let full = vec![0..SAMPLE_RATE * 29];
        assert_eq!(audio_context_for(&full), None);
    }
}
