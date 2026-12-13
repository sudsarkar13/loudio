//! Cuts a continuous recording into pieces at its pauses, as it arrives, so
//! each piece can be transcribed while recording goes on.
//!
//! Pure: samples go in, finished pieces come out. Silence is never handed on,
//! because Whisper invents words ("Thank you.") on silence and noise.

use std::collections::VecDeque;

/// 16 kHz mono, as the speech engine wants it.
pub const RATE: usize = 16_000;
/// Loudness is judged 50 ms at a time.
const FRAME: usize = RATE / 20;
/// A piece is not cut before it has this much audio...
const MIN_PIECE: usize = RATE * 4;
/// ...and is cut at its quietest point once it reaches this, pause or not,
/// so one long speech never waits minutes for a pause.
const MAX_PIECE: usize = RATE * 28;
/// A pause this long ends a piece.
const PAUSE_FRAMES: usize = 12;
/// Quieter than this is silence.
const SILENCE_RMS: f32 = 0.006;
/// A fan or hum never goes that quiet, so a pause is judged against the
/// quietest tenth of this many frames (10 s)...
const BACKGROUND_FRAMES: usize = 200;
/// ...and is anything up to this much louder than that...
const ABOVE_BACKGROUND: f32 = 1.5;
/// ...but never as loud as this, which is somebody talking.
const LOUDEST_PAUSE: f32 = 0.04;
/// A piece needs this many frames of speech to be worth transcribing.
const MIN_SPEECH_FRAMES: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Where the piece starts, in samples since recording began.
    pub start: usize,
    pub samples: Vec<f32>,
}

#[derive(Debug, Default)]
pub struct Segmenter {
    /// Samples of the piece being gathered.
    pending: Vec<f32>,
    /// Where `pending` starts.
    pending_start: usize,
    /// Samples seen so far.
    total: usize,
    /// Loudness of each whole frame of `pending`.
    levels: Vec<f32>,
    /// Loudness of the last frames, across pieces.
    recent: VecDeque<f32>,
    /// Samples short of a whole frame, kept until the next push: the system
    /// hands audio over in blocks of any size.
    carry: Vec<f32>,
}

fn rms(frame: &[f32]) -> f32 {
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32).sqrt()
}

