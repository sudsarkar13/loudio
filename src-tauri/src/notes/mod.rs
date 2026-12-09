//! The note-taker: records a conversation for as long as it lasts and writes it
//! down as it goes.
//!
//! The microphone ("You") and the computer's sound output, the other people on
//! a call ("Others"), are recorded separately, which labels who spoke without
//! guessing. Each is cut at its pauses and every piece is transcribed while
//! recording carries on, so a long meeting is written up minutes after it
//! ends. When it stops, the local model adds a title, summary, decisions and
//! action items. Only text is kept; the audio is deleted once transcribed.
//!
//! With speaker labels downloaded, the call's sound is also kept in one file
//! while recording, so the voices in it can be told apart when it ends; the
//! file is deleted as soon as that is done.

pub mod meetings;
mod segmenter;
pub mod speakers;
pub mod store;
mod summarize;

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::Duration,
};

use anyhow::{anyhow, Result};
use capture_system_or_process_audio::{
    check_permissions, request, request_permissions, ByteOrder, CaptureManager, CaptureTarget,
    Channel, DefaultDeviceMode, DitherMode, Format, Layout, OutputConverterConfig, SampleType, Stop,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use segmenter::{Piece, Segmenter, RATE};
use store::{Note, Segment};

pub const RECORDING_EVENT: &str = "notes://recording";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    You,
    Others,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Others => "others",
        }
    }
}

struct Session {
    note_id: String,
    started_ms: u64,
    stop: Arc<AtomicBool>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// What the Bar and the Notes page show while recording.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub note_id: String,
    pub started_ms: u64,
}

pub fn current() -> Option<Recording> {
    SESSION.lock().ok()?.as_ref().map(|session| Recording {
        note_id: session.note_id.clone(),
        started_ms: session.started_ms,
    })
}

fn announce(app: &AppHandle) {
    let recording = current();
    crate::tray::notes_changed(app, recording.is_some());
    let _ = app.emit(RECORDING_EVENT, recording);
}

fn default_title(started_ms: u64) -> String {
    let when = chrono::DateTime::from_timestamp_millis(started_ms as i64)
        .map(|utc| utc.with_timezone(&chrono::Local).format("%-d %b, %H:%M").to_string())
        .unwrap_or_default();
    format!("Notes, {when}")
}

fn mono_16k() -> Result<Format> {
    Format::new(
        SampleType::F32,
        ByteOrder::Little,
        RATE as u32,
        1,
        Layout::Known(Arc::from([Channel::Mono])),
    )
    .map_err(|error| anyhow!("{error:?}"))
}

fn open(target: CaptureTarget) -> Result<CaptureManager> {
    let request = request(vec![target]).with_output_converter(Some(OutputConverterConfig::new(
        mono_16k()?,
        DitherMode::None,
    )));
    CaptureManager::open(request).map_err(|error| anyhow!("{error:?}"))
}

