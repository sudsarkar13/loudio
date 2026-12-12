//! Runs dictation: watches the key, records, transcribes and types the result.
//!
//! One worker thread owns the recorder and the gesture machine; the key
//! listener and the transcription threads talk to it through a channel.

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use tauri::{AppHandle, Manager};
use uuid::Uuid;

use super::{
    bar,
    capture::{self, Clip, Recorder},
    macos::{self, Typed},
    machine::{Action, Input, Machine},
    Status,
};
use crate::{
    models::{AppSettings, TranscriptionRequest},
    paths::{settings_path, work_dir},
};

/// How long a result or an error stays on the Bar.
const RESULT_PAUSE: Duration = Duration::from_millis(1400);
const ERROR_PAUSE: Duration = Duration::from_millis(3500);
/// Shorter than this is a slip of the key, not speech.
const MIN_SAMPLES: usize = 16_000 / 4;
/// How often the worker looks at the clock, the level and the key.
const TICK: Duration = Duration::from_millis(60);
/// A dictation that takes longer than this is given up on, so one stuck job can
/// never block every later one.
const PROCESSING_LIMIT_MS: u64 = 3 * 60 * 1000;

enum Msg {
    /// A key event and the moment it happened.
    Key(Input, Instant),
    Disable,
    /// The job with this number is finished, successfully or not.
    Delivered(u64),
}

pub struct Service {
    sender: Mutex<Option<Sender<Msg>>>,
    enabled: Arc<AtomicBool>,
    problem: Mutex<Option<String>>,
    last_text: Arc<Mutex<Option<String>>>,
    /// Number of the job whose result may still be typed. Anything else is stale.
    current_job: Arc<AtomicU64>,
}

impl Service {
    fn new() -> Self {
        Self {
            sender: Mutex::new(None),
            enabled: Arc::new(AtomicBool::new(false)),
            problem: Mutex::new(None),
            last_text: Arc::new(Mutex::new(None)),
            current_job: Arc::new(AtomicU64::new(0)),
        }
    }

    fn set_problem(&self, problem: Option<String>) {
        if let Ok(mut slot) = self.problem.lock() {
            *slot = problem;
        }
    }

    fn start_if_needed(&self, app: &AppHandle) {
        let Ok(mut sender) = self.sender.lock() else {
            return;
        };
        if sender.is_some() {
            return;
        }

        if !macos::access().input_monitoring {
            self.set_problem(Some(
                "Allow Input Monitoring so Loudio can see the key.".into(),
            ));
            return;
        }

        let (tx, rx) = mpsc::channel();
        let key_tx = tx.clone();
        if let Err(error) = macos::start_listener(move |input, at| {
            let _ = key_tx.send(Msg::Key(input, at));
        }) {
            self.set_problem(Some(format!("{error}")));
            return;
        }

        self.set_problem(None);
        remove_leftover_audio(app);
        bar::prepare(app);

        let shared = Shared {
            app: app.clone(),
            tx: tx.clone(),
            enabled: Arc::clone(&self.enabled),
            last_text: Arc::clone(&self.last_text),
            current_job: Arc::clone(&self.current_job),
        };
        thread::spawn(move || work(shared, rx));
        *sender = Some(tx);
    }
}

/// Registers the service. Called once, as the app starts.
pub fn init(app: &AppHandle, settings: &AppSettings) {
    app.manage(Service::new());
    apply_settings(app, settings);
}

/// Starts or stops dictation to match the saved settings.
pub fn apply_settings(app: &AppHandle, settings: &AppSettings) {
    let service = app.state::<Service>();
    // Read by the key listener on every event, so a new key works at once.
    macos::set_hold_key(super::HoldKey::from_setting(&settings.dictation_key));
    macos::set_second_key(
        (settings.dictation_key_2 != "none" && !settings.dictation_key_2.is_empty())
            .then(|| super::HoldKey::from_setting(&settings.dictation_key_2)),
    );
    service
        .enabled
        .store(settings.dictation_enabled, Ordering::SeqCst);

    if settings.dictation_enabled {
        service.start_if_needed(app);
        let running = service.sender.lock().is_ok_and(|sender| sender.is_some());
        bar::set_always_on(
            app,
            running && settings.show_bar_always,
            &macos::keys_label(),
        );
    } else {
        bar::set_always_on(app, false, "");
        service.set_problem(None);
        if let Ok(sender) = service.sender.lock() {
            if let Some(sender) = sender.as_ref() {
                let _ = sender.send(Msg::Disable);
            }
        }
    }
}

