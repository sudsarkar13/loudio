//! Notes on disk: one JSON file per note, written whole and moved into place, so
//! a crash during a long meeting loses at most the piece being transcribed.

use std::{fs, path::PathBuf};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::paths::app_data_dir;

pub const CHANGED_EVENT: &str = "notes://changed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    /// "you" (the microphone) or "others" (the computer's sound output).
    pub source: String,
    /// Since the note started.
    pub start_ms: u64,
    /// Where the piece ends, for matching it to a speaker.
    #[serde(default)]
    pub end_ms: Option<u64>,
    pub text: String,
    /// What Loudio wrote, once the person has corrected the line: with the
    /// recording, a pair to train a speech model on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<String>,
    /// Which of the others spoke, from 1, once speakers are told apart.
    #[serde(default)]
    pub speaker: Option<u32>,
    /// When each word was said, kept only until speakers are told apart, to
    /// split the line where the voice changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<crate::transcription::TimedWord>,
}

/// Someone on the call, named by the meeting page.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Participant {
    pub name: String,
    /// The person taking the notes.
    pub you: bool,
    /// When they were first and last seen, since the note started.
    pub joined_ms: u64,
    pub last_seen_ms: u64,
    /// How much of the transcript is theirs; 0 when they said nothing. `None`
    /// when the page did not show who was speaking.
    pub spoke_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    #[serde(default)]
    pub ended_at_ms: Option<u64>,
    /// "recording", "transcribing" (an imported file), "labelling",
    /// "summarizing" or "done".
    pub status: String,
    /// Made from a recording file, with everyone on one track.
    #[serde(default)]
    pub imported: bool,
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub decisions: Vec<String>,
    #[serde(default)]
    pub action_items: Vec<String>,
    /// Names given to the speakers: the first is Speaker 1's. Empty means
    /// "Speaker 1" and so on.
    #[serde(default)]
    pub speaker_names: Vec<String>,
    /// Everyone who was on the call, when the meeting page could be read.
    #[serde(default)]
    pub participants: Vec<Participant>,
    /// Something the reader should know, such as only the microphone being
    /// recorded.
    #[serde(default)]
    pub problem: Option<String>,
}

/// What the list of notes shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteListing {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    pub ended_at_ms: Option<u64>,
    pub status: String,
    pub words: usize,
}

fn notes_dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_data_dir(app)?.join("notes");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn note_path(app: &AppHandle, id: &str) -> Result<PathBuf> {
    // Only ids Loudio made: anything else could name a file outside the folder.
    let id = Uuid::parse_str(id).map_err(|_| anyhow!("Not a note: {id}"))?;
    Ok(notes_dir(app)?.join(format!("{id}.json")))
}

/// Where a note's recording is kept: beside the note, so deleting one finds
/// the other.
pub fn recording_path(app: &AppHandle, id: &str) -> Result<PathBuf> {
    Ok(note_path(app, id)?.with_extension("m4a"))
}

/// A note's kept recording.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub path: String,
    pub bytes: u64,
}

pub fn recording(app: &AppHandle, id: &str) -> Result<Option<Recording>> {
    let path = recording_path(app, id)?;
    Ok(fs::metadata(&path)
        .ok()
        .map(|meta| Recording { path: path.to_string_lossy().to_string(), bytes: meta.len() }))
}

pub fn delete_recording(app: &AppHandle, id: &str) -> Result<()> {
    match fs::remove_file(recording_path(app, id)?) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let _ = app.emit(CHANGED_EVENT, id);
    Ok(())
}

