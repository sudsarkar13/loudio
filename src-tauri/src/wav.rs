//! Reads a recording into the form whisper.cpp takes: 16 kHz mono samples.
//!
//! The desktop leaves this to ffmpeg. Android has none, and its captures come
//! from the webview as wav at the device's own sample rate.

use std::path::Path;

use anyhow::{Context, Result};

pub const TARGET_RATE: u32 = 16_000;

pub fn read_mono_16k(path: &Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(path)
        .with_context(|| format!("Not a readable wav file: {}", path.display()))?;
    let spec = reader.spec();

    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = (1_u64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .samples::<i32>()
                .map(|sample| sample.map(|value| value as f32 / scale))
                .collect::<Result<_, _>>()?
        }
    };

    let channels = usize::from(spec.channels.max(1));
    let mono: Vec<f32> = samples
        .chunks(channels)
        .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
        .collect();

    Ok(resample(&mono, spec.sample_rate))
}

/// Each output sample is the average of the input it covers, which filters out
/// most of what would otherwise alias when lowering the rate.
fn resample(input: &[f32], rate: u32) -> Vec<f32> {
    if rate == TARGET_RATE || rate == 0 || input.is_empty() {
        return input.to_vec();
    }

    let step = f64::from(rate) / f64::from(TARGET_RATE);
    let length = (input.len() as f64 / step) as usize;

    (0..length)
        .map(|index| {
            let start = ((index as f64 * step) as usize).min(input.len() - 1);
            let end = (((index + 1) as f64 * step).ceil() as usize).clamp(start + 1, input.len());
            let window = &input[start..end];
            window.iter().sum::<f32>() / window.len() as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowering_the_rate_keeps_the_duration() {
        assert_eq!(resample(&vec![0.0; 48_000], 48_000).len(), 16_000);
        assert_eq!(resample(&vec![0.0; 44_100], 44_100).len(), 16_000);
        assert_eq!(resample(&vec![0.0; 8_000], 8_000).len(), 16_000);
    }

    #[test]
    fn a_steady_signal_stays_steady() {
        let output = resample(&vec![0.5; 4_410], 44_100);
        assert!(output.iter().all(|&sample| (sample - 0.5).abs() < 1e-6));
    }

    #[test]
    fn a_stereo_wav_is_mixed_down_and_resampled() {
        let path = std::env::temp_dir().join(format!("loudio-wav-{}.wav", std::process::id()));
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 32_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for _ in 0..3_200 {
            writer.write_sample(16_384_i16).unwrap();
            writer.write_sample(0_i16).unwrap();
        }
        writer.finalize().unwrap();

        let samples = read_mono_16k(&path).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(samples.len(), 1_600);
        assert!((samples[0] - 0.25).abs() < 1e-3);
    }
}