pub fn status(app: &AppHandle) -> Status {
    let service = app.state::<Service>();
    let access = macos::access();
    // Input Monitoring is usually granted after dictation was switched on, while
    // Loudio is open. Starting here means the key works as soon as the user
    // comes back, instead of only after Loudio is reopened.
    if service.enabled.load(Ordering::SeqCst) && access.input_monitoring {
        let was_running = service.sender.lock().is_ok_and(|sender| sender.is_some());
        service.start_if_needed(app);
        let running = service.sender.lock().is_ok_and(|sender| sender.is_some());
        // Started just now, after access was given: show the Bar if wanted.
        if running && !was_running {
            let wanted = crate::paths::settings_path(app)
                .and_then(|path| AppSettings::load_or_default(&path))
                .is_ok_and(|settings| settings.show_bar_always);
            bar::set_always_on(app, wanted, &macos::keys_label());
        }
    }
    let started = service.sender.lock().is_ok_and(|sender| sender.is_some());
    Status {
        supported: true,
        running: started && service.enabled.load(Ordering::SeqCst),
        key: macos::hold_key().label().to_string(),
        input_monitoring: access.input_monitoring,
        accessibility: access.accessibility,
        microphone: macos::microphone() == macos::Microphone::Allowed,
        problem: service.problem.lock().ok().and_then(|slot| slot.clone()),
        fn_key_conflict: macos::hold_key() == super::HoldKey::Fn && macos::fn_key_conflict(),
    }
}

pub fn request_access(app: &AppHandle) -> Status {
    macos::request_access();
    status(app)
}

pub fn open_keyboard_settings() {
    macos::open_keyboard_settings();
}

pub fn open_privacy_settings() {
    macos::open_privacy_settings();
}

/// A click on the Bar's microphone: starts hands-free dictation, or finishes it.
pub fn toggle(app: &AppHandle) {
    let service = app.state::<Service>();
    if !service.enabled.load(Ordering::SeqCst) {
        return;
    }
    if let Ok(sender) = service.sender.lock() {
        if let Some(sender) = sender.as_ref() {
            let _ = sender.send(Msg::Key(Input::Toggle, Instant::now()));
        }
    };
}

/// Types the last result again, for when it went to the wrong place.
pub fn paste_last(app: &AppHandle) -> Result<(), String> {
    let service = app.state::<Service>();
    let text = service
        .last_text
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
        .ok_or_else(|| "There is nothing to paste yet.".to_string())?;
    macos::paste(&text, &known_names(app))
        .map(|_| ())
        .map_err(|error| format!("{error}"))
}

/// What the worker and the delivery threads share.
struct Shared {
    app: AppHandle,
    tx: Sender<Msg>,
    enabled: Arc<AtomicBool>,
    last_text: Arc<Mutex<Option<String>>>,
    current_job: Arc<AtomicU64>,
}