/// Starts taking notes. Asks for the system-audio permission the first time.
pub async fn start(app: &AppHandle) -> Result<Note> {
    if current().is_some() {
        return Err(anyhow!("Notes are already being taken."));
    }

    // Asking can wait for the person to answer macOS's prompt.
    let others_ready = tauri::async_runtime::spawn_blocking(|| {
        let target = [CaptureTarget::default_output(DefaultDeviceMode::Follow)];
        let granted = check_permissions(&target)
            .map(|report| report.system_audio().is_granted())
            .unwrap_or(false);
        granted
            || request_permissions(&target, Duration::from_secs(60))
                .map(|report| report.system_audio().is_granted())
                .unwrap_or(false)
    })
    .await
    .unwrap_or(false);

    let started_ms = store::now_ms();
    let mut note = store::create(app, default_title(started_ms))?;
    if !others_ready {
        let problem = if cfg!(target_os = "macos") {
            "Only your microphone is being recorded. To include the other people on a call, \
             allow System Audio Recording for Loudio in System Settings > Privacy & Security."
        } else {
            "Only your microphone is being recorded: this computer's sound, with the other \
             people on a call, could not be captured."
        };
        note.problem = Some(problem.into());
        store::save(app, &note)?;
    }

    let stop = Arc::new(AtomicBool::new(false));
    let (pieces_tx, pieces_rx) = mpsc::channel::<(Source, Piece)>();

    let mut sources = vec![(Source::You, CaptureTarget::microphone(DefaultDeviceMode::Follow))];
    if others_ready {
        sources.push((Source::Others, CaptureTarget::default_output(DefaultDeviceMode::Follow)));
    }
    let mut opened = 0;
    for (source, target) in sources {
        match open(target) {
            Ok(manager) => {
                opened += 1;
                let tx = pieces_tx.clone();
                let stop = Arc::clone(&stop);
                let app = app.clone();
                // The call's sound, kept only to tell its voices apart.
                let keep = (source == Source::Others && speakers::is_installed(&app))
                    .then(|| others_audio_path(&app, &note.id).ok())
                    .flatten()
                    .and_then(|path| hound::WavWriter::create(path, wav_spec()).ok());
                thread::spawn(move || record(&app, source, manager, stop, tx, keep));
            }
            Err(error) => {
                note.problem = Some(format!(
                    "{} could not be recorded: {error}",
                    if source == Source::You { "Your microphone" } else { "The call's sound" }
                ));
                store::save(app, &note)?;
            }
        }
    }
    drop(pieces_tx);
    if opened == 0 {
        note.status = "done".into();
        note.ended_at_ms = Some(store::now_ms());
        store::save(app, &note)?;
        return Err(anyhow!("Nothing could be recorded."));
    }

    if let Ok(mut slot) = SESSION.lock() {
        *slot = Some(Session { note_id: note.id.clone(), started_ms, stop });
    }
    announce(app);

    let app_for_worker = app.clone();
    let note_id = note.id.clone();
    tauri::async_runtime::spawn(async move {
        transcribe_all(&app_for_worker, &note_id, pieces_rx).await;
    });
    Ok(note)
}

/// Stops recording. What is still being transcribed finishes, then the notes
/// are written.
pub fn stop(app: &AppHandle) -> Option<String> {
    meetings::forget_offer();
    let session = SESSION.lock().ok()?.take()?;
    session.stop.store(true, Ordering::SeqCst);
    announce(app);
    Some(session.note_id)
}

type AudioFile = hound::WavWriter<std::io::BufWriter<std::fs::File>>;

fn wav_spec() -> hound::WavSpec {
    hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    }
}

/// Where the call's sound is kept while notes are taken, for speaker labels.
fn others_audio_path(app: &AppHandle, note_id: &str) -> Result<std::path::PathBuf> {
    Ok(crate::paths::work_dir(app)?.join(format!("note-{note_id}-others.wav")))
}

fn log(app: &AppHandle, level: &str, message: String, fields: serde_json::Value) {
    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: level.into(),
            scope: "notes".into(),
            message,
            fields,
        },
    );
}

fn record(
    app: &AppHandle,
    source: Source,
    mut manager: CaptureManager,
    stop: Arc<AtomicBool>,
    pieces: mpsc::Sender<(Source, Piece)>,
    mut keep: Option<AudioFile>,
) {
    const BLOCK: usize = RATE / 10;
    let mut bytes = vec![0u8; BLOCK * 4];
    let mut samples = Vec::with_capacity(BLOCK);
    let mut segmenter = Segmenter::default();
    // How much was heard, logged every 30 seconds so a silent source can be told
    // apart from one that never delivered.
    let (mut frames_seen, mut loudest, mut last_report) = (0usize, 0f32, std::time::Instant::now());
    log(app, "info", format!("Recording {} started", source.name()), serde_json::Value::Null);

    while !stop.load(Ordering::SeqCst) {
        let read = match manager.read_into(&mut bytes, BLOCK, Duration::from_millis(250)) {
            Ok(read) => read,
            Err(error) => {
                log(
                    app,
                    "error",
                    format!("Recording {} stopped: {error:?}", source.name()),
                    serde_json::Value::Null,
                );
                break;
            }
        };
        if last_report.elapsed() >= Duration::from_secs(30) {
            log(
                app,
                "info",
                format!("Recording {}", source.name()),
                serde_json::json!({ "frames": frames_seen, "peak": loudest }),
            );
            (frames_seen, loudest, last_report) = (0, 0.0, std::time::Instant::now());
        }
        if read.frames == 0 {
            continue;
        }
        frames_seen += read.frames;
        samples.clear();
        samples.extend(
            bytes[..read.frames * 4]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        );
        loudest = samples.iter().fold(loudest, |peak, s| peak.max(s.abs()));
        if let Some(file) = keep.as_mut() {
            let written = samples
                .iter()
                .try_for_each(|sample| file.write_sample((sample.clamp(-1.0, 1.0) * 32_767.0) as i16));
            if let Err(error) = written {
                // Speaker labels are lost, the transcript is not.
                log(app, "warn", format!("Keeping the call's sound failed: {error}"), serde_json::Value::Null);
                keep = None;
            }
        }
        for piece in segmenter.push(&samples) {
            if pieces.send((source, piece)).is_err() {
                return;
            }
        }
    }
    if let Some(piece) = segmenter.finish() {
        let _ = pieces.send((source, piece));
    }
    manager.stop(Stop::Drain);
    manager.wait_cleanup(Duration::from_secs(2));
    // Before the sender goes, so the file is whole when transcribing ends.
    if let Some(file) = keep {
        let _ = file.finalize();
    }
}

