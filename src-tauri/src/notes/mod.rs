//! The note-taker: records a conversation for as long as it lasts and writes it
//! down as it goes.
//!
//! The microphone ("You") and the computer's sound output, the other people on
//! a call ("Others"), are recorded separately, which labels who spoke without
//! guessing. Each is cut at its pauses and every piece is transcribed while
//! recording carries on, so a long meeting is written up minutes after it
//! ends. When it stops, the local model adds a title, summary, decisions and
//! action items.
//!
//! Both sounds are also written to disk while recording. When it ends they
//! are used to tell the voices apart, then kept as one compressed file next
//! to the note (your voice left, the call right) until the person deletes it.

mod correct;
mod import;
pub mod meetings;
mod people;
mod relabel;
mod segmenter;
pub mod speakers;
pub mod store;
mod summarize;
mod voice;
#[cfg(target_os = "linux")]
mod linux_calls;
#[cfg(target_os = "linux")]
mod linux_capture;

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::Duration,
};

use anyhow::{anyhow, Result};
#[cfg_attr(target_os = "linux", allow(unused_imports))]
use capture_system_or_process_audio::{
    check_permissions, discover_query, request, request_permissions, ByteOrder, CaptureManager,
    CaptureTarget, Channel, DefaultDeviceMode, DiscoveryQuery, DitherMode, Format, Layout,
    OutputConverterConfig, SampleType, Stop,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use segmenter::{Piece, Segmenter, RATE};
pub use voice::spoken_seconds;
use store::{Note, Segment};

pub const RECORDING_EVENT: &str = "notes://recording";
/// Why notes could not start, for the Notes page, when they were started from
/// somewhere else.
pub const PROBLEM_EVENT: &str = "notes://problem";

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
    /// When recording was stopped; 0 until then.
    stopped_ms: Arc<AtomicU64>,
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

#[cfg(not(target_os = "linux"))]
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

/// A microphone Loudio can record from.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Microphone {
    pub id: String,
    pub name: String,
    pub built_in: bool,
}

/// macOS names a Mac's own microphone this way, whatever the model.
const BUILT_IN_MICROPHONE: &str = "BuiltInMicrophoneDevice";

/// How likely a microphone is the one in the computer, lower being likelier; not
/// at all for one on USB, on Bluetooth, or made by a program. `bus` is what it
/// hangs on and `form` its kind, as Windows keeps them.
#[cfg(any(windows, test))]
fn built_in_rank(name: &str, bus: &str, form: u32) -> Option<u8> {
    const A_MICROPHONE: u32 = 4;
    let bus = bus.to_ascii_uppercase();
    if form != A_MICROPHONE || bus.is_empty() || ["USB", "BTH", "ROOT", "SWD"].iter().any(|other| bus.starts_with(other)) {
        return None;
    }
    let name = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| name.contains(word));
    Some(match () {
        _ if says(&["array", "internal"]) => 0,
        _ if says(&["external", "headset", "jack"]) => 2,
        _ => 1,
    })
}

/// The computer's own microphone among these, from what Windows keeps of each.
#[cfg(windows)]
fn find_built_in(found: &mut [Microphone]) {
    const KEPT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture";
    let rank = |mic: &Microphone| {
        let key = mic.id.rsplit('.').next()?;
        let kept = windows_registry::LOCAL_MACHINE.open(format!(r"{KEPT}\{key}\Properties")).ok()?;
        built_in_rank(
            &kept.get_string("{a45c254e-df1c-4efd-8020-67d146a850e0},2").ok()?,
            &kept.get_string("{a45c254e-df1c-4efd-8020-67d146a850e0},24").ok()?,
            kept.get_u32("{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0").ok()?,
        )
    };
    if let Some((_, mic)) = found.iter_mut().filter_map(|mic| Some((rank(mic)?, mic))).min_by_key(|(rank, _)| *rank) {
        mic.built_in = true;
    }
}