fn work(shared: Shared, rx: Receiver<Msg>) {
    let app = &shared.app;
    let started = Instant::now();
    let millis = |at: Instant| at.saturating_duration_since(started).as_millis() as u64;

    let mut machine = Machine::new();
    let mut recorder: Option<Recorder> = None;
    let mut next_tick = Instant::now() + TICK;
    let mut key_missing_ticks = 0_u8;
    let mut processing_since: Option<u64> = None;

    loop {
        let mut actions: Vec<Action> = Vec::new();

        match rx.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(Msg::Key(input, at)) => {
                if shared.enabled.load(Ordering::SeqCst) {
                    actions.extend(machine.handle(input, millis(at)));
                }
            }
            Ok(Msg::Disable) => {
                machine.reset();
                recorder = None;
                processing_since = None;
                // A result still on its way is now stale and will be dropped.
                shared.current_job.fetch_add(1, Ordering::SeqCst);
                bar::hide(app);
            }
            Ok(Msg::Delivered(job)) => {
                if job == shared.current_job.load(Ordering::SeqCst) {
                    machine.handle(Input::Finished, millis(Instant::now()));
                    processing_since = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        // Timed work runs on the clock, not on silence: steady typing during a
        // hands-free recording must not starve it.
        let now = Instant::now();
        if now >= next_tick {
            next_tick = now + TICK;

            if let Some(active) = recorder.as_ref() {
                bar::level(app, active.level());
            }

            // A key release that was never reported (a locked screen, sleep)
            // would otherwise leave the microphone open until the time limit.
            if machine.is_holding() && !macos::key_is_down() {
                key_missing_ticks += 1;
                if key_missing_ticks >= 2 {
                    key_missing_ticks = 0;
                    actions.extend(machine.handle(Input::KeyUp, millis(now)));
                }
            } else {
                key_missing_ticks = 0;
            }

            actions.extend(machine.handle(Input::Tick, millis(now)));

            if let Some(since) = processing_since {
                if millis(now).saturating_sub(since) > PROCESSING_LIMIT_MS {
                    shared.current_job.fetch_add(1, Ordering::SeqCst);
                    machine.reset();
                    processing_since = None;
                    let generation = bar::show(
                        app,
                        "error",
                        false,
                        Some("That took too long and was given up on.".into()),
                    );
                    bar::hide_after(app, generation, ERROR_PAUSE);
                }
            }
        }

        for action in actions {
            match action {
                Action::Start { locked } => match Recorder::start() {
                    Ok(active) => {
                        recorder = Some(active);
                        super::learn::wake_front_app();
                        bar::show(app, "listening", locked, None);
                    }
                    Err(error) => {
                        machine.reset();
                        let generation = bar::show(app, "error", false, Some(format!("{error}")));
                        bar::hide_after(app, generation, ERROR_PAUSE);
                    }
                },
                Action::Cancel(_) => {
                    recorder = None;
                    bar::hide(app);
                }
                Action::Stop => {
                    let clip = recorder.take().map(Recorder::finish);
                    let job = shared.current_job.fetch_add(1, Ordering::SeqCst) + 1;
                    processing_since = Some(millis(Instant::now()));
                    bar::show(app, "working", false, None);

                    let (app, tx) = (shared.app.clone(), shared.tx.clone());
                    let (last_text, current_job) =
                        (Arc::clone(&shared.last_text), Arc::clone(&shared.current_job));
                    thread::spawn(move || {
                        // Whatever happens in here, the worker must hear that
                        // the job ended, or dictation would stay blocked.
                        let outcome = catch_unwind(AssertUnwindSafe(|| {
                            deliver(&app, clip, &last_text, job, &current_job);
                        }));
                        if outcome.is_err() {
                            let generation = bar::show(
                                &app,
                                "error",
                                false,
                                Some("Something went wrong. Try again.".into()),
                            );
                            bar::hide_after(&app, generation, ERROR_PAUSE);
                        }
                        let _ = tx.send(Msg::Delivered(job));
                    });
                }
            }
        }
    }
}

/// Turns a finished recording into typed text, and shows the outcome on the Bar.
fn deliver(
    app: &AppHandle,
    clip: Option<anyhow::Result<Clip>>,
    last_text: &Arc<Mutex<Option<String>>>,
    job: u64,
    current_job: &Arc<AtomicU64>,
) {
    let outcome = match clip {
        Some(Ok(clip)) => transcribe(app, &clip),
        Some(Err(error)) => Err(format!("{error}")),
        None => Err("Nothing was recorded.".to_string()),
    };

    // Dictation was switched off, or this job was given up on, while it ran.
    if current_job.load(Ordering::SeqCst) != job {
        return;
    }

    // With text selected, a spoken instruction edits it instead.
    let outcome = match outcome {
        Ok(text) => match edit_selection(app, &text) {
            Some(Ok(Edit::Unchanged(message))) => {
                let generation = bar::show(app, "done", false, Some(message));
                bar::hide_after(app, generation, RESULT_PAUSE);
                return;
            }
            Some(Ok(Edit::Changed { text: edited, message })) => {
                if let Ok(mut slot) = last_text.lock() {
                    *slot = Some(edited.clone());
                }
                let (state, message, pause) = match macos::paste_as_is(&edited) {
                    Ok(Typed::Pasted) => ("done", Some(message), RESULT_PAUSE),
                    Ok(Typed::CopiedOnly(reason)) => ("error", Some(reason), ERROR_PAUSE),
                    Err(error) => ("error", Some(format!("Could not type it: {error}")), ERROR_PAUSE),
                };
                let generation = bar::show(app, state, false, message);
                bar::hide_after(app, generation, pause);
                return;
            }
            Some(Err(message)) => Err(message),
            None => Ok(text),
        },
        Err(message) => Err(message),
    };

    let (state, message, pause) = match outcome {
        Ok(text) => {
            if let Ok(mut slot) = last_text.lock() {
                *slot = Some(text.clone());
            }
            crate::history::record_dictation(app, &text);
            match macos::paste(&text, &known_names(app)) {
                Ok(Typed::Pasted) => {
                    super::learn::watch(app, &text);
                    super::tips::after_dictation(app, RESULT_PAUSE);
                    ("done", None, RESULT_PAUSE)
                }
                Ok(Typed::CopiedOnly(reason)) => ("error", Some(reason), ERROR_PAUSE),
                Err(error) => (
                    "error",
                    Some(format!(
                        "Could not type it: {error}. Use Paste last dictation to try again."
                    )),
                    ERROR_PAUSE,
                ),
            }
        }
        Err(message) => ("error", Some(message), ERROR_PAUSE),
    };
    let generation = bar::show(app, state, false, message);
    bar::hide_after(app, generation, pause);
}

/// What an instruction over selected text came to.
enum Edit {
    /// The new text, and what the Bar says once it is typed.
    Changed { text: String, message: String },
    /// Nothing needed changing; the selection is left as it is.
    Unchanged(String),
}

/// How the Bar sums up spelling fixes: "Fixed Meer → Mir (2), Loudeo → Loudio".
pub(super) fn describe_fixes(fixes: &[crate::spelling::Fix]) -> String {
    let listed: Vec<String> = fixes
        .iter()
        .take(3)
        .map(|fix| {
            let counted = if fix.count > 1 { format!(" ({})", fix.count) } else { String::new() };
            format!("{} → {}{counted}", fix.from, fix.to)
        })
        .collect();
    let more = fixes.len().saturating_sub(3);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    format!("Fixed {}{more}", listed.join(", "))
}

/// "Fix spelling" or "fix Mir" over a selection: learned words fixed in it,
/// without the rewriting model. `wanted` is what `spelling::command` read.
fn fix_spelling(settings: &AppSettings, wanted: Option<String>, selected: &str) -> Edit {
    let terms = crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms);
    let is_word = |word: &str| crate::spelling::is_english_word(word);
    // Without a word list, a close spelling could be a real word: only the
    // saved fixes are made.
    let close: Vec<String> = if crate::spelling::can_match_close() { terms.clone() } else { Vec::new() };
    let (fixed, fixes) = match &wanted {
        Some(term) => crate::spelling::fix_term(selected, term, &settings.learned_terms, !close.is_empty(), &is_word),
        None => crate::spelling::fix_all(selected, &settings.learned_terms, &close, &is_word),
    };
    if fixes.is_empty() {
        Edit::Unchanged(match wanted {
            Some(term) => format!("No misspelt {term} in the selection"),
            None => "No learned words to fix in the selection".into(),
        })
    } else {
        Edit::Changed { text: fixed, message: describe_fixes(&fixes) }
    }
}

/// When `spoken` is an instruction and text is selected, the selection changed
/// as it says. `None`: not an edit, so `spoken` is typed as usual.
fn edit_selection(app: &AppHandle, spoken: &str) -> Option<Result<Edit, String>> {
    let settings = settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .ok()
        .filter(|settings| settings.edit_by_voice)?;
    let terms = crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms);
    let spelling = crate::spelling::command(spoken, &settings.learned_terms, &terms);
    let instruction = match &spelling {
        Some(_) => None,
        None => Some(crate::vocabulary::edit_instruction(spoken)?),
    };
    let selected = super::learn::selected_text().or_else(macos::copy_selection)?;
    if selected.chars().count() > crate::rewrite::MAX_EDIT_CHARS {
        return Some(Err("That is too much text to edit at once. Select less.".into()));
    }
    let instruction = match (instruction, spelling) {
        (Some(instruction), _) => instruction,
        (None, Some(wanted)) => {
            let generic = wanted.is_none();
            match fix_spelling(&settings, wanted, &selected) {
                // No learned word in it: "fix spelling" still fixes ordinary
                // spelling mistakes, as it did before, with the rewriting model.
                Edit::Unchanged(_) if generic => "Fix the spelling mistakes only".to_string(),
                edit => return Some(Ok(edit)),
            }
        }
        (None, None) => return None,
    };
    bar::show(app, "working", false, Some("Editing…".into()));
    Some(
        tauri::async_runtime::block_on(crate::rewrite::edit(app, &instruction, &selected))
            .map(|text| Edit::Changed { text, message: "Edited".into() })
            .map_err(|error| format!("{error}")),
    )
}

