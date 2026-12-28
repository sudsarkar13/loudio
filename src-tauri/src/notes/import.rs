//! Makes a note from a recording made elsewhere: a phone's voice memo, a call
//! saved by Zoom, a video.
//!
//! The file becomes the note's sound and goes through the same steps as a live
//! note: cut at its pauses, transcribed, speakers told apart, summarised.
//! Everyone is on one track, so nobody is labelled "You".

use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
};

use anyhow::{anyhow, Result};
use tauri::AppHandle;

use super::{
    log, others_audio_path,
    segmenter::{Piece, Segmenter, RATE},
    store::{self, Note},
    transcribe_all, wav_seconds, Source,
};

/// One import at a time: each keeps the speech engine busy for minutes.
static IMPORTING: AtomicBool = AtomicBool::new(false);

struct Importing;

impl Importing {
    fn begin() -> Option<Self> {
        (!IMPORTING.swap(true, Ordering::SeqCst)).then_some(Self)
    }
}

impl Drop for Importing {
    fn drop(&mut self) {
        IMPORTING.store(false, Ordering::SeqCst);
    }
}

/// A recording's loudest sample is brought up to this, so that a phone left
/// across the table is not taken for silence.
const FULL_PEAK: f32 = 0.9;
/// Past this, the room's noise would be brought up with the voices.
const MAX_GAIN: f32 = 10.0;

fn gain_for(peak: f32) -> f32 {
    if peak <= 0.0 {
        return 1.0;
    }
    (FULL_PEAK / peak).clamp(1.0, MAX_GAIN)
}

/// Reads the file and starts writing it up. Returns once the sound could be
/// read; the transcript then fills in while the note is open.
pub async fn import(app: &AppHandle, file: &Path) -> Result<Note> {
    let busy = Importing::begin()
        .ok_or_else(|| anyhow!("A recording is already being imported. Try again when it is done."))?;
    if !file.is_file() {
        return Err(anyhow!("That file could not be found."));
    }
    if crate::binaries::detect_ffmpeg_bin().await.is_none() {
        return Err(anyhow!("ffmpeg is needed to read recordings. Install it from Help > System Readiness."));
    }

    // Named as a note's sound, so that one left by a crash is cleaned up.
    let sound = others_audio_path(app, &uuid::Uuid::new_v4().to_string())?;
    if let Err(error) = crate::binaries::convert_audio_to_wav_16k(file, &sound).await {
        let _ = std::fs::remove_file(&sound);
        log(app, "warn", format!("A recording could not be read: {error:#}"), serde_json::Value::Null);
        return Err(anyhow!("Loudio could not find any sound it can read in that file."));
    }
    let seconds = wav_seconds(&sound);
    if seconds < 1.0 {
        let _ = std::fs::remove_file(&sound);
        return Err(anyhow!("There is no sound in that file."));
    }

    let title = file
        .file_stem()
        .map(|name| name.to_string_lossy().trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Imported recording".into());
    let note = store::create_imported(app, title, (seconds * 1000.0) as u64)?;
    let kept = others_audio_path(app, &note.id)?;
    if let Err(error) = std::fs::rename(&sound, &kept) {
        let _ = std::fs::remove_file(&sound);
        let _ = store::delete(app, &note.id);
        return Err(error.into());
    }

    // Few pieces wait at a time: a long recording would not fit in memory.
    let (pieces_tx, pieces_rx) = mpsc::sync_channel::<(Source, Piece)>(2);
    let reader_app = app.clone();
    thread::spawn(move || {
        match read_pieces(&kept, &pieces_tx) {
            Ok(_) => log(&reader_app, "info", "A recording was read".into(), serde_json::Value::Null),
            Err(error) => log(&reader_app, "error", format!("Reading a recording stopped: {error:#}"), serde_json::Value::Null),
        }
    });
    let app = app.clone();
    let note_id = note.id.clone();
    tauri::async_runtime::spawn(async move {
        let _busy = busy;
        // Its length is already known.
        transcribe_all(&app, &note_id, pieces_rx, &AtomicU64::new(0)).await;
    });
    Ok(note)
}

/// Cuts the sound at its pauses and hands the pieces on, until the end or
/// until nobody is listening because the note was deleted.
fn read_pieces(sound: &Path, pieces: &mpsc::SyncSender<(Source, Piece)>) -> Result<()> {
    const SCALE: f32 = 32_768.0;
    let mut peak = 0f32;
    for sample in hound::WavReader::open(sound)?.samples::<i16>() {
        peak = peak.max((f32::from(sample?) / SCALE).abs());
    }
    let gain = gain_for(peak);

    let mut reader = hound::WavReader::open(sound)?;
    let mut samples = reader.samples::<i16>();
    let mut segmenter = Segmenter::default();
    loop {
        let block = samples
            .by_ref()
            .take(RATE)
            .map(|sample| sample.map(|value| f32::from(value) / SCALE * gain))
            .collect::<Result<Vec<f32>, _>>()?;
        if block.is_empty() {
            break;
        }
        for piece in segmenter.push(&block) {
            if pieces.send((Source::Others, piece)).is_err() {
                return Ok(());
            }
        }
    }
    if let Some(piece) = segmenter.finish() {
        let _ = pieces.send((Source::Others, piece));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_recording_is_brought_up_and_a_loud_one_left_alone() {
        assert_eq!(gain_for(1.0), 1.0);
        assert!((gain_for(0.3) - 3.0).abs() < 0.001);
        assert_eq!(gain_for(0.001), MAX_GAIN);
        assert_eq!(gain_for(0.0), 1.0);
    }

    #[test]
    fn a_quiet_recording_is_cut_into_pieces_at_their_true_times() {
        // Speech-like bursts too quiet for the segmenter as recorded.
        let path = std::env::temp_dir().join(format!("loudio-import-{}.wav", uuid::Uuid::new_v4()));
        let burst = |seconds: usize| {
            (0..RATE * seconds).map(|i| 0.006 * (i as f32 * 0.17).sin()).collect::<Vec<f32>>()
        };
        let sound = [burst(5), vec![0.0; RATE * 60], burst(5)].concat();
        crate::wav::write_mono_16k(&path, &sound).expect("written");

        let (tx, rx) = mpsc::sync_channel(8);
        read_pieces(&path, &tx).expect("read");
        drop(tx);
        let _ = std::fs::remove_file(&path);
        let starts: Vec<usize> = rx.iter().map(|(_, piece)| piece.start / RATE).collect();
        assert_eq!(starts.len(), 2);
        assert!(starts[0] < 2);
        assert!((60..=66).contains(&starts[1]), "{starts:?}");
    }
}
