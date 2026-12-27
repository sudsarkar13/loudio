//! Native microphone capture, independent of any window or webview.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};

use anyhow::{anyhow, bail, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample,
};

#[derive(Default)]
struct Buffer {
    samples: Vec<f32>,
    first_at: Option<Instant>,
}

pub struct Recording {
    stream: cpal::Stream,
    buffer: Arc<Mutex<Buffer>>,
    started: Instant,
    sample_rate: u32,
}

pub struct Clip {
    pub seconds: f32,
    pub peak: f32,
    /// How long after the key press audio first arrived: the part of the first
    /// word that would be clipped.
    pub first_sample_ms: Option<u128>,
}

impl Recording {
    pub fn start() -> Result<Self> {
        let started = Instant::now();
        let device = cpal::default_host()
            .default_input_device()
            .ok_or_else(|| anyhow!("no input device"))?;
        let supported = device.default_input_config()?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let buffer = Arc::new(Mutex::new(Buffer::default()));

        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, buffer.clone())?,
            SampleFormat::I16 => build::<i16>(&device, &config, buffer.clone())?,
            SampleFormat::U16 => build::<u16>(&device, &config, buffer.clone())?,
            SampleFormat::I32 => build::<i32>(&device, &config, buffer.clone())?,
            other => bail!("unsupported sample format {other}"),
        };
        stream.play()?;

        Ok(Self {
            stream,
            buffer,
            started,
            sample_rate: config.sample_rate.0,
        })
    }

    pub fn finish(self, path: &Path) -> Result<Clip> {
        drop(self.stream);
        let buffer = self
            .buffer
            .lock()
            .map_err(|_| anyhow!("audio buffer poisoned"))?;

        let mut writer = hound::WavWriter::create(
            path,
            hound::WavSpec {
                channels: 1,
                sample_rate: self.sample_rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        let mut peak = 0.0_f32;
        for &sample in &buffer.samples {
            peak = peak.max(sample.abs());
            writer.write_sample((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)?;
        }
        writer.finalize()?;

        Ok(Clip {
            seconds: buffer.samples.len() as f32 / self.sample_rate as f32,
            peak,
            first_sample_ms: buffer
                .first_at
                .map(|at| at.duration_since(self.started).as_millis()),
        })
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buffer: Arc<Mutex<Buffer>>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let Ok(mut buffer) = buffer.lock() else {
                return;
            };
            buffer.first_at.get_or_insert_with(Instant::now);
            for frame in data.chunks(channels) {
                let sum: f32 = frame.iter().map(|&s| f32::from_sample(s)).sum();
                buffer.samples.push(sum / channels as f32);
            }
        },
        |error| eprintln!("audio stream error: {error}"),
        None,
    )?)
}