/// Names and terms the person spelled with capitals, in the Dictionary or by
/// correcting a dictation: these keep their capital mid-sentence.
fn known_names(app: &AppHandle) -> Vec<String> {
    settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .map(|settings| {
            crate::vocabulary::vocabulary_terms(&settings.custom_vocabulary, &settings.learned_terms)
        })
        .unwrap_or_default()
}

fn transcribe(app: &AppHandle, clip: &Clip) -> Result<String, String> {
    if clip.peak < capture::SILENCE_PEAK {
        return Err("No sound came from the microphone. Check that Loudio may use it.".into());
    }
    if clip.samples.len() < MIN_SAMPLES {
        return Err("That was too short to hear.".into());
    }
    // A pause or a hum: Whisper would write "Thank you." or a word from the
    // Dictionary over it, so it is not asked.
    let voiced = crate::speech::voiced_seconds(&clip.samples);
    if voiced < crate::speech::MIN_VOICE_SECONDS {
        return Err("Nothing was heard.".into());
    }

    let path = work_dir(app)
        .map_err(|error| format!("{error}"))?
        .join(format!("dictation-{}.wav", Uuid::new_v4()));
    capture::save(clip, &path).map_err(|error| format!("{error}"))?;

    let settings = settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .map_err(|error| format!("{error}"));
    let result = settings.and_then(|settings| {
        let request = TranscriptionRequest {
            audio_path: path.to_string_lossy().to_string(),
            settings,
            // Read now, while the field being dictated into has the focus.
            context_before: super::learn::text_around_cursor().map(|around| around.before),
        };
        tauri::async_runtime::block_on(crate::commands::transcribe_audio(app.clone(), request))
    });
    // The audio is not kept: nothing here is history yet, and a dictation can be
    // anything, including a password read aloud.
    let _ = std::fs::remove_file(&path);

    let response = result?;
    let text = response.text;
    if text.trim().is_empty() {
        Err("Nothing was recognised.".into())
    } else if crate::speech::made_up(&text, voiced, &known_names(app)) {
        Err("Nothing was heard.".into())
    } else {
        crate::examples::record_dictation(app, &response.said, &text);
        Ok(text)
    }
}

/// A crash between saving and deleting would leave dictated audio on disk;
/// this clears any such file when dictation starts.
fn remove_leftover_audio(app: &AppHandle) {
    let Ok(dir) = work_dir(app) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with("dictation-") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