/// Transcribes pieces as they come, then writes the notes when recording ends.
async fn transcribe_all(app: &AppHandle, note_id: &str, pieces: mpsc::Receiver<(Source, Piece)>) {
    let pieces = Arc::new(Mutex::new(pieces));
    loop {
        // The receiver blocks, so it is read off the async runtime.
        let receiver = Arc::clone(&pieces);
        let next = tauri::async_runtime::spawn_blocking(move || receiver.lock().ok()?.recv().ok())
            .await
            .ok()
            .flatten();
        let Some((source, piece)) = next else {
            break;
        };
        // A stretch with no voice in it: Whisper would write "Thank you." or
        // a word from the Dictionary over it.
        let voiced = crate::speech::voiced_seconds(&piece.samples);
        if voiced < crate::speech::MIN_VOICE_SECONDS {
            continue;
        }
        // Word timings let a line be split where another voice cuts in.
        let timed = source == Source::Others && speakers::is_installed(app);
        let (text, mut words) = match transcribe_piece(app, &piece, timed).await {
            Ok(heard) => heard,
            Err(error) => {
                log(app, "warn", format!("A note piece was not transcribed: {error:#}"), serde_json::Value::Null);
                continue;
            }
        };
        if text.trim().is_empty() || crate::speech::made_up(&text, voiced, &note_terms(app)) {
            continue;
        }
        let Ok(mut note) = store::load(app, note_id) else {
            // Deleted while recording: stop writing to it.
            if let Some(id) = current().map(|r| r.note_id) {
                if id == note_id {
                    stop(app);
                }
            }
            continue;
        };
        let start_ms = (piece.start as u64 * 1000) / RATE as u64;
        if source == Source::You && store::is_echo(&text, start_ms, &note.segments) {
            continue;
        }
        let end_ms = start_ms + (piece.samples.len() as u64 * 1000) / RATE as u64;
        for word in &mut words {
            word.start_ms += start_ms;
            word.end_ms += start_ms;
        }
        let segment = Segment {
            source: source.name().into(),
            start_ms,
            end_ms: Some(end_ms),
            text,
            speaker: None,
            words,
        };
        if source == Source::Others {
            store::drop_echoes_of(&mut note.segments, &segment);
        }
        note.segments.push(segment);
        note.segments.sort_by_key(|segment| segment.start_ms);
        let _ = store::save(app, &note);
    }

    // Recording has ended and every piece is written.
    let Ok(mut note) = store::load(app, note_id) else {
        return;
    };
    note.ended_at_ms = Some(store::now_ms());
    label_speakers(app, &mut note).await;
    for segment in &mut note.segments {
        segment.words.clear();
    }
    note.status = "summarizing".into();
    let _ = store::save(app, &note);
    if let Err(error) = summarize::summarize(app, &mut note).await {
        note.problem = Some(format!("{error:#}"));
    }
    note.status = "done".into();
    let _ = store::save(app, &note);
}

/// Tells the others on the call apart in the kept sound, labels their lines,
/// and deletes the sound.
async fn label_speakers(app: &AppHandle, note: &mut Note) {
    let Ok(path) = others_audio_path(app, &note.id) else {
        return;
    };
    if !path.exists() {
        return;
    }
    note.status = "labelling".into();
    let _ = store::save(app, note);
    match speakers::diarize(app, &path).await {
        Ok(turns) => {
            let settings = note_settings(app);
            for segment in std::mem::take(&mut note.segments) {
                if segment.source == "others" {
                    note.segments.extend(split_by_speaker(segment, &turns, &settings));
                } else {
                    note.segments.push(segment);
                }
            }
            // Split lines start later than the line they came from.
            note.segments.sort_by_key(|segment| segment.start_ms);
        }
        Err(error) => {
            log(app, "warn", format!("Speakers were not told apart: {error:#}"), serde_json::Value::Null);
            note.problem = Some(format!("Speakers could not be told apart: {error:#}"));
        }
    }
    let _ = std::fs::remove_file(&path);
}