impl Segmenter {
    /// Adds audio; returns any pieces it finished.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Piece> {
        let mut done = Vec::new();
        self.carry.extend_from_slice(samples);
        let whole = self.carry.len() / FRAME * FRAME;
        let frames: Vec<f32> = self.carry.drain(..whole).collect();
        for chunk in frames.chunks_exact(FRAME) {
            if self.pending.is_empty() {
                self.pending_start = self.total;
            }
            self.pending.extend_from_slice(chunk);
            self.total += chunk.len();
            let level = rms(chunk);
            self.levels.push(level);
            if self.recent.len() == BACKGROUND_FRAMES {
                self.recent.pop_front();
            }
            self.recent.push_back(level);
            if let Some(piece) = self.cut_if_ready() {
                done.extend(piece);
            }
        }
        done
    }

    /// The rest of the recording, when it stops.
    pub fn finish(&mut self) -> Option<Piece> {
        let carry = std::mem::take(&mut self.carry);
        if self.pending.is_empty() {
            self.pending_start = self.total;
        }
        self.pending.extend_from_slice(&carry);
        self.total += carry.len();
        self.take(self.pending.len())
    }

    /// Quieter than this is a pause.
    fn pause_level(&self) -> f32 {
        let mut levels: Vec<f32> = self.recent.iter().copied().collect();
        levels.sort_by(f32::total_cmp);
        let background = levels.get(levels.len() / 10).copied().unwrap_or(0.0);
        (background * ABOVE_BACKGROUND).clamp(SILENCE_RMS, LOUDEST_PAUSE)
    }

    fn cut_if_ready(&mut self) -> Option<Option<Piece>> {
        let len = self.pending.len();
        if len >= MIN_PIECE {
            let pause_level = self.pause_level();
            let paused = self.levels.len() >= PAUSE_FRAMES
                && self.levels[self.levels.len() - PAUSE_FRAMES..]
                    .iter()
                    .all(|&level| level < pause_level);
            if paused {
                return Some(self.take(len));
            }
        }
        if len >= MAX_PIECE {
            // No pause: cut at the quietest frame of the last three seconds.
            let search = (RATE * 3) / FRAME;
            let from = self.levels.len().saturating_sub(search);
            let quietest = (from..self.levels.len())
                .min_by(|&a, &b| self.levels[a].total_cmp(&self.levels[b]))
                .unwrap_or(self.levels.len());
            return Some(self.take((quietest + 1) * FRAME));
        }
        // Long silence with nothing said: drop it rather than keep it waiting.
        if len >= MIN_PIECE && self.levels.iter().all(|&level| level < SILENCE_RMS) {
            self.pending.clear();
            self.levels.clear();
        }
        None
    }

    /// Takes the first `count` samples as a piece, keeping the rest. Returns
    /// `None` when the piece is silence.
    fn take(&mut self, count: usize) -> Option<Piece> {
        let count = count.min(self.pending.len());
        if count == 0 {
            return None;
        }
        let rest = self.pending.split_off(count);
        let samples = std::mem::replace(&mut self.pending, rest);
        let start = self.pending_start;
        self.pending_start += count;
        let frames_taken = count / FRAME;
        let speech = self.levels[..frames_taken.min(self.levels.len())]
            .iter()
            .filter(|&&level| level >= SILENCE_RMS)
            .count();
        self.levels.drain(..frames_taken.min(self.levels.len()));
        (speech >= MIN_SPEECH_FRAMES).then_some(Piece { start, samples })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| 0.2 * ((i as f32) * 0.05).sin())
            .collect()
    }

    fn silence(seconds: f32) -> Vec<f32> {
        vec![0.0; (seconds * RATE as f32) as usize]
    }

    fn feed(segmenter: &mut Segmenter, audio: &[f32]) -> Vec<Piece> {
        // As a live stream: in 100 ms blocks.
        audio.chunks(RATE / 10).flat_map(|block| segmenter.push(block)).collect()
    }

    #[test]
    fn small_blocks_are_measured_like_large_ones() {
        let mut segmenter = Segmenter::default();
        let audio = [speech(5.0), silence(1.0), speech(5.0)].concat();
        let pieces: Vec<Piece> = audio.chunks(160).flat_map(|block| segmenter.push(block)).collect();
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].start, 0);
        let last = segmenter.finish().expect("the second sentence");
        assert_eq!(last.start + last.samples.len(), audio.len());
    }

    #[test]
    fn a_pause_after_enough_speech_ends_a_piece() {
        let mut segmenter = Segmenter::default();
        let audio = [speech(5.0), silence(1.0), speech(5.0)].concat();
        let pieces = feed(&mut segmenter, &audio);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].start, 0);
        let last = segmenter.finish().expect("the second sentence");
        assert!(last.start >= RATE * 5);
    }

    #[test]
    fn a_pause_is_found_over_a_steady_hum() {
        let hum = |audio: Vec<f32>| -> Vec<f32> {
            audio.iter().enumerate().map(|(i, s)| s + 0.028 * (i as f32 * 0.13).sin()).collect()
        };
        let mut segmenter = Segmenter::default();
        let audio = hum([silence(2.0), speech(5.0), silence(1.0), speech(5.0), silence(1.0)].concat());
        let pieces = feed(&mut segmenter, &audio);
        assert_eq!(pieces.len(), 2);
        assert!((RATE * 7..RATE * 8).contains(&pieces[1].start), "start {}", pieces[1].start);
        // Nothing is left out: the voice is found later, in the piece itself.
        assert_eq!(pieces[0].samples.len(), pieces[1].start);
    }

    #[test]
    fn a_short_breath_does_not_cut() {
        let mut segmenter = Segmenter::default();
        let audio = [speech(2.0), silence(0.3), speech(1.0)].concat();
        assert!(feed(&mut segmenter, &audio).is_empty());
    }

    #[test]
    fn long_speech_without_a_pause_is_cut_anyway() {
        let mut segmenter = Segmenter::default();
        let pieces = feed(&mut segmenter, &speech(70.0));
        assert!(pieces.len() >= 2, "{} pieces", pieces.len());
        assert!(pieces.iter().all(|piece| piece.samples.len() <= MAX_PIECE));
    }

    #[test]
    fn silence_is_never_handed_on() {
        let mut segmenter = Segmenter::default();
        assert!(feed(&mut segmenter, &silence(60.0)).is_empty());
        assert!(segmenter.finish().is_none());
    }

    #[test]
    fn piece_starts_track_the_recording_clock() {
        let mut segmenter = Segmenter::default();
        let audio = [silence(10.0), speech(5.0), silence(1.0)].concat();
        let pieces = feed(&mut segmenter, &audio);
        assert_eq!(pieces.len(), 1);
        // The silence before was dropped, but the clock kept counting.
        assert!(pieces[0].start >= RATE * 8, "start {}", pieces[0].start);
    }
}