/// What a line of the transcript is labelled with: "You", a speaker's name,
/// "Speaker 2", or "Others" before speakers are told apart.
pub fn speaker_label(note: &Note, segment: &Segment) -> String {
    if segment.source == "you" {
        return "You".into();
    }
    match segment.speaker {
        Some(number) => note
            .speaker_names
            .get(number as usize - 1)
            .map(|name| name.trim())
            .filter(|name| !name.is_empty())
            .map_or_else(|| format!("Speaker {number}"), str::to_string),
        None if note.imported => "Speaker".into(),
        None => "Others".into(),
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn new_note(title: String, status: &str) -> Note {
    Note {
        id: Uuid::new_v4().to_string(),
        title,
        created_at_ms: now_ms(),
        ended_at_ms: None,
        status: status.into(),
        imported: false,
        segments: Vec::new(),
        summary: None,
        decisions: Vec::new(),
        action_items: Vec::new(),
        speaker_names: Vec::new(),
        participants: Vec::new(),
        problem: None,
    }
}

pub fn create(app: &AppHandle, title: String) -> Result<Note> {
    let note = new_note(title, "recording");
    save(app, &note)?;
    Ok(note)
}

/// A note for a recording file that lasts `length_ms`.
pub fn create_imported(app: &AppHandle, title: String, length_ms: u64) -> Result<Note> {
    let mut note = new_note(title, "transcribing");
    note.imported = true;
    note.ended_at_ms = Some(note.created_at_ms + length_ms);
    save(app, &note)?;
    Ok(note)
}

pub fn exists(app: &AppHandle, id: &str) -> bool {
    note_path(app, id).is_ok_and(|path| path.exists())
}

/// Saves a note unless it was deleted while it was being written up, which
/// would bring it back.
pub fn save_if_kept(app: &AppHandle, note: &Note) -> Result<()> {
    if exists(app, &note.id) {
        save(app, note)?;
    }
    Ok(())
}

pub fn save(app: &AppHandle, note: &Note) -> Result<()> {
    let path = note_path(app, &note.id)?;
    let partial = path.with_extension("json.part");
    fs::write(&partial, serde_json::to_vec(note)?)
        .with_context(|| format!("Could not write {}", partial.display()))?;
    fs::rename(&partial, &path)?;
    let _ = app.emit(CHANGED_EVENT, &note.id);
    Ok(())
}

pub fn load(app: &AppHandle, id: &str) -> Result<Note> {
    let path = note_path(app, id)?;
    let bytes = fs::read(&path).with_context(|| format!("No note {id}"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn list(app: &AppHandle) -> Result<Vec<NoteListing>> {
    let mut notes: Vec<NoteListing> = fs::read_dir(notes_dir(app)?)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| fs::read(path).ok())
        .filter_map(|bytes| serde_json::from_slice::<Note>(&bytes).ok())
        .map(|note| NoteListing {
            words: note
                .segments
                .iter()
                .map(|segment| segment.text.split_whitespace().count())
                .sum(),
            id: note.id,
            title: note.title,
            created_at_ms: note.created_at_ms,
            ended_at_ms: note.ended_at_ms,
            status: note.status,
        })
        .collect();
    notes.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
    Ok(notes)
}

pub fn delete(app: &AppHandle, id: &str) -> Result<()> {
    delete_recording(app, id)?;
    let path = note_path(app, id)?;
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let _ = app.emit(CHANGED_EVENT, id);
    Ok(())
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether a line heard on the microphone is the call coming out of the
/// speakers: without headphones the microphone hears the others too.
pub fn is_echo(text: &str, start_ms: u64, segments: &[Segment]) -> bool {
    let mine = words(text);
    if mine.len() < 3 {
        return false;
    }
    segments
        .iter()
        .filter(|segment| segment.source == "others")
        .filter(|segment| segment.start_ms.abs_diff(start_ms) <= 15_000)
        .any(|segment| {
            let theirs: std::collections::HashSet<String> = words(&segment.text).into_iter().collect();
            let shared = mine.iter().filter(|word| theirs.contains(*word)).count();
            shared * 10 >= mine.len() * 6
        })
}

/// Removes lines heard on the microphone that turn out to be `others`, the
/// call from the speakers. Needed because pieces finish transcribing in any
/// order: the microphone's copy is often written before the call's own.
pub fn drop_echoes_of(segments: &mut Vec<Segment>, others: &Segment) {
    segments.retain(|segment| {
        segment.source != "you"
            || !is_echo(&segment.text, segment.start_ms, std::slice::from_ref(others))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn others(start_ms: u64, text: &str) -> Segment {
        Segment { source: "others".into(), start_ms, end_ms: None, text: text.into(), heard: None, speaker: None, words: Vec::new() }
    }

    #[test]
    fn the_call_heard_through_the_microphone_is_an_echo() {
        let said = [others(10_000, "Let's move the launch to the second week of March.")];
        assert!(is_echo("let's move the launch to the second week of march", 11_500, &said));
    }

    #[test]
    fn an_echo_written_first_is_removed_when_the_call_line_arrives() {
        let mine = Segment {
            source: "you".into(),
            start_ms: 9_400,
            end_ms: None,
            text: "Thanks, the beta is ready, but we found two crashes on older phones.".into(),
            heard: None,
            speaker: None,
            words: Vec::new(),
        };
        let reply = Segment { text: "Sounds good to me, go ahead.".into(), start_ms: 12_000, ..mine.clone() };
        let mut segments = vec![mine, reply.clone()];
        drop_echoes_of(&mut segments, &others(4_800, "Thanks, the beta is ready, but we found two crashes on older phones."));
        assert_eq!(segments, vec![reply]);
    }

    #[test]
    fn your_own_reply_is_not_an_echo() {
        let said = [others(10_000, "Let's move the launch to the second week of March.")];
        assert!(!is_echo("That works for me, I will update the plan today.", 14_000, &said));
        // The same words much later are a new remark, not an echo.
        assert!(!is_echo("let's move the launch to the second week of march", 90_000, &said));
        assert!(!is_echo("okay", 10_500, &said));
    }
}
