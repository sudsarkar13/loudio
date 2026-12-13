//! Labels a finished note's speakers again from its recording, when the person
//! says how many spoke. The number is the hardest part to hear: a call changes
//! how a voice sounds from minute to minute, and one person becomes several.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use tauri::AppHandle;

use super::{
    speakers::{self, Turn},
    store::{self, Note},
    summarize,
};

const MOST: u32 = 20;

fn sound_path(app: &AppHandle, note_id: &str) -> Result<PathBuf> {
    Ok(crate::paths::work_dir(app)?.join(format!("relabel-{note_id}.wav")))
}

/// Deletes sound left by a Loudio that was closed while labelling.
pub fn clean_up(app: &AppHandle) {
    let Ok(entries) = crate::paths::work_dir(app).and_then(|dir| Ok(std::fs::read_dir(dir)?)) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with("relabel-") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub async fn relabel(app: &AppHandle, note_id: &str, count: u32) -> Result<Note> {
    if !(1..=MOST).contains(&count) {
        return Err(anyhow!("Choose between 1 and {MOST} speakers."));
    }
    let note = store::load(app, note_id)?;
    if note.status != "done" {
        return Err(anyhow!("This note is still being written. Try again when it is done."));
    }
    let recording = store::recording_path(app, note_id)?;
    if !recording.exists() {
        return Err(anyhow!("The recording was deleted, so its voices cannot be heard again."));
    }
    let turns = if count == 1 {
        // Nobody to tell apart.
        vec![Turn { start: 0.0, end: f32::MAX, speaker: 0 }]
    } else {
        let sound = sound_path(app, note_id)?;
        let heard = match take_call_sound(&recording, &sound, note.imported).await {
            Ok(()) => speakers::diarize(app, &sound, Some(count)).await,
            Err(error) => Err(error),
        };
        let _ = std::fs::remove_file(&sound);
        heard?
    };
    if turns.is_empty() {
        return Err(anyhow!("No voices were found in the recording."));
    }

    // Loaded again: it can have been renamed or deleted meanwhile.
    let mut note = store::load(app, note_id)?;
    apply(&mut note, &turns);
    store::save_if_kept(app, &note)?;
    if names_a_number(&note) {
        // "Speaker 7 will call" may be nobody now. The title is the person's.
        let title = note.title.clone();
        if summarize::summarize(app, &mut note).await.is_ok() {
            note.title = title;
            // Lines and names can have been corrected while it was written.
            if let Ok(now) = store::load(app, note_id) {
                note = Note {
                    summary: note.summary,
                    decisions: note.decisions,
                    action_items: note.action_items,
                    ..now
                };
            }
            store::save_if_kept(app, &note)?;
        }
    }
    Ok(note)
}

/// The others' side of a recording as the speaker engine wants it. An import
/// has everybody on one track.
async fn take_call_sound(recording: &Path, sound: &Path, imported: bool) -> Result<()> {
    let ffmpeg = crate::binaries::detect_ffmpeg_bin()
        .await
        .ok_or_else(|| anyhow!("ffmpeg is needed to read the recording. Install it from Help > System Readiness."))?;
    let mut args: Vec<String> = ["-y", "-nostdin", "-loglevel", "error", "-i"].map(String::from).to_vec();
    args.push(recording.to_string_lossy().to_string());
    if !imported {
        args.extend(["-af", "pan=mono|c0=c1"].map(String::from));
    }
    args.extend(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"].map(String::from));
    args.push(sound.to_string_lossy().to_string());
    crate::process::run_command(&ffmpeg, &args).await.context("The recording could not be read")?;
    Ok(())
}

/// Gives each line its new speaker, and each new speaker the name whose lines
/// they mostly have.
fn apply(note: &mut Note, turns: &[Turn]) {
    let before = std::mem::take(&mut note.speaker_names);
    // How long (ms) each new speaker says what was under each name.
    let mut shared: std::collections::BTreeMap<(u32, String), u64> = Default::default();
    for segment in note.segments.iter_mut().filter(|segment| segment.source == "others") {
        let end = segment.end_ms.unwrap_or(segment.start_ms + 5_000);
        let name = segment.speaker.and_then(|number| before.get(number as usize - 1)).map(|name| name.trim());
        segment.speaker = speakers::speaker_for(turns, segment.start_ms, end);
        if let (Some(number), Some(name)) = (segment.speaker, name.filter(|name| !name.is_empty())) {
            *shared.entry((number, name.to_string())).or_default() += end.saturating_sub(segment.start_ms);
        }
    }
    let mut pairs: Vec<((u32, String), u64)> = shared.into_iter().collect();
    pairs.sort_by_key(|(_, length)| std::cmp::Reverse(*length));
    for ((number, name), _) in pairs {
        let index = number as usize - 1;
        let is_named = note.speaker_names.get(index).is_some_and(|name| !name.is_empty());
        if is_named || note.speaker_names.contains(&name) {
            continue;
        }
        if note.speaker_names.len() <= index {
            note.speaker_names.resize(index + 1, String::new());
        }
        note.speaker_names[index] = name;
    }
}

/// Whether the written notes call somebody by number.
fn names_a_number(note: &Note) -> bool {
    note.summary.iter().chain(&note.decisions).chain(&note.action_items).any(|text| {
        text.split("Speaker ").skip(1).any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(speakers: &[u32], names: &[&str]) -> Note {
        let segments: Vec<serde_json::Value> = speakers
            .iter()
            .enumerate()
            .map(|(index, speaker)| {
                serde_json::json!({
                    "source": "others", "startMs": index * 10_000, "endMs": index * 10_000 + 9_000,
                    "text": "Hello.", "speaker": speaker,
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "id": "n", "title": "", "createdAtMs": 0, "status": "done",
            "segments": segments, "speakerNames": names,
        }))
        .expect("note")
    }

    fn turn(start: f32, end: f32, speaker: u32) -> Turn {
        Turn { start, end, speaker }
    }

    #[test]
    fn names_follow_the_lines_they_were_given_to() {
        // Four voices were heard for two people, and two were named.
        let mut note = note(&[1, 2, 3, 4, 1], &["", "Ben", "Asha", ""]);
        // Now lines 1, 3 and 5 are one person, 2 and 4 the other.
        apply(&mut note, &[turn(0.0, 9.5, 7), turn(10.0, 19.5, 2), turn(20.0, 29.5, 7), turn(30.0, 39.5, 2), turn(40.0, 49.5, 7)]);
        assert_eq!(note.segments.iter().map(|s| s.speaker).collect::<Vec<_>>(), [Some(1), Some(2), Some(1), Some(2), Some(1)]);
        assert_eq!(note.speaker_names, ["Asha", "Ben"]);
    }

    #[test]
    fn a_name_goes_to_one_speaker_only() {
        let mut note = note(&[1, 1, 1], &["Asha"]);
        apply(&mut note, &[turn(0.0, 19.5, 0), turn(20.0, 29.5, 1)]);
        assert_eq!(note.speaker_names, ["Asha"]);
        assert_eq!(note.segments[2].speaker, Some(2));
    }

    #[test]
    fn one_speaker_takes_every_line_of_the_call_but_not_yours() {
        let mut note = note(&[1, 2, 3], &[]);
        note.segments[1].source = "you".into();
        note.segments[1].speaker = None;
        apply(&mut note, &[turn(0.0, f32::MAX, 0)]);
        assert_eq!(note.segments.iter().map(|s| s.speaker).collect::<Vec<_>>(), [Some(1), None, Some(1)]);
    }

    #[test]
    fn a_number_in_the_summary_is_noticed() {
        let mut note = note(&[1], &[]);
        note.summary = Some("The speaker 2 sold is broken. Speakers agreed.".into());
        assert!(!names_a_number(&note));
        note.action_items = vec!["Speaker 3 will call".into()];
        assert!(names_a_number(&note));
    }
}
