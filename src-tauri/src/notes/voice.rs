//! Finds where somebody speaks in a piece of sound.
//!
//! Over typing, breathing or a quiet room Whisper writes what it learned from
//! video subtitles: "Thanks for watching, please subscribe". Loudness cannot
//! tell typing from talking, so Silero VAD does, a small network made for it
//! (MIT licence, © Silero Team; v6.2.0 from huggingface.co/ggml-org/whisper-vad).
//!
//! It is run here and not through whisper.cpp's `--vad`, which leaves word
//! times counted without the pauses, prints no language for a silent phrase,
//! and is missing from older engines.

use std::sync::OnceLock;

use super::segmenter::{Piece, RATE};

static MODEL: &[u8] = include_bytes!("../../assets/silero-vad.bin");

/// Samples judged at a time: 32 ms.
const WINDOW: usize = 512;
/// The end of the window before, which the network also sees.
const CONTEXT: usize = 64;
const FFT: usize = 256;
const HOP: usize = 128;
const BINS: usize = FFT / 2 + 1;
/// Analysis frames in one window.
const FRAMES: usize = 4;
const HIDDEN: usize = 128;

/// A window at least this likely to be speech starts a stretch of it. Below
/// the usual 0.5: a missed word is worse than a little noise let through.
const STARTS: f32 = 0.35;
/// A stretch goes on until windows are less likely than this...
const CONTINUES: f32 = 0.2;
/// ...for this long (windows, about 0.2 s).
const ENDS_AFTER: usize = 6;
/// Shorter than this (windows, about 0.2 s) is a click, not a word: the
/// shortest "Yes." tested was 0.5 s.
const MIN_SPEECH: usize = 6;
/// Kept on each side, so no word loses its first or last sound.
const MARGIN: usize = RATE / 4;
/// Speech this far apart is transcribed separately, without what is between.
const MAX_GAP: usize = RATE * 2;
/// Older whisper.cpp writes nothing for less than a second of sound.
const SHORTEST: usize = RATE * 6 / 5;

struct Conv {
    weight: Vec<f32>,
    bias: Vec<f32>,
    inputs: usize,
    stride: usize,
}

struct Network {
    basis: Vec<f32>,
    encoder: [Conv; 4],
    input_weight: Vec<f32>,
    hidden_weight: Vec<f32>,
    gate_bias: Vec<f32>,
    out_weight: Vec<f32>,
    out_bias: f32,
}

fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from(bits >> 10 & 0x1f);
    let fraction = f32::from(bits & 0x3ff) / 1024.0;
    match exponent {
        0 => sign * fraction * 2f32.powi(-14),
        _ => sign * (1.0 + fraction) * 2f32.powi(exponent - 15),
    }
}

/// Reads whisper.cpp's file: a header, then each tensor's shape, name and
/// numbers.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.bytes.split_at_checked(count)?;
        self.bytes = rest;
        Some(taken)
    }

    fn int(&mut self) -> Option<usize> {
        usize::try_from(i32::from_le_bytes(self.take(4)?.try_into().ok()?)).ok()
    }

    fn tensor(&mut self) -> Option<(String, Vec<f32>)> {
        let (dimensions, name_length, kind) = (self.int()?, self.int()?, self.int()?);
        let mut count = 1;
        for _ in 0..dimensions {
            count *= self.int()?;
        }
        let name = String::from_utf8(self.take(name_length)?.to_vec()).ok()?;
        let numbers = if kind == 1 {
            let bytes = self.take(count * 2)?;
            bytes.chunks_exact(2).map(|b| half(u16::from_le_bytes([b[0], b[1]]))).collect()
        } else {
            let bytes = self.take(count * 4)?;
            bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
        };
        Some((name, numbers))
    }
}