/// One line of the others' sound, labelled with its speaker, or split into one
/// line per voice when someone cut in without a pause.
fn split_by_speaker(
    mut segment: Segment,
    turns: &[speakers::Turn],
    settings: &crate::models::AppSettings,
) -> Vec<Segment> {
    let words = std::mem::take(&mut segment.words);
    let runs = speakers::split_at_turns(&words, turns);
    if runs.len() < 2 {
        let end = segment.end_ms.unwrap_or(segment.start_ms + 5_000);
        segment.speaker = speakers::speaker_for(turns, segment.start_ms, end);
        return vec![segment];
    }
    let last = runs.len() - 1;
    runs.into_iter()
        .enumerate()
        .filter_map(|(index, (speaker, range))| {
            let said = &words[range];
            // Whisper marks a change of voice with a lone "-"; each line is one voice.
            let raw: String = said
                .iter()
                .filter(|word| word.text.trim() != "-")
                .map(|word| word.text.as_str())
                .collect();
            // The words are whisper's own; tidy them as the whole line was.
            let text = crate::vocabulary::prepare_text(raw.trim(), settings);
            if text.trim().is_empty() {
                return None;
            }
            Some(Segment {
                source: segment.source.clone(),
                start_ms: if index == 0 { segment.start_ms } else { said[0].start_ms },
                end_ms: if index == last { segment.end_ms } else { said.last().map(|word| word.end_ms) },
                text,
                speaker,
                words: Vec::new(),
            })
        })
        .collect()
}

/// Notes left unfinished because Loudio quit or crashed while taking them.
/// What was heard is kept; the summary can be written from the note.
pub fn recover(app: &AppHandle) {
    // Sound kept for speaker labels by a session that never finished.
    if let Ok(entries) = crate::paths::work_dir(app).and_then(|dir| Ok(std::fs::read_dir(dir)?)) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("note-") && name.ends_with("-others.wav") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let Ok(listings) = store::list(app) else {
        return;
    };
    for listing in listings.into_iter().filter(|listing| listing.status != "done") {
        let Ok(mut note) = store::load(app, &listing.id) else {
            continue;
        };
        let last_heard = note.segments.last().map_or(0, |segment| segment.start_ms);
        note.ended_at_ms.get_or_insert(note.created_at_ms + last_heard);
        for segment in &mut note.segments {
            segment.words.clear();
        }
        note.status = "done".into();
        note.problem = Some("Loudio closed while taking these notes. What was heard is kept.".into());
        let _ = store::save(app, &note);
    }
}

/// Writes the summary again, for a note whose first attempt failed.
pub async fn resummarize(app: &AppHandle, note_id: &str) -> Result<Note> {
    let mut note = store::load(app, note_id)?;
    note.status = "summarizing".into();
    note.problem = None;
    store::save(app, &note)?;
    let result = summarize::summarize(app, &mut note).await;
    if let Err(error) = &result {
        note.problem = Some(format!("{error:#}"));
    }
    note.status = "done".into();
    store::save(app, &note)?;
    Ok(note)
}

/// The Dictionary's words, which Whisper echoes over silence.
fn note_terms(app: &AppHandle) -> Vec<String> {
    let settings = note_settings(app);
    crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms)
}

/// The person's settings as notes use them: notes are read, not typed, so
/// fillers go, nothing is reworded and no snippets are expanded.
fn note_settings(app: &AppHandle) -> crate::models::AppSettings {
    use crate::models::AppSettings;
    let mut settings = crate::paths::settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .unwrap_or_else(|_| AppSettings::defaults());
    settings.cleanup_level = "light".into();
    settings.snippets.clear();
    settings.task = "transcribe".into();
    settings
}

