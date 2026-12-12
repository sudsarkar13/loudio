//! Records the microphone for dictation by reading the sound server's own
//! recorder, so no window is involved and nothing is linked in. The capture
//! library the notes use never delivered a sound on some PipeWire setups.

use std::{
    io::Read,
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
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
        let reader = {
            let samples = Arc::clone(&samples);
            thread::spawn(move || read(stdout, &samples))
        };
        Ok(Self { child, samples, reader: Some(reader) })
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
fn read(mut stdout: ChildStdout, samples: &Mutex<Vec<f32>>) {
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
        samples.extend(
            carry[..whole]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        );
        carry.drain(..whole);
    }
}

/// Writes the clip where the speech engine can read it.
pub fn save(clip: &Clip, path: &Path) -> Result<()> {
    crate::wav::write_mono_16k(path, &clip.samples)
}