impl Network {
    fn read(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader { bytes };
        reader.int()?;
        let name_length = reader.int()?;
        reader.take(name_length)?;
        // The version and layer sizes, which are fixed for this model.
        reader.take(22 * 4)?;
        let mut tensors = std::collections::HashMap::new();
        while !reader.bytes.is_empty() {
            let (name, numbers) = reader.tensor()?;
            tensors.insert(name, numbers);
        }
        let mut find = |name: &str, length: usize| {
            tensors.remove(&format!("_model.{name}")).filter(|numbers| numbers.len() == length)
        };
        let mut conv = |index: usize, inputs: usize, outputs: usize, stride: usize| {
            Some(Conv {
                weight: find(&format!("encoder.{index}.reparam_conv.weight"), outputs * inputs * 3)?,
                bias: find(&format!("encoder.{index}.reparam_conv.bias"), outputs)?,
                inputs,
                stride,
            })
        };
        let encoder = [conv(0, BINS, 128, 1)?, conv(1, 128, 64, 2)?, conv(2, 64, 64, 2)?, conv(3, 64, HIDDEN, 1)?];
        let from_input = find("decoder.rnn.bias_ih", HIDDEN * 4)?;
        let from_hidden = find("decoder.rnn.bias_hh", HIDDEN * 4)?;
        Some(Self {
            basis: find("stft.forward_basis_buffer", BINS * 2 * FFT)?,
            encoder,
            input_weight: find("decoder.rnn.weight_ih", HIDDEN * 4 * HIDDEN)?,
            hidden_weight: find("decoder.rnn.weight_hh", HIDDEN * 4 * HIDDEN)?,
            gate_bias: from_input.iter().zip(&from_hidden).map(|(a, b)| a + b).collect(),
            out_weight: find("decoder.decoder.2.weight", HIDDEN)?,
            out_bias: find("decoder.decoder.2.bias", 1)?[0],
        })
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// A convolution three frames wide with a frame of silence at each end, then
/// ReLU. `input` holds each frame's channels together, and so does the result.
fn convolve(conv: &Conv, input: &[f32]) -> Vec<f32> {
    let frames = input.len() / conv.inputs;
    let mut output = Vec::with_capacity(frames.div_ceil(conv.stride) * conv.bias.len());
    for centre in (0..frames).step_by(conv.stride) {
        for (kernel, bias) in conv.weight.chunks_exact(conv.inputs * 3).zip(&conv.bias) {
            let mut sum = *bias;
            for (tap, frame) in [centre.checked_sub(1), Some(centre), Some(centre + 1)].into_iter().enumerate() {
                let Some(frame) = frame.filter(|&frame| frame < frames) else {
                    continue;
                };
                let channels = &input[frame * conv.inputs..(frame + 1) * conv.inputs];
                sum += channels.iter().zip(kernel.chunks_exact(3)).map(|(x, taps)| x * taps[tap]).sum::<f32>();
            }
            output.push(sum.max(0.0));
        }
    }
    output
}

/// How likely each 32 ms window is to hold speech, from 0 to 1.
fn likelihoods(network: &Network, samples: &[f32]) -> Vec<f32> {
    let mut hidden = vec![0f32; HIDDEN];
    let mut cell = vec![0f32; HIDDEN];
    let mut before = [0f32; CONTEXT];
    let mut found = Vec::with_capacity(samples.len() / WINDOW + 1);
    for window in samples.chunks(WINDOW) {
        let mut sound = Vec::with_capacity(CONTEXT * 2 + WINDOW);
        sound.extend_from_slice(&before);
        sound.extend_from_slice(window);
        sound.resize(CONTEXT + WINDOW, 0.0);
        before.copy_from_slice(&sound[WINDOW..]);
        // Mirrored past the end.
        let last = sound.len() - 1;
        for back in 1..=CONTEXT {
            sound.push(sound[last - back]);
        }

        let mut features = Vec::with_capacity(FRAMES * BINS);
        for frame in 0..FRAMES {
            let sound = &sound[frame * HOP..frame * HOP + FFT];
            for bin in 0..BINS {
                let part = |row: usize| dot(sound, &network.basis[row * FFT..(row + 1) * FFT]);
                features.push(part(bin).hypot(part(BINS + bin)));
            }
        }
        for conv in &network.encoder {
            features = convolve(conv, &features);
        }

        let gates: Vec<f32> = (0..HIDDEN * 4)
            .map(|row| {
                let row = row * HIDDEN..(row + 1) * HIDDEN;
                dot(&features, &network.input_weight[row.clone()]) + dot(&hidden, &network.hidden_weight[row])
            })
            .zip(&network.gate_bias)
            .map(|(sum, bias)| sum + bias)
            .collect();
        for unit in 0..HIDDEN {
            let (enter, forget) = (sigmoid(gates[unit]), sigmoid(gates[HIDDEN + unit]));
            let (new, show) = (gates[HIDDEN * 2 + unit].tanh(), sigmoid(gates[HIDDEN * 3 + unit]));
            cell[unit] = forget * cell[unit] + enter * new;
            hidden[unit] = show * cell[unit].tanh();
        }
        let sum: f32 = hidden.iter().zip(&network.out_weight).map(|(h, w)| h.max(0.0) * w).sum();
        found.push(sigmoid(sum + network.out_bias));
    }
    found
}

/// The stretches of speech, in windows.
fn stretches(likelihoods: &[f32]) -> Vec<std::ops::Range<usize>> {
    let mut found = Vec::new();
    let mut start = None;
    let mut last = 0;
    for (window, &likelihood) in likelihoods.iter().enumerate() {
        match start {
            None if likelihood >= STARTS => (start, last) = (Some(window), window),
            Some(_) if likelihood >= CONTINUES => last = window,
            Some(from) if window - last >= ENDS_AFTER => {
                found.push(from..last + 1);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        found.push(from..last + 1);
    }
    found.retain(|stretch| stretch.len() >= MIN_SPEECH);
    found
}

fn network() -> Option<&'static Network> {
    static NETWORK: OnceLock<Option<Network>> = OnceLock::new();
    NETWORK.get_or_init(|| Network::read(MODEL)).as_ref()
}

/// Seconds of 16 kHz mono sound in which somebody speaks.
pub fn spoken_seconds(samples: &[f32]) -> f32 {
    let windows: usize = network()
        .map_or(0, |network| stretches(&likelihoods(network, samples)).iter().map(std::ops::Range::len).sum());
    (windows * WINDOW) as f32 / RATE as f32
}

/// The parts of a piece in which somebody speaks, each with its true start.
/// Empty when nobody does.
pub fn spoken_parts(piece: Piece) -> Vec<Piece> {
    let Some(network) = network() else {
        // Never in practice, and better a made-up line than a lost one.
        return vec![piece];
    };
    let mut parts: Vec<std::ops::Range<usize>> = Vec::new();
    for stretch in stretches(&likelihoods(network, &piece.samples)) {
        let start = (stretch.start * WINDOW).saturating_sub(MARGIN);
        let end = (stretch.end * WINDOW + MARGIN).min(piece.samples.len());
        match parts.last_mut() {
            Some(part) if start <= part.end + MAX_GAP => part.end = end,
            _ => parts.push(start..end),
        }
    }
    parts
        .into_iter()
        .map(|part| {
            let start = piece.start + part.start;
            let mut samples = piece.samples[part].to_vec();
            samples.resize(samples.len().max(SHORTEST), 0.0);
            Piece { start, samples }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_is_read_whole() {
        assert!(Network::read(MODEL).is_some());
        assert!(Network::read(&MODEL[..MODEL.len() - 1]).is_none());
    }

    #[test]
    fn half_floats_are_read() {
        assert_eq!(half(0x3c00), 1.0);
        assert_eq!(half(0xc000), -2.0);
        assert_eq!(half(0x3555), 0.333_251_95);
        assert_eq!(half(0x0001), 2f32.powi(-24));
    }

    #[test]
    fn a_stretch_outlasts_short_dips_and_clicks_are_dropped() {
        let mut likelihoods = vec![0.0; 10];
        likelihoods.extend([0.9, 0.9, 0.1, 0.1, 0.3, 0.9]);
        likelihoods.extend([0.0; 10]);
        likelihoods.push(0.9);
        likelihoods.extend([0.0; 10]);
        assert_eq!(stretches(&likelihoods), vec![10..16]);
    }

    /// For trying real sounds: `VOICE_WAVS=<folder> cargo test -- --ignored
    /// spoken_parts_of_files --nocapture`.
    #[test]
    #[ignore]
    fn spoken_parts_of_files() {
        let folder = std::env::var("VOICE_WAVS").expect("VOICE_WAVS");
        let mut files: Vec<_> = std::fs::read_dir(folder).expect("folder").flatten().map(|f| f.path()).collect();
        files.sort();
        for file in files.iter().filter(|file| file.extension().is_some_and(|e| e == "wav")) {
            let samples = crate::wav::read_mono_16k(file).expect("wav");
            let started = std::time::Instant::now();
            let seconds = samples.len() as f32 / RATE as f32;
            let parts: Vec<String> = spoken_parts(Piece { start: 0, samples })
                .iter()
                .map(|p| format!("{:.2}-{:.2}", p.start as f32 / RATE as f32, (p.start + p.samples.len()) as f32 / RATE as f32))
                .collect();
            println!(
                "{}\t{parts:?}\t{seconds:.1}s in {:.2}s",
                file.file_name().unwrap_or_default().to_string_lossy(),
                started.elapsed().as_secs_f32()
            );
        }
    }
}
