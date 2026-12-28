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

use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use super::{
    bar,
    capture::{self, Clip, Recorder},
    fixes::{edit_selection, Edit},
    machine::{processing_limit_ms, Action, Input, Machine, LATE},
    shortcut::{self, Key},
    system,
    typing::{self, Typed},
    Status,
};
use crate::{
    models::{AppSettings, TranscriptionRequest},
    paths::{settings_path, work_dir},
};

/// Sent to the window for choosing a shortcut: the key, and whether it went down.
const CAPTURED_EVENT: &str = "dictation://captured";
/// How long a result or an error stays on the Bar.
const RESULT_PAUSE: Duration = Duration::from_millis(1400);
const ERROR_PAUSE: Duration = Duration::from_millis(3500);
/// Shorter than this is a slip of the key, not speech.
const MIN_SAMPLES: usize = 16_000 / 4;
/// How often the worker looks at the clock, the level and the key.
const TICK: Duration = Duration::from_millis(60);

enum Msg {
    /// A key event and the moment it happened.
    Key(Input, Instant),
    /// A key pressed or let go in the window for choosing a shortcut.
    Captured(Key, bool),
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

        if !system::access().input_monitoring {
            self.set_problem(Some(
                "Loudio may not see the key yet. Press Allow access.".into(),
            ));
            return;
        }

        let (tx, rx) = mpsc::channel();
        let key_tx = tx.clone();
        let captured_tx = tx.clone();
        if let Err(error) = system::start_listener(
            move |input, at| {
                let _ = key_tx.send(Msg::Key(input, at));
            },
            move |key, is_down| {
                let _ = captured_tx.send(Msg::Captured(key, is_down));
            },
        ) {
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
            given_up: GivenUp::default(),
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
    shortcut::watch(&settings.dictation_key, &settings.dictation_key_2);
    service
        .enabled
        .store(settings.dictation_enabled, Ordering::SeqCst);
    // The key is kept from the other apps only while it dictates.
    system::set_enabled(settings.dictation_enabled);

    if settings.dictation_enabled {
        service.start_if_needed(app);
        let running = service.sender.lock().is_ok_and(|sender| sender.is_some());
        bar::set_always_on(
            app,
            running && settings.show_bar_always,
            &shortcut::watched_label(),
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
    let access = system::access();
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
            bar::set_always_on(app, wanted, &shortcut::watched_label());
        }
    }
    #[cfg(target_os = "macos")]
    system::choose_tap();
    let started = service.sender.lock().is_ok_and(|sender| sender.is_some());
    let (first, second) = shortcut::watched();
    let has_fn = [Some(first), second].into_iter().flatten().any(|keys| keys.has(Key::FN));
    Status {
        supported: true,
        running: started && service.enabled.load(Ordering::SeqCst),
        key: first.label(),
        second_key: second.map_or_else(String::new, |keys| keys.label()),
        input_monitoring: access.input_monitoring,
        accessibility: access.accessibility,
        microphone: system::microphone() == system::Microphone::Allowed,
        problem: service.problem.lock().ok().and_then(|slot| slot.clone()),
        fn_key_conflict: has_fn && system::fn_key_conflict(),
    }
}

pub fn request_access(app: &AppHandle) -> Status {
    #[cfg(target_os = "macos")]
    system::request_access(start_again(app));
    #[cfg(not(target_os = "macos"))]
    system::request_access();
    status(app)
}

/// Opens Loudio anew, which gives it the access that was just allowed. Not while
/// notes are being taken: then it says what to do.
#[cfg(target_os = "macos")]
fn start_again(app: &AppHandle) -> impl FnOnce() + Send + 'static {
    let app = app.clone();
    move || {
        if crate::notes::current().is_some() {
            app.state::<Service>()
                .set_problem(Some("Access is allowed. Open Loudio again after these notes to use it.".into()));
            return;
        }
        crate::diagnostics::record(
            &app,
            &crate::diagnostics::DiagnosticEvent {
                level: "info".into(),
                scope: "dictation".into(),
                message: "Access was allowed; starting again to use it".into(),
                fields: serde_json::Value::Null,
            },
        );
        app.request_restart();
    }
}

pub fn open_keyboard_settings() {
    system::open_keyboard_settings();
}

pub fn open_privacy_settings(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    system::open_privacy_settings(start_again(app));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        system::open_privacy_settings();
    }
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
    typing::paste(&text, &known_names(app))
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
    given_up: GivenUp,
}

/// The dictations that took too long and may still finish. Switching dictation
/// off forgets them, so what they write down then is dropped.
type GivenUp = Arc<Mutex<Vec<u64>>>;