fn microphones() -> Vec<Microphone> {
    let Ok(catalog) = discover_query(&DiscoveryQuery::default()) else {
        return Vec::new();
    };
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut found: Vec<Microphone> = catalog
        .input_devices
        .iter()
        .filter_map(|device| {
            let id = device.clean_device_id()?.to_string();
            let name = device.name().map_or_else(|| id.clone(), |name| name.to_string());
            Some(Microphone { built_in: id == BUILT_IN_MICROPHONE, id, name })
        })
        .collect();
    #[cfg(windows)]
    find_built_in(&mut found);
    found
}

/// Where your voice is recorded from: the microphone chosen in Settings while
/// it is connected, otherwise whatever the system uses.
fn microphone_target(choice: &str) -> CaptureTarget {
    let follow = || CaptureTarget::microphone(DefaultDeviceMode::Follow);
    if choice == "system" {
        return follow();
    }
    microphones()
        .iter()
        .find(|mic| if choice == "builtin" { mic.built_in } else { mic.id == choice })
        .and_then(|mic| CaptureTarget::input_device(mic.id.as_str()).ok())
        .unwrap_or_else(follow)
}

/// What a source records from, worked out again each time it is opened, so a
/// microphone unplugged mid-call falls back to the system's.
fn target_for(source: Source, microphone: &str) -> CaptureTarget {
    match source {
        Source::You => microphone_target(microphone),
        Source::Others => CaptureTarget::default_output(DefaultDeviceMode::Follow),
    }
}

/// What a source is read from: the capture library, except on Linux.
#[cfg(target_os = "linux")]
type Capture = linux_capture::Capture;
#[cfg(not(target_os = "linux"))]
type Capture = CaptureManager;

#[cfg(target_os = "linux")]
fn open(target: CaptureTarget) -> Result<Capture> {
    linux_capture::Capture::start(&target)
}

#[cfg(not(target_os = "linux"))]
fn open(target: CaptureTarget) -> Result<Capture> {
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
    let started = begin(app).await;
    if let Err(error) = &started {
        log(app, "error", format!("Notes could not start: {error:#}"), serde_json::Value::Null);
    }
    started
}

