//! Records for notes on Linux through the sound server's own recorder. The
//! capture library delivered no sound at all on some PipeWire setups, as it did
//! for dictation, so this gives the notes the same blocks of 16 kHz mono floats
//! it does elsewhere: the microphone, or what the computer plays.

use std::{
    io::Read as _,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};
use capture_system_or_process_audio::{CaptureTarget, Stop, TargetKind};

/// What a read returns, as the capture library's does.
pub struct Read {
    pub frames: usize,
}

pub struct Capture {
    child: Child,
    chunks: Receiver<Vec<u8>>,
    pending: Vec<u8>,
}

/// Recorders to try, in order.
const RECORDERS: &[&str] = &["pw-record", "parec"];

/// Whether something that can record is installed.
pub fn available() -> bool {
    RECORDERS.iter().any(|name| {
        Command::new(name)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    })
}

impl Capture {
    pub fn start(target: &CaptureTarget) -> Result<Self> {
        let mut child = spawn(target)?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("The recorder gave no sound."))?;
        let (sender, chunks) = mpsc::channel();
        thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(count) = stdout.read(&mut buffer) {
                if count == 0 || sender.send(buffer[..count].to_vec()).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, chunks, pending: Vec::new() })
    }

    /// Up to `frames` frames, waiting at most `timeout` for them.
    pub fn read_into(
        &mut self,
        destination: &mut [u8],
        frames: usize,
        timeout: Duration,
    ) -> Result<Read, String> {
        let wanted = frames * 4;
        let deadline = Instant::now() + timeout;
        while self.pending.len() < wanted {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match self.chunks.recv_timeout(left) {
                Ok(chunk) => self.pending.extend(chunk),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    if self.pending.is_empty() {
                        return Err("The recorder ended.".into());
                    }
                    break;
                }
            }
        }
        let take = self.pending.len().min(wanted) / 4 * 4;
        destination[..take].copy_from_slice(&self.pending[..take]);
        self.pending.drain(..take);
        Ok(Read { frames: take / 4 })
    }

    pub fn stop(&mut self, _how: Stop) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn wait_cleanup(&mut self, _wait: Duration) {}
}

/// A recording given up on must not leave the microphone open.
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn spawn(target: &CaptureTarget) -> Result<Child> {
    let named = target.device_id().map(|id| id.to_string());
    for program in RECORDERS {
        let mut command = Command::new(program);
        match *program {
            "pw-record" => {
                command.args(["--raw", "--rate", "16000", "--channels", "1", "--format", "f32"]);
                match (target.kind(), &named) {
                    (TargetKind::DefaultOutput, _) => {
                        command.args(["-P", "stream.capture.sink=true"]);
                    }
                    (TargetKind::InputDevice | TargetKind::Device, Some(id)) => {
                        command.args(["--target", id]);
                    }
                    _ => {}
                }
                command.arg("-");
            }
            _ => {
                command.args(["--raw", "--rate=16000", "--channels=1", "--format=float32le"]);
                match (target.kind(), &named) {
                    (TargetKind::DefaultOutput, _) => {
                        command.arg("--device=@DEFAULT_MONITOR@");
                    }
                    (TargetKind::InputDevice | TargetKind::Device, Some(id)) => {
                        command.arg(format!("--device={id}"));
                    }
                    _ => {}
                }
            }
        }
        match command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(child) => return Ok(child),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(anyhow!("Could not start {program}: {error}")),
        }
    }
    Err(anyhow!(
        "Recording needs pw-record (package pipewire-bin) or parec (package pulseaudio-utils)."
    ))
}
