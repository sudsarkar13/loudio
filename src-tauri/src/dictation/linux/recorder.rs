//! Records the microphone for dictation by reading the sound server's own
//! recorder, so no window is involved and nothing is linked in. The capture
//! library the notes use never delivered a sound on some PipeWire setups.

use std::{
    io::Read,
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use anyhow::{anyhow, Result};

/// Below this the microphone is delivering silence.
pub const SILENCE_PEAK: f32 = 0.001;

/// Recorders to try, in order: 16 kHz mono floats on standard output.
const RECORDERS: &[(&str, &[&str])] = &[
    ("pw-record", &["--raw", "--rate", "16000", "--channels", "1", "--format", "f32", "-"]),
    ("parec", &["--raw", "--rate=16000", "--channels=1", "--format=float32le"]),
];

/// The recorder is still sending the last of what was said this long after the
/// key is let go.
const TAIL: Duration = Duration::from_millis(200);

pub struct Clip {
    /// 16 kHz mono, ready for the speech engine.
    pub samples: Vec<f32>,
    pub peak: f32,
}

pub struct Recorder {
    child: Child,
    samples: Arc<Mutex<Vec<f32>>>,
    /// Loudest sample since the last read, as the bits of an `f32`.
    level: Arc<AtomicU32>,
    reader: Option<JoinHandle<()>>,
}

impl Recorder {
    pub fn start() -> Result<Self> {
        let mut child = spawn()?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("The recorder gave no sound."))?;
        let samples = Arc::new(Mutex::new(Vec::new()));
        let level = Arc::new(AtomicU32::new(0));
        let reader = {
            let (samples, level) = (Arc::clone(&samples), Arc::clone(&level));
            thread::spawn(move || read(stdout, &samples, &level))
        };
        Ok(Self { child, samples, level, reader: Some(reader) })
    }

    /// How loud it has been since the last call, from 0 to 1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.swap(0, Ordering::Relaxed)).clamp(0.0, 1.0)
    }

    pub fn finish(mut self) -> Result<Clip> {
        thread::sleep(TAIL);
        // Ends the recorder; what it already sent is still read.
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        let samples = self
            .samples
            .lock()
            .map_err(|_| anyhow!("The recording is in a bad state."))?
            .clone();
        let peak = samples.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        Ok(Clip { samples, peak })
    }
}

/// A recording given up on must not leave the microphone open.
impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn() -> Result<Child> {
    for (program, args) in RECORDERS {
        match Command::new(program)
            .args(*args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => return Ok(child),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(anyhow!("Could not start {program}: {error}")),
        }
    }
    Err(anyhow!(
        "Recording needs pw-record (package pipewire-bin) or parec (package pulseaudio-utils)."
    ))
}

/// Reads the recorder's floats into `samples` until it ends.
fn read(mut stdout: ChildStdout, samples: &Mutex<Vec<f32>>, level: &AtomicU32) {
    let mut buffer = [0u8; 4096];
    // A float can be split between two reads.
    let mut carry: Vec<u8> = Vec::new();
    while let Ok(count) = stdout.read(&mut buffer) {
        if count == 0 {
            break;
        }
        carry.extend_from_slice(&buffer[..count]);
        let whole = carry.len() - carry.len() % 4;
        let Ok(mut samples) = samples.lock() else {
            break;
        };
        let start = samples.len();
        samples.extend(
            carry[..whole]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        );
        let loudest = samples[start..].iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        // Non-negative floats order the same as their bits.
        level.fetch_max(loudest.to_bits(), Ordering::Relaxed);
        carry.drain(..whole);
    }
}

/// Writes the clip where the speech engine can read it.
pub fn save(clip: &Clip, path: &Path) -> Result<()> {
    crate::wav::write_mono_16k(path, &clip.samples)
}