async fn begin(app: &AppHandle) -> Result<Note> {
    // Linux needs no permission: the computer's sound can be recorded if the
    // recorder is installed.
    #[cfg(target_os = "linux")]
    let others_ready = linux_capture::available();
    // Asking can wait for the person to answer macOS's prompt.
    #[cfg(not(target_os = "linux"))]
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
    people::listen(app, &note.id, started_ms, Arc::clone(&stop));
    let (pieces_tx, pieces_rx) = mpsc::channel::<(Source, Piece)>();

    let microphone = note_settings(app).notes_microphone;
    let mut sources = vec![Source::You];
    if others_ready {
        sources.push(Source::Others);
    }
    let mut opened = 0;
    for source in sources {
        match open(target_for(source, &microphone)) {
            Ok(manager) => {
                opened += 1;
                let tx = pieces_tx.clone();
                let stop = Arc::clone(&stop);
                let app = app.clone();
                // Kept for the recording, and to tell the call's voices apart.
                let keep = audio_path(&app, &note.id, source)
                    .ok()
                    .and_then(|path| hound::WavWriter::create(path, wav_spec()).ok());
                let microphone = microphone.clone();
                if source == Source::Others {
                    people::sound_started(&note.id, store::now_ms());
                }
                thread::spawn(move || record(&app, source, &microphone, manager, stop, tx, keep));
            }
            Err(error) => {
                log(app, "error", format!("Recording {} did not start: {error:#}", source.name()), serde_json::Value::Null);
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
        stop.store(true, Ordering::SeqCst);
        note.status = "done".into();
        note.ended_at_ms = Some(store::now_ms());
        store::save(app, &note)?;
        return Err(anyhow!(note.problem.unwrap_or_else(|| "Nothing could be recorded.".into())));
    }

    let stopped_ms = Arc::new(AtomicU64::new(0));
    if let Ok(mut slot) = SESSION.lock() {
        *slot = Some(Session { note_id: note.id.clone(), started_ms, stop, stopped_ms: Arc::clone(&stopped_ms) });
    }
    announce(app);

    let app_for_worker = app.clone();
    let note_id = note.id.clone();
    tauri::async_runtime::spawn(async move {
        transcribe_all(&app_for_worker, &note_id, pieces_rx, &stopped_ms).await;
    });
    Ok(note)
}

/// Stops recording. What is still being transcribed finishes, then the notes
/// are written.
pub fn stop(app: &AppHandle) -> Option<String> {
    meetings::forget_offer();
    let session = SESSION.lock().ok()?.take()?;
    session.stopped_ms.store(store::now_ms(), Ordering::SeqCst);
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
/// Where a source's sound is written while recording.
fn audio_path(app: &AppHandle, note_id: &str, source: Source) -> Result<std::path::PathBuf> {
    Ok(crate::paths::work_dir(app)?.join(format!("note-{note_id}-{}.wav", source.name())))
}

fn others_audio_path(app: &AppHandle, note_id: &str) -> Result<std::path::PathBuf> {
    audio_path(app, note_id, Source::Others)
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

/// How long a source may deliver no sound at all before it is opened again.
/// Silence still arrives as samples; nothing arriving means the stream died,
/// as macOS leaves it when the output moves to Bluetooth headphones.
const STALLED_AFTER: Duration = Duration::from_secs(3);
/// A source just opened can take a few seconds to start: the call's sound
/// took over 3 in testing, and opening it again then only lost more.
const FIRST_SOUND_WITHIN: Duration = Duration::from_secs(8);
/// The longest wait between attempts to open a source again.
const MAX_REOPEN_WAIT: Duration = Duration::from_secs(30);

fn record(
    app: &AppHandle,
    source: Source,
    microphone: &str,
    mut manager: Capture,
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
    // Samples are counted against the clock, so that what is heard after a
    // dead stretch keeps its true time instead of moving earlier.
    let started = std::time::Instant::now();
    let mut delivered = 0usize;
    let mut last_sound = std::time::Instant::now();
    let mut reopen_wait = FIRST_SOUND_WITHIN;

    while !stop.load(Ordering::SeqCst) {
        if last_sound.elapsed() >= reopen_wait {
            match open(target_for(source, microphone)) {
                Ok(fresh) => {
                    let mut old = std::mem::replace(&mut manager, fresh);
                    old.stop(Stop::Drain);
                    old.wait_cleanup(Duration::from_secs(1));
                    log(
                        app,
                        "warn",
                        format!("Recording {} was opened again after it went silent", source.name()),
                        serde_json::json!({ "silentSeconds": last_sound.elapsed().as_secs() }),
                    );
                }
                Err(error) => log(
                    app,
                    "error",
                    format!("Recording {} could not be opened again: {error:#}", source.name()),
                    serde_json::Value::Null,
                ),
            }
            reopen_wait = (reopen_wait * 2).min(MAX_REOPEN_WAIT);
            last_sound = std::time::Instant::now();
        }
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
        last_sound = std::time::Instant::now();
        reopen_wait = STALLED_AFTER;

        // A dead stretch is filled with silence, in the transcript's timing
        // and in the sound kept for telling speakers apart.
        let behind = (started.elapsed().as_secs_f64() * RATE as f64) as usize;
        let missing = behind.saturating_sub(delivered + read.frames);
        if missing >= RATE {
            let silence = vec![0f32; BLOCK];
            let mut left = missing;
            while left > 0 {
                let chunk = &silence[..left.min(BLOCK)];
                keep_samples(app, &mut keep, chunk);
                for piece in segmenter.push(chunk) {
                    if pieces.send((source, piece)).is_err() {
                        return;
                    }
                }
                left -= chunk.len();
            }
            delivered += missing;
        }
        delivered += read.frames;
        frames_seen += read.frames;
        samples.clear();
        samples.extend(
            bytes[..read.frames * 4]
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        );
        loudest = samples.iter().fold(loudest, |peak, s| peak.max(s.abs()));
        keep_samples(app, &mut keep, &samples);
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

/// Adds samples to the kept call sound, if it is being kept.
fn keep_samples(app: &AppHandle, keep: &mut Option<AudioFile>, samples: &[f32]) {
    let Some(file) = keep.as_mut() else {
        return;
    };
    let written = samples
        .iter()
        .try_for_each(|sample| file.write_sample((sample.clamp(-1.0, 1.0) * 32_767.0) as i16));
    if let Err(error) = written {
        // Speaker labels are lost, the transcript is not.
        log(app, "warn", format!("Keeping the call's sound failed: {error}"), serde_json::Value::Null);
        *keep = None;
    }
}

/// Transcribes pieces as they come, then writes the notes when recording ends.
async fn transcribe_all(
    app: &AppHandle,
    note_id: &str,
    pieces: mpsc::Receiver<(Source, Piece)>,
    stopped_ms: &AtomicU64,
) {
    let pieces = Arc::new(Mutex::new(pieces));
    'pieces: loop {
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
        // Typing, breathing and the like are louder than the room but are not
        // a voice either, and Whisper writes "Thanks for watching" over them.
        let whole = piece.clone();
        let parts = tauri::async_runtime::spawn_blocking(move || voice::spoken_parts(piece))
            .await
            .unwrap_or_else(|_| vec![whole]);
        for piece in parts {
            // Word timings let a line be split where another voice cuts in.
            let timed = source == Source::Others && speakers::is_installed(app);
            let (text, mut words) = match transcribe_piece(app, &piece, timed).await {
                Ok(heard) => heard,
                Err(error) => {
                    log(app, "warn", format!("A note piece was not transcribed: {error:#}"), serde_json::Value::Null);
                    continue;
                }
            };
            let text = crate::vocabulary::drop_sign_offs(&text);
            if text.trim().is_empty() || crate::speech::made_up(&text, voiced, &note_terms(app)) {
                continue;
            }
            let Ok(mut note) = store::load(app, note_id) else {
                // Deleted while recording or importing: nothing more to write.
                if current().is_some_and(|recording| recording.note_id == note_id) {
                    stop(app);
                }
                break 'pieces;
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
                heard: None,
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
    }

    // Recording has ended and every piece is written.
    let Ok(mut note) = store::load(app, note_id) else {
        discard_sound(app, note_id);
        return;
    };
    // An imported recording's length was known from the start.
    if !note.imported {
        // Not now: the last pieces can take a while to transcribe.
        note.ended_at_ms = Some(match stopped_ms.load(Ordering::SeqCst) {
            0 => store::now_ms(),
            stopped => stopped,
        });
    }
    label_speakers(app, &mut note).await;
    save_recording(app, &note.id).await;
    if !store::exists(app, note_id) {
        discard_sound(app, note_id);
        let _ = store::delete_recording(app, note_id);
        return;
    }
    for segment in &mut note.segments {
        segment.words.clear();
    }
    note.status = "summarizing".into();
    let _ = store::save(app, &note);
    if let Err(error) = summarize::summarize(app, &mut note).await {
        note.problem = Some(format!("{error:#}"));
    }
    note.status = "done".into();
    match store::save_if_kept(app, &note) {
        Ok(_) => log(app, "info", "A note was finished".into(), serde_json::Value::Null),
        Err(error) => log(app, "error", format!("A note was not saved: {error:#}"), serde_json::Value::Null),
    }
}

/// Deletes the sound and names written for a note that is gone.
fn discard_sound(app: &AppHandle, note_id: &str) {
    people::take(app, note_id);
    for source in [Source::You, Source::Others] {
        if let Ok(path) = audio_path(app, note_id, source) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Tells the others on the call apart in the kept sound and labels their
/// lines, if speaker labels are downloaded.
async fn label_speakers(app: &AppHandle, note: &mut Note) {
    let mut roster = people::take(app, &note.id);
    if let Some(roster) = &mut roster {
        roster.find_you(&note.segments);
    }
    let mut turns = Vec::new();
    let sound = others_audio_path(app, &note.id).ok().filter(|path| path.exists());
    if let Some(path) = sound.filter(|_| speakers::is_installed(app)) {
        note.status = "labelling".into();
        let _ = store::save(app, note);
        match speakers::diarize(app, &path, None).await {
            Ok(found) => {
                log(app, "info", "Speakers were told apart".into(), serde_json::Value::Null);
                turns = found;
            }
            Err(error) => {
                log(app, "warn", format!("Speakers were not told apart: {error:#}"), serde_json::Value::Null);
                note.problem = Some(format!("Speakers could not be told apart: {error:#}"));
            }
        }
    }
    if let Some(roster) = &roster {
        (turns, note.speaker_names) = people::name_turns(turns, roster);
    }
    if !turns.is_empty() {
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
    if let Some(roster) = &roster {
        people::add_participants(note, roster);
    }
}

/// Seconds of sound in a WAV written while recording.
fn wav_seconds(path: &std::path::Path) -> f64 {
    hound::WavReader::open(path).map_or(0.0, |wav| wav.duration() as f64 / RATE as f64)
}

/// Joins the two sounds written while recording into one compressed file kept
/// with the note: your voice on the left, the call on the right, so the two
/// can still be told apart later. The WAVs are deleted once it is written; if
/// compressing fails they stay, and are tried again when Loudio next starts.
async fn save_recording(app: &AppHandle, note_id: &str) {
    let (Ok(you), Ok(others), Ok(target)) = (
        audio_path(app, note_id, Source::You),
        audio_path(app, note_id, Source::Others),
        store::recording_path(app, note_id),
    ) else {
        return;
    };
    let seconds = wav_seconds(&you).max(wav_seconds(&others));
    if seconds < 0.5 {
        let _ = std::fs::remove_file(&you);
        let _ = std::fs::remove_file(&others);
        return;
    }
    let Some(ffmpeg) = crate::binaries::detect_ffmpeg_bin().await else {
        log(app, "warn", "The recording was not saved: ffmpeg is missing".into(), serde_json::Value::Null);
        return;
    };
    // An imported recording has one track, played in both ears.
    let imported = store::load(app, note_id).is_ok_and(|note| note.imported);
    let sides = if imported { vec![&others] } else { vec![&you, &others] };
    let mut args: Vec<String> = vec!["-y".into(), "-nostdin".into(), "-loglevel".into(), "error".into()];
    // A side that was not recorded is silence, so left and right always mean
    // the same thing.
    for side in sides {
        if side.exists() {
            args.extend(["-i".into(), side.to_string_lossy().to_string()]);
        } else {
            args.extend([
                "-f".into(),
                "lavfi".into(),
                "-i".into(),
                format!("anullsrc=channel_layout=mono:sample_rate={RATE}"),
            ]);
        }
    }
    let part = target.with_extension("m4a.part");
    if !imported {
        args.extend([
            "-filter_complex".into(),
            "[0:a]apad[l];[1:a]apad[r];[l][r]amerge=inputs=2[out]".into(),
            "-map".into(),
            "[out]".into(),
            "-t".into(),
            format!("{seconds:.2}"),
        ]);
    }
    args.extend([
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        if imported { "32k".into() } else { "48k".into() },
        "-movflags".into(),
        "+faststart".into(),
        "-f".into(),
        "mp4".into(),
        part.to_string_lossy().to_string(),
    ]);
    match crate::process::run_command(&ffmpeg, &args).await {
        Ok(_) if std::fs::rename(&part, &target).is_ok() => {
            let _ = std::fs::remove_file(&you);
            let _ = std::fs::remove_file(&others);
            let _ = app.emit(store::CHANGED_EVENT, note_id);
        }
        result => {
            let _ = std::fs::remove_file(&part);
            let error = result.err().map_or_else(|| "it could not be moved into place".into(), |e| format!("{e:#}"));
            log(app, "warn", format!("The recording was not saved: {error}"), serde_json::Value::Null);
        }
    }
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
            let text = crate::vocabulary::drop_sign_offs(&crate::vocabulary::prepare_text(raw.trim(), settings));
            if text.trim().is_empty() {
                return None;
            }
            Some(Segment {
                source: segment.source.clone(),
                start_ms: if index == 0 { segment.start_ms } else { said[0].start_ms },
                end_ms: if index == last { segment.end_ms } else { said.last().map(|word| word.end_ms) },
                text,
                heard: None,
                speaker,
                words: Vec::new(),
            })
        })
        .collect()
}

/// Notes left unfinished because Loudio quit or crashed while taking them.
/// What was heard is kept; the summary can be written from the note.
pub fn recover(app: &AppHandle) {
    // Sound from a session that never finished, or whose recording could not
    // be compressed: saved now if its note is still there, deleted if not.
    relabel::clean_up(app);
    let mut unsaved = std::collections::BTreeSet::new();
    if let Ok(entries) = crate::paths::work_dir(app).and_then(|dir| Ok(std::fs::read_dir(dir)?)) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(id) = name
                .strip_prefix("note-")
                .and_then(|rest| rest.strip_suffix("-you.wav").or_else(|| rest.strip_suffix("-others.wav")))
            else {
                continue;
            };
            if store::load(app, id).is_ok() {
                unsaved.insert(id.to_string());
            } else {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    if !unsaved.is_empty() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            for id in unsaved {
                save_recording(&app, &id).await;
            }
        });
    }
    let Ok(listings) = store::list(app) else {
        return;
    };
    for listing in listings.into_iter().filter(|listing| listing.status != "done") {
        let Ok(mut note) = store::load(app, &listing.id) else {
            continue;
        };
        if let Some(mut roster) = people::take(app, &note.id) {
            roster.find_you(&note.segments);
            people::add_participants(&mut note, &roster);
        }
        let last_heard = note.segments.last().map_or(0, |segment| segment.start_ms);
        note.ended_at_ms.get_or_insert(note.created_at_ms + last_heard);
        for segment in &mut note.segments {
            segment.words.clear();
        }
        note.status = "done".into();
        note.problem = Some(if note.imported {
            "Loudio closed before this recording was written up. Import the file again for all of it.".into()
        } else {
            "Loudio closed while taking these notes. What was heard is kept.".into()
        });
        let _ = store::save(app, &note);
    }
}

/// Writes the summary again, for a note whose first attempt failed.
pub async fn resummarize(app: &AppHandle, note_id: &str) -> Result<Note> {
    let mut note = store::load(app, note_id)?;
    // A title is given once; after that it may be the person's own.
    let title = note.summary.is_some().then(|| note.title.clone());
    note.status = "summarizing".into();
    note.problem = None;
    store::save(app, &note)?;
    let result = summarize::summarize(app, &mut note).await;
    if let Err(error) = &result {
        note.problem = Some(format!("{error:#}"));
    }
    if let Some(title) = title {
        note.title = title;
    }
    note.status = "done".into();
    store::save_if_kept(app, &note)?;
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
    let toggled = toggle(app.clone()).await;
    if let Err(message) = &toggled {
        crate::dictation::say_problem(&app, message.clone());
    }
    toggled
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
    let result = speakers::install(&app).await;
    crate::hindsight::fetched(&app, "download", "speaker labels", &result);
    result.map_err(text_error)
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
    let before = std::mem::replace(&mut note.speaker_names[index], name.clone());
    // The list of people keeps the same names.
    if !before.is_empty() && !name.is_empty() {
        if let Some(person) = note.participants.iter_mut().find(|person| person.name == before) {
            person.name = name;
        }
    }
    store::save(&app, &note).map_err(text_error)
}

/// Makes a note from an audio or video file.
#[tauri::command]
pub async fn notes_import(app: AppHandle, path: String) -> Result<Note, String> {
    import::import(&app, std::path::Path::new(&path)).await.map_err(text_error)
}

/// Puts the browser extension in a folder and shows it, for Chrome to load.
#[tauri::command]
pub fn notes_meet_extension(app: AppHandle) -> Result<String, String> {
    let dir = people::write_extension(&app).map_err(text_error)?;
    let opener = match std::env::consts::OS {
        "macos" => "open",
        "windows" => "explorer",
        _ => "xdg-open",
    };
    std::process::Command::new(opener)
        .arg(&dir)
        .spawn()
        .map_err(|error| format!("The folder could not be opened: {error}"))?;
    Ok(dir.to_string_lossy().to_string())
}

/// Saves a corrected line of a finished note and learns from the fixes in it.
#[tauri::command]
pub async fn notes_edit_line(app: AppHandle, id: String, line: usize, was: String, text: String) -> Result<correct::Edited, String> {
    correct::edit_line(&app, &id, line, &was, &text).map_err(text_error)
}

/// Makes a fix in every other line of the note that has the same mistake.
#[tauri::command]
pub async fn notes_change_word(app: AppHandle, id: String, heard: String, intended: String) -> Result<Note, String> {
    correct::change_word(&app, &id, &heard, &intended).map_err(text_error)
}

/// Tells a finished note's speakers apart again, as `count` people.
#[tauri::command]
pub async fn notes_relabel(app: AppHandle, id: String, count: u32) -> Result<Note, String> {
    relabel::relabel(&app, &id, count).await.map_err(text_error)
}

/// What to do when the call being noted has no names, or nothing.
#[tauri::command]
pub async fn notes_names_help(app: AppHandle) -> Option<people::NamesHelp> {
    tauri::async_runtime::spawn_blocking(move || people::names_help(&app)).await.ok().flatten()
}

/// The note's kept recording, if it has one.
#[tauri::command]
pub fn notes_recording(app: AppHandle, id: String) -> Result<Option<store::Recording>, String> {
    store::recording(&app, &id).map_err(text_error)
}

/// Saves a copy of a note's recording in the Downloads folder: both sides in
/// both ears, or `split` as kept, your voice on the left and the call on the right.
#[tauri::command]
pub async fn notes_save_recording(app: AppHandle, id: String, split: bool) -> Result<String, String> {
    use tauri::Manager;
    let downloads = app.path().download_dir().map_err(|_| "This computer has no Downloads folder.".to_string())?;
    save_copy(&app, &id, &downloads, split).await.map(|path| path.to_string_lossy().to_string()).map_err(text_error)
}

/// Writes the recording into `folder` with both sides in both ears: the kept
/// file has your voice on the left and the call on the right, which speaker
/// labels need, but is hard to listen to. `split` copies it as kept.
async fn save_copy(app: &AppHandle, id: &str, folder: &Path, split: bool) -> Result<PathBuf> {
    let from = store::recording_path(app, id)?;
    if !from.exists() {
        return Err(anyhow!("This note has no recording."));
    }
    let to = store::free_path(app, id, folder, split)?;
    // An imported recording is one track already.
    if split || store::load(app, id).is_ok_and(|note| note.imported) {
        std::fs::copy(&from, &to).map_err(|error| anyhow!("Could not write {}: {error}", to.display()))?;
        return Ok(to);
    }
    let ffmpeg = crate::binaries::detect_ffmpeg_bin()
        .await
        .ok_or_else(|| anyhow!("ffmpeg is needed to save the recording. Install it from Help > System Readiness."))?;
    let part = to.with_extension("m4a.part");
    let mut args: Vec<String> = ["-y", "-nostdin", "-loglevel", "error", "-i"].map(String::from).to_vec();
    args.push(from.to_string_lossy().to_string());
    args.extend(["-af", "pan=mono|c0=c0+c1", "-c:a", "aac", "-b:a", "48k", "-movflags", "+faststart", "-f", "mp4"].map(String::from));
    args.push(part.to_string_lossy().to_string());
    let written = crate::process::run_command(&ffmpeg, &args).await;
    if let Err(error) = written.map_err(anyhow::Error::from).and_then(|_| Ok(std::fs::rename(&part, &to)?)) {
        let _ = std::fs::remove_file(&part);
        return Err(anyhow!("Could not write {}: {error:#}", to.display()));
    }
    Ok(to)
}

/// Deletes a note's recording and keeps its text.
#[tauri::command]
pub fn notes_delete_recording(app: AppHandle, id: String) -> Result<(), String> {
    store::delete_recording(&app, &id).map_err(text_error)
}

/// The microphones notes can record from.
#[tauri::command]
pub async fn notes_microphones() -> Vec<Microphone> {
    tauri::async_runtime::spawn_blocking(microphones).await.unwrap_or_default()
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
    let mut note = store::load(&app, &id).map_err(text_error)?;
    people::show_live(&mut note);
    Ok(note)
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

#[cfg(test)]
mod sound_tests {
    use super::*;

    #[test]
    fn the_computers_own_microphone_is_told_from_others() {
        let own = built_in_rank("Microphone", "HDAUDIO", 4);
        assert!(own.is_some());
        assert!(built_in_rank("Microphone Array", "INTELAUDIO", 4) < own);
        assert!(built_in_rank("External Microphone", "HDAUDIO", 4) > own);
        for (name, bus, form) in [("Microphone", "USB", 4), ("Headset", "BTHHFENUM", 5), ("Microphone", "BTHENUM", 4), ("Microphone", "ROOT", 4), ("Stereo Mix", "HDAUDIO", 10)] {
            assert_eq!(built_in_rank(name, bus, form), None, "{name} on {bus}");
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "lists this computer's microphones"]
    fn microphones_of_this_computer() {
        for mic in microphones() {
            println!("{} {} {}", mic.built_in, mic.name, mic.id);
        }
    }

    /// Run while something plays: `NOTES_OUT` is where the computer's sound is
    /// written. The microphone is only measured, never kept.
    #[test]
    #[ignore = "records this computer's sound and microphone for ten seconds"]
    fn a_call_is_heard_on_both_sides() {
        let out = std::env::var("NOTES_OUT").expect("NOTES_OUT");
        let listen = |source: Source, mut keep: Option<AudioFile>| {
            thread::spawn(move || {
                let mut capture = open(target_for(source, "")).expect("open");
                let mut bytes = vec![0u8; RATE / 10 * 4];
                let (started, mut frames, mut peak) = (std::time::Instant::now(), 0, 0f32);
                while started.elapsed() < Duration::from_secs(10) {
                    let read = capture.read_into(&mut bytes, RATE / 10, Duration::from_millis(250)).expect("read");
                    frames += read.frames;
                    for sample in bytes[..read.frames * 4].as_chunks::<4>().0 {
                        let sample = f32::from_le_bytes(*sample);
                        peak = peak.max(sample.abs());
                        if let Some(file) = keep.as_mut() {
                            file.write_sample((sample.clamp(-1.0, 1.0) * 32767.0) as i16).expect("write");
                        }
                    }
                }
                if let Some(file) = keep {
                    file.finalize().expect("finish");
                }
                eprintln!("{}: {frames} frames, peak {peak:.4}", source.name());
                frames
            })
        };
        let others = listen(Source::Others, Some(hound::WavWriter::create(out, wav_spec()).expect("file")));
        let you = listen(Source::You, None);
        assert!(others.join().expect("others") > 0);
        assert!(you.join().expect("you") > 0);
    }
}
