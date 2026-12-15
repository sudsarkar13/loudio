//! Records the microphone natively, with no window or web view involved, so it
//! works while Loudio's window is closed.

use std::{
    path::Path,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
};

use anyhow::{anyhow, bail, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample,
};

/// Below this the microphone is delivering silence, which on macOS is what a
/// missing microphone permission looks like.
pub const SILENCE_PEAK: f32 = 0.001;

pub struct Recorder {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    /// Loudest sample since the last read, as the bits of an `f32`.
    level: Arc<AtomicU32>,
    sample_rate: u32,
}

pub struct Clip {
    /// 16 kHz mono, ready for the speech engine.
    pub samples: Vec<f32>,
    pub peak: f32,
}

impl Recorder {
    pub fn start() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or_else(|| anyhow!("No microphone was found."))?;
        let supported = device.default_input_config()?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();

        let samples = Arc::new(Mutex::new(Vec::new()));
        let level = Arc::new(AtomicU32::new(0));
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, &samples, &level)?,
            SampleFormat::I16 => build::<i16>(&device, &config, &samples, &level)?,
            SampleFormat::U16 => build::<u16>(&device, &config, &samples, &level)?,
            SampleFormat::I32 => build::<i32>(&device, &config, &samples, &level)?,
            other => bail!("This microphone's audio format is not supported ({other})."),
        };
        stream.play()?;

        Ok(Self {
            stream,
            samples,
            level,
            sample_rate: config.sample_rate.0,
        })
    }

    /// How loud it has been since the last call, from 0 to 1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.swap(0, Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    pub fn finish(self) -> Result<Clip> {
        drop(self.stream);
        let raw = self
            .samples
            .lock()
            .map_err(|_| anyhow!("The recording is in a bad state."))?
            .clone();
        let peak = raw.iter().fold(0.0_f32, |peak, &sample| peak.max(sample.abs()));
        Ok(Clip {
            samples: crate::wav::resample(&raw, self.sample_rate),
            peak,
        })
    }
}

/// Writes the clip where the speech engine can read it.
pub fn save(clip: &Clip, path: &Path) -> Result<()> {
    crate::wav::write_mono_16k(path, &clip.samples)
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    samples: &Arc<Mutex<Vec<f32>>>,
    level: &Arc<AtomicU32>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let samples = Arc::clone(samples);
    let level = Arc::clone(level);

    Ok(device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let Ok(mut samples) = samples.lock() else {
                return;
            };
            let mut loudest = 0.0_f32;
            for frame in data.chunks(channels) {
                let sum: f32 = frame.iter().map(|&s| f32::from_sample(s)).sum();
                let mono = sum / channels as f32;
                loudest = loudest.max(mono.abs());
                samples.push(mono);
            }
            // Keep the loudest value until the next read.
            let current = f32::from_bits(level.load(Ordering::Relaxed));
            if loudest > current {
                level.store(loudest.to_bits(), Ordering::Relaxed);
            }
        },
        |error| eprintln!("Microphone stream error: {error}"),
        None,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kept in `DICTATION_OUT` when that is set, to try the engine on it.
    #[test]
    #[ignore = "opens the microphone for twelve seconds"]
    fn the_microphone_is_heard() {
        let recorder = Recorder::start().expect("start");
        let rate = recorder.sample_rate;
        std::thread::sleep(std::time::Duration::from_secs(12));
        let clip = recorder.finish().expect("finish");
        if let Ok(path) = std::env::var("DICTATION_OUT") {
            save(&clip, Path::new(&path)).expect("save");
        }
        eprintln!("{rate} Hz, {} samples at 16 kHz, peak {:.4}", clip.samples.len(), clip.peak);
        assert!(clip.samples.len() > 16_000);
    }
}