fn work(shared: Shared, rx: Receiver<Msg>) {
    let app = &shared.app;
    let started = Instant::now();
    let millis = |at: Instant| at.saturating_duration_since(started).as_millis() as u64;

    let mut machine = Machine::new();
    let mut recorder: Option<Recorder> = None;
    let mut next_tick = Instant::now() + TICK;
    let mut key_missing_ticks = 0_u8;
    // When the dictation being written down is given up on.
    let mut give_up_at: Option<u64> = None;

    loop {
        let mut actions: Vec<Action> = Vec::new();

        match rx.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(Msg::Key(input, at)) => {
                if shared.enabled.load(Ordering::SeqCst) {
                    actions.extend(machine.handle(input, millis(at)));
                }
            }
            Ok(Msg::Captured(key, is_down)) => {
                let _ = app.emit(CAPTURED_EVENT, (key.code(), is_down));
            }
            Ok(Msg::Disable) => {
                machine.reset();
                recorder = None;
                give_up_at = None;
                // A result still on its way is now stale and will be dropped.
                if let Ok(mut jobs) = shared.given_up.lock() {
                    jobs.clear();
                }
                shared.current_job.fetch_add(1, Ordering::SeqCst);
                bar::hide(app);
            }
            Ok(Msg::Delivered(job)) => {
                if job == shared.current_job.load(Ordering::SeqCst) {
                    machine.handle(Input::Finished, millis(Instant::now()));
                    give_up_at = None;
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
            if machine.is_holding() && !system::key_is_down() {
                key_missing_ticks += 1;
                if key_missing_ticks >= 2 {
                    key_missing_ticks = 0;
                    actions.extend(machine.handle(Input::KeyUp, millis(now)));
                }
            } else {
                key_missing_ticks = 0;
            }

            actions.extend(machine.handle(Input::Tick, millis(now)));

            if let Some(at) = give_up_at {
                if millis(now) > at {
                    if let Ok(mut jobs) = shared.given_up.lock() {
                        jobs.push(shared.current_job.load(Ordering::SeqCst));
                    }
                    shared.current_job.fetch_add(1, Ordering::SeqCst);
                    machine.reset();
                    give_up_at = None;
                    log(app, "error", "A dictation took too long and was given up".into());
                    let generation = bar::show(
                        app,
                        "error",
                        false,
                        Some("This is taking long. You can dictate again.".into()),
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
                        crate::rewrite::wake(app);
                        super::field::wake_front_app();
                        bar::show(app, "listening", locked, None);
                    }
                    Err(error) => {
                        machine.reset();
                        log(app, "error", format!("The microphone could not be opened: {error:#}"));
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
                    let samples = match &clip {
                        Some(Ok(clip)) => clip.samples.len(),
                        _ => 0,
                    };
                    give_up_at = Some(millis(Instant::now()) + processing_limit_ms(samples));
                    bar::show(app, "working", false, None);

                    let (app, tx) = (shared.app.clone(), shared.tx.clone());
                    let (last_text, current_job) =
                        (Arc::clone(&shared.last_text), Arc::clone(&shared.current_job));
                    let given_up = Arc::clone(&shared.given_up);
                    thread::spawn(move || {
                        // Whatever happens in here, the worker must hear that
                        // the job ended, or dictation would stay blocked.
                        let outcome = catch_unwind(AssertUnwindSafe(|| {
                            deliver(&app, clip, &last_text, job, &current_job, &given_up);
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
/// Written to the log, as on Linux.
fn log(app: &AppHandle, level: &str, message: String) {
    crate::diagnostics::say(app, level, "dictation", message, serde_json::Value::Null);
}

fn deliver(
    app: &AppHandle,
    clip: Option<anyhow::Result<Clip>>,
    last_text: &Arc<Mutex<Option<String>>>,
    job: u64,
    current_job: &Arc<AtomicU64>,
    given_up: &GivenUp,
) {
    let was_given_up = || given_up.lock().is_ok_and(|jobs| jobs.contains(&job));
    let is_wanted = || current_job.load(Ordering::SeqCst) == job || was_given_up();
    // What is said into a password field is typed but never saved. Asked when
    // the key is let go and again before saving: the cursor may move meanwhile.
    let password = super::learn::in_password_field();
    let outcome = match clip {
        Some(Ok(clip)) => transcribe(app, &clip, password, is_wanted),
        Some(Err(error)) => Err(format!("{error}")),
        None => Err("Nothing was recorded.".to_string()),
    };

    // Dictation was switched off, or this job was given up on, while it ran. Where
    // the cursor is now is not where it was meant to go, but it is not lost.
    let current = current_job.load(Ordering::SeqCst);
    if current != job {
        if let (true, false, Ok(text)) = (was_given_up(), password, outcome) {
            crate::history::record_dictation(app, &text);
            // Unless another one was dictated meanwhile.
            if current == job + 1 {
                if let Ok(mut slot) = last_text.lock() {
                    *slot = Some(text);
                }
                bar::say(app, LATE.into());
            }
        }
        return;
    }

    // With text selected, a spoken instruction edits it instead.
    let outcome = match outcome {
        Ok(text) => match edit_selection(
            app,
            &text,
            || super::learn::selected_text().or_else(typing::copy_selection),
            || {
                bar::show(app, "working", false, Some("Editing…".into()));
            },
        ) {
            Some(Ok(Edit::Unchanged(message))) => {
                let generation = bar::show(app, "done", false, Some(message));
                bar::hide_after(app, generation, RESULT_PAUSE);
                return;
            }
            Some(Ok(Edit::Changed { text: edited, message })) => {
                if let Ok(mut slot) = last_text.lock() {
                    *slot = Some(edited.clone());
                }
                let (state, message, pause) = match typing::paste_as_is(&edited) {
                    Ok(Typed::Pasted) => ("done", Some(message), RESULT_PAUSE),
                    Ok(Typed::CopiedOnly(reason)) => ("error", Some(reason), ERROR_PAUSE),
                    Err(error) => ("error", Some(format!("Could not type it: {error}")), ERROR_PAUSE),
                };
                if state == "done" {
                    log(app, "info", "Edited the selection".into());
                } else {
                    log(app, "error", format!("Could not edit the selection: {}", message.as_deref().unwrap_or_default()));
                }
                let generation = bar::show(app, state, false, message);
                bar::hide_after(app, generation, pause);
                return;
            }
            Some(Err(message)) => {
                log(app, "warn", format!("Could not edit the selection: {message}"));
                let generation = bar::show(app, "error", false, Some(message));
                bar::hide_after(app, generation, ERROR_PAUSE);
                return;
            }
            None => Ok(text),
        },
        Err(message) => Err(message),
    };

    let (state, message, pause) = match outcome {
        Ok(text) => {
            if let Ok(mut slot) = last_text.lock() {
                *slot = Some(text.clone());
            }
            if !password && !super::learn::in_password_field() {
                crate::history::record_dictation(app, &text);
            }
            match typing::paste(&text, &known_names(app)) {
                Ok((Typed::Pasted, typed)) => {
                    super::learn::watch(app, &typed);
                    super::tips::after_dictation(app, RESULT_PAUSE, shortcut::watched_label, bar::show_tip);
                    log(app, "info", format!("Typed {} words", text.split_whitespace().count()));
                    ("done", None, RESULT_PAUSE)
                }
                Ok((Typed::CopiedOnly(reason), _)) => {
                    log(app, "error", format!("Could not type: {reason}"));
                    ("error", Some(reason), ERROR_PAUSE)
                }
                Err(error) => {
                    log(app, "error", format!("Could not type: {error:#}"));
                    let message = format!("Could not type it: {error}. Use Paste last dictation to try again.");
                    ("error", Some(message), ERROR_PAUSE)
                }
            }
        }
        Err(message) => {
            log(app, "warn", format!("Nothing typed: {message}"));
            ("error", Some(message), ERROR_PAUSE)
        }
    };
    let generation = bar::show(app, state, false, message);
    bar::hide_after(app, generation, pause);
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

/// `is_wanted` says whether dictation is still on for it, once it is written down.
fn transcribe(
    app: &AppHandle,
    clip: &Clip,
    password: bool,
    is_wanted: impl Fn() -> bool,
) -> Result<String, String> {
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
    let tone = settings.as_ref().map(|settings| settings.cleanup_level.clone()).unwrap_or_default();
    let started = Instant::now();
    let result = settings.and_then(|mut settings| {
        if password {
            // Reworded by the model it would be the wrong password, and its
            // field shows only dots.
            settings.cleanup_level = "exact".into();
            settings.smart_punctuation = false;
        }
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
    crate::hindsight::dictated(app, clip.samples.len() as u64 / 16, started.elapsed().as_millis() as u64, &response, &tone);
    let text = response.text;
    if text.trim().is_empty() {
        Err("Nothing was recognised.".into())
    } else if crate::speech::made_up(&text, voiced, &known_names(app)) {
        Err("Nothing was heard.".into())
    } else {
        if is_wanted() && !password && !super::learn::in_password_field() {
            crate::examples::record_dictation(app, &response.said, &text);
        }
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