/// The text of one piece and, when `timed`, when each word was said from the
/// start of the piece.
async fn transcribe_piece(
    app: &AppHandle,
    piece: &Piece,
    timed: bool,
) -> Result<(String, Vec<crate::transcription::TimedWord>)> {
    use crate::models::{runtime_profiles, Engine, TranscriptionRequest};

    let settings = note_settings(app);
    let profile = runtime_profiles()
        .into_iter()
        .find(|profile| profile.id == settings.profile_id && matches!(profile.engine, Engine::WhisperCpp))
        .or_else(|| {
            runtime_profiles()
                .into_iter()
                .find(|profile| matches!(profile.engine, Engine::WhisperCpp))
        })
        .ok_or_else(|| anyhow!("No speech engine is set up."))?;

    let path = crate::paths::work_dir(app)?.join(format!("note-{}.wav", uuid::Uuid::new_v4()));
    crate::wav::write_mono_16k(&path, &piece.samples)?;
    let request = TranscriptionRequest {
        audio_path: path.to_string_lossy().to_string(),
        settings,
        context_before: None,
    };
    let result = if timed {
        crate::transcription::transcribe_with_word_times(app, &request, &profile).await
    } else {
        crate::transcription::transcribe_with_whisper_cpp(app, &request, &profile)
            .await
            .map(|response| (response, Vec::new()))
    };
    let _ = std::fs::remove_file(&path);
    let (response, words) = result?;
    Ok((response.text.trim().to_string(), words))
}

// --- Commands ----------------------------------------------------------------

fn text_error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command]
pub async fn notes_start(app: AppHandle) -> Result<Note, String> {
    start(&app).await.map_err(text_error)
}

#[tauri::command]
pub fn notes_stop(app: AppHandle) -> Option<String> {
    stop(&app)
}

/// The Bar's notes button: starts when idle, stops when recording.
#[tauri::command]
pub async fn notes_toggle(app: AppHandle, window: tauri::Window) -> Result<(), String> {
    let _ = tauri::async_runtime::spawn_blocking(move || crate::dictation::give_back_focus(&window)).await;
    toggle(app).await
}

/// Starts or stops taking notes.
pub async fn toggle(app: AppHandle) -> Result<(), String> {
    if current().is_some() {
        stop(&app);
        Ok(())
    } else {
        start(&app).await.map(|_| ()).map_err(text_error)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeakersStatus {
    pub supported: bool,
    pub installed: bool,
}

#[tauri::command]
pub fn notes_speakers_status(app: AppHandle) -> SpeakersStatus {
    SpeakersStatus { supported: speakers::is_supported(), installed: speakers::is_installed(&app) }
}

#[tauri::command]
pub async fn notes_speakers_install(app: AppHandle) -> Result<(), String> {
    speakers::install(&app).await.map_err(text_error)
}

/// Names one of the others on the call; an empty name goes back to
/// "Speaker 2" and so on.
#[tauri::command]
pub fn notes_rename_speaker(app: AppHandle, id: String, speaker: u32, name: String) -> Result<(), String> {
    let name = name.trim().to_string();
    if !(1..=50).contains(&speaker) || name.chars().count() > 60 {
        return Err("A speaker's name needs at most 60 characters.".into());
    }
    let mut note = store::load(&app, &id).map_err(text_error)?;
    let index = speaker as usize - 1;
    if note.speaker_names.len() <= index {
        note.speaker_names.resize(index + 1, String::new());
    }
    note.speaker_names[index] = name;
    store::save(&app, &note).map_err(text_error)
}

#[tauri::command]
pub fn notes_current() -> Option<Recording> {
    current()
}

#[tauri::command]
pub fn notes_list(app: AppHandle) -> Result<Vec<store::NoteListing>, String> {
    store::list(&app).map_err(text_error)
}

#[tauri::command]
pub fn notes_get(app: AppHandle, id: String) -> Result<Note, String> {
    store::load(&app, &id).map_err(text_error)
}

#[tauri::command]
pub fn notes_rename(app: AppHandle, id: String, title: String) -> Result<(), String> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("A title needs 1 to 120 characters.".into());
    }
    let mut note = store::load(&app, &id).map_err(text_error)?;
    note.title = title.to_string();
    store::save(&app, &note).map_err(text_error)
}

#[tauri::command]
pub fn notes_delete(app: AppHandle, id: String) -> Result<(), String> {
    if current().is_some_and(|recording| recording.note_id == id) {
        stop(&app);
    }
    store::delete(&app, &id).map_err(text_error)
}

#[tauri::command]
pub async fn notes_resummarize(app: AppHandle, id: String) -> Result<Note, String> {
    resummarize(&app, &id).await.map_err(text_error)
}
