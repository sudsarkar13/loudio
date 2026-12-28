//! Dictating into other apps on Linux: hold the shortcut, speak, let go, and the
//! words are pasted where the cursor is.
//!
//! The gesture rules are the shared [`machine`](super::machine). What reads the
//! shortcut and types is [`portal`], which works the same on Wayland and X11.
//! One worker thread owns the recorder and the machine; the shortcut and the
//! transcription threads talk to it through a channel.

mod bar;
mod clipboard;
mod desktop;
mod extension;
mod field;
mod learn;
mod portal;
mod recorder;
mod terminal;

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    process::Command,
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
    fixes::{edit_selection, Edit},
    machine::{processing_limit_ms, Action, Input, Machine, LATE},
    shortcut::{is_capturing, Shortcut},
    tips, Status,
};
use crate::{
    models::{AppSettings, TranscriptionRequest},
    paths::{settings_path, work_dir},
};
pub use desktop::{fix_screenshot_key, screenshot_key_is_lost};
pub use extension::Status as BarExtensionStatus;
use portal::{Link, OnKey, Which};
use recorder::{Clip, Recorder};

/// Sent to the window with `true` when the shortcut goes down and `false` when
/// it comes up.
const KEY_EVENT: &str = "dictation://key";
/// How long a result or an error stays on the Bar.
const RESULT_PAUSE: Duration = Duration::from_millis(1400);
const ERROR_PAUSE: Duration = Duration::from_millis(3500);
/// Long enough to read what was changed.
const MESSAGE_PAUSE: Duration = Duration::from_secs(4);
/// Shorter than this is a slip of the key, not speech.
const MIN_SAMPLES: usize = 16_000 / 4;
/// How often the worker looks at the clock.
const TICK: Duration = Duration::from_millis(60);

/// What the Bar says. Without the extension that draws it, a notice on the
/// desktop says it instead.
fn show(state: &'static str, locked: bool, message: Option<String>) -> u64 {
    let generation = bar::state(state, locked, message.clone());
    if !bar::attached() {
        portal::show(match state {
            "listening" if locked => Some("Listening. Press the key again to finish.".into()),
            "listening" => Some("Listening. Let go of the key to finish.".into()),
            "working" => Some("Transcribing…".into()),
            "error" => message,
            _ => None,
        });
    }
    generation
}

/// Says what a dictation being worked on is doing. Notes and files are written
/// by the same code, and have no place on the Bar.
pub fn working(message: String) {
    bar::working(message);
}

/// Offers to take notes in a call, above the Bar; `None` takes it away.
pub fn offer_notes(text: Option<String>) -> bool {
    bar::offer(text)
}

/// A short message on the Bar, unless a dictation is using it.
pub fn say(message: String) {
    if bar::at_rest() {
        let generation = show("done", false, Some(message));
        bar::hide_after(generation, MESSAGE_PAUSE);
    }
}

fn show_error(message: String) {
    let generation = show("error", false, Some(message));
    bar::hide_after(generation, ERROR_PAUSE);
}

/// Written to the diagnostic log, where Settings can open it.
fn log(app: &AppHandle, level: &str, message: String) {
    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: level.into(),
            scope: "dictation".into(),
            message,
            fields: serde_json::Value::Null,
        },
    );
}

enum Msg {
    /// A key event and the moment it happened.
    Key(Input, Instant),
    Disable,
    /// The job with this number is finished, successfully or not.
    Delivered(u64),
}

struct Service {
    sender: Mutex<Option<Sender<Msg>>>,
    enabled: Arc<AtomicBool>,
    link: Arc<Link>,
    last_text: Arc<Mutex<Option<String>>>,
    /// Number of the job whose result may still be typed. Anything else is stale.
    current_job: Arc<AtomicU64>,
}

impl Service {
    fn new() -> Self {
        Self {
            sender: Mutex::new(None),
            enabled: Arc::new(AtomicBool::new(false)),
            link: Arc::new(Link::default()),
            last_text: Arc::new(Mutex::new(None)),
            current_job: Arc::new(AtomicU64::new(0)),
        }
    }

    fn start_if_needed(&self, app: &AppHandle) {
        let Ok(mut sender) = self.sender.lock() else {
            return;
        };
        if sender.is_some() {
            return;
        }
        remove_leftover_audio(app);
        let (tx, rx) = mpsc::channel();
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

    /// Asks the desktop for the shortcut and for typing. `ask` shows its
    /// dialogs; without it only what was allowed before is set up again.
    fn connect(&self, app: &AppHandle, ask: bool) {
        if let Some(on_key) = self.on_key(app) {
            self.link.connect(app, on_key, ask);
        }
    }

    fn on_key(&self, app: &AppHandle) -> Option<OnKey> {
        let sender = self.sender.lock().ok().and_then(|sender| sender.clone())?;
        let window = app.clone();
        Some(Arc::new(move |input| {
            if input == Input::KeyDown && is_capturing() {
                return;
            }
            // Settings shows the key moving, so a key the desktop never
            // reports can be told apart from one that dictation ignores.
            let _ = window.emit(KEY_EVENT, input == Input::KeyDown);
            let _ = sender.send(Msg::Key(input, Instant::now()));
        }))
    }
}

/// Registers the service. Called once, as the app starts.
pub fn init(app: &AppHandle, settings: &AppSettings) {
    app.manage(Service::new());
    bar::start(app);
    apply_settings(app, settings);
}

/// Starts or stops dictation to match the saved settings.
pub fn apply_settings(app: &AppHandle, settings: &AppSettings) {
    let service = app.state::<Service>();
    service
        .enabled
        .store(settings.dictation_enabled, Ordering::SeqCst);
    bar::configure(settings.dictation_enabled, settings.show_bar_always);

    if settings.dictation_enabled {
        service.start_if_needed(app);
        service.connect(app, false);
    } else if let Ok(sender) = service.sender.lock() {
        if let Some(sender) = sender.as_ref() {
            let _ = sender.send(Msg::Disable);
        }
    }
}

pub fn status(app: &AppHandle) -> Status {
    let service = app.state::<Service>();
    let link = service.link.snapshot();
    let started = service.sender.lock().is_ok_and(|sender| sender.is_some());
    let bound = link.shortcut.is_some();
    Status {
        supported: true,
        running: started && bound && service.enabled.load(Ordering::SeqCst),
        key: link.shortcut.unwrap_or_default(),
        second_key: link.second.unwrap_or_default(),
        input_monitoring: bound,
        accessibility: link.typing,
        microphone: true,
        problem: link.problem,
        fn_key_conflict: false,
    }
}

/// The person pressed Allow access: the desktop asks them for the shortcut and
/// for typing. They answer in its dialogs, so this returns at once and the
/// Settings page looks again.
pub fn request_access(app: &AppHandle) -> Status {
    let service = app.state::<Service>();
    service.start_if_needed(app);
    service.connect(app, true);
    status(app)
}

/// Notes started or stopped: the Bar's dash turns red while they are taken.
pub fn notes_changed(recording: bool) {
    bar::set_notes(recording);
}

/// Whether the Bar's GNOME extension is installed and showing the Bar.
pub fn bar_extension_status() -> BarExtensionStatus {
    extension::status()
}

/// Copies the extension in and turns it on, for the next login.
pub fn install_bar_extension() -> Result<BarExtensionStatus, String> {
    extension::install()
}

/// The person wants another key: the desktop shows its dialog again. `setting` is
/// what they pressed in Loudio's own window, for the desktop to suggest.
pub fn change_key(app: &AppHandle, second: bool, setting: &str) {
    let service = app.state::<Service>();
    service.start_if_needed(app);
    if let Some(on_key) = service.on_key(app) {
        let which = if second { Which::Second } else { Which::First };
        let trigger = Shortcut::from_setting(setting).map(Shortcut::trigger);
        service.link.change_key(app, on_key, which, trigger);
    }
}

/// Back to one key to hold.
pub fn remove_second_key(app: &AppHandle) {
    let service = app.state::<Service>();
    service.start_if_needed(app);
    if let Some(on_key) = service.on_key(app) {
        service.link.remove_second_key(app, on_key);
    }
}

fn open_settings(panel: &str) {
    let _ = Command::new("gnome-control-center").arg(panel).spawn();
}

pub fn open_keyboard_settings() {
    open_settings("keyboard");
}

pub fn open_privacy_settings(_app: &AppHandle) {
    open_settings("privacy");
}

/// Starts hands-free dictation, or finishes it.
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

/// Throws away what is being recorded.
fn cancel(app: &AppHandle) {
    press(app, Input::Escape);
}

/// The key was let go in a way the desktop does not tell of.
fn key_up(app: &AppHandle) {
    press(app, Input::KeyUp);
}

fn press(app: &AppHandle, input: Input) {
    let service = app.state::<Service>();
    if let Ok(sender) = service.sender.lock() {
        if let Some(sender) = sender.as_ref() {
            let _ = sender.send(Msg::Key(input, Instant::now()));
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
    field::starting();
    paste(app, &text).map(|_| ())
}

/// Types `text` where the cursor is, continuing what is already there: a space
/// after a word, a small letter in the middle of a sentence, no full stop
/// before more words. Returns the text as it was typed, with the dictation it
/// was joined to, and the field as it was before them.
fn paste(app: &AppHandle, text: &str) -> Result<(String, Option<bar::Field>), String> {
    if bar::in_password_field() && bar::type_password(text) {
        field::forget();
        return Ok((text.to_string(), None));
    }
    let mut now = field::now();
    let erase = now.join(text);
    let text = match (now.before(), &now.field) {
        (Some(before), Some(field)) => {
            crate::vocabulary::fit_to_context(text, before, &field.after, &known_names(app))
        }
        _ => text.to_string(),
    };
    let terminal = bar::select_for_terminal(&text);
    app.state::<Service>().link.paste(app, text.clone(), terminal, erase)?;
    Ok(now.typed(&text))
}

/// Types an edit over the selection it was made from.
fn type_edit(app: &AppHandle, edit: Edit) {
    let message = match edit {
        Edit::Unchanged(message) => message,
        Edit::Changed { text, message } => {
            let now = field::now();
            if let Err(error) = app.state::<Service>().link.paste(app, text.clone(), false, 0) {
                log(app, "error", format!("Could not edit the selection: {error}"));
                return show_error(error);
            }
            now.typed(&text);
            if let Ok(mut slot) = app.state::<Service>().last_text.lock() {
                *slot = Some(text);
            }
            message
        }
    };
    log(app, "info", "Edited the selection".into());
    let generation = show("done", false, Some(message));
    bar::hide_after(generation, MESSAGE_PAUSE);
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
            Ok(Msg::Disable) => {
                machine.reset();
                recorder = None;
                give_up_at = None;
                // A result still on its way is now stale and will be dropped.
                if let Ok(mut jobs) = shared.given_up.lock() {
                    jobs.clear();
                }
                shared.current_job.fetch_add(1, Ordering::SeqCst);
                crate::tray::dictation_listening(app, false);
                show("idle", false, None);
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

        // Timed work runs on the clock, not on silence.
        let now = Instant::now();
        if now >= next_tick {
            next_tick = now + TICK;
            actions.extend(machine.handle(Input::Tick, millis(now)));

            if let Some(active) = recorder.as_ref() {
                bar::level(active.level());
            }

            if let Some(at) = give_up_at {
                if millis(now) > at {
                    if let Ok(mut jobs) = shared.given_up.lock() {
                        jobs.push(shared.current_job.load(Ordering::SeqCst));
                    }
                    shared.current_job.fetch_add(1, Ordering::SeqCst);
                    machine.reset();
                    give_up_at = None;
                    log(app, "error", "A dictation took too long and was given up".into());
                    show_error("This is taking long. You can dictate again.".into());
                }
            }
        }

        for action in actions {
            match action {
                Action::Start { locked } => {
                    field::starting();
                    match Recorder::start() {
                        Ok(active) => {
                            recorder = Some(active);
                            crate::rewrite::wake(app);
                            crate::tray::dictation_listening(app, true);
                            show("listening", locked, None);
                            log(app, "info", "Listening".into());
                        }
                        Err(error) => {
                            machine.reset();
                            log(app, "error", format!("The microphone could not be opened: {error:#}"));
                            show_error(format!("{error}"));
                        }
                    }
                }
                Action::Cancel(_) => {
                    recorder = None;
                    // A double tap is a first tap given up on, then a second.
                    field::nothing_typed();
                    crate::tray::dictation_listening(app, false);
                    show("idle", false, None);
                }
                Action::Stop => {
                    let clip = recorder.take().map(Recorder::finish);
                    crate::tray::dictation_listening(app, false);
                    show("working", false, None);
                    let job = shared.current_job.fetch_add(1, Ordering::SeqCst) + 1;
                    let samples = match &clip {
                        Some(Ok(clip)) => clip.samples.len(),
                        _ => 0,
                    };
                    give_up_at = Some(millis(Instant::now()) + processing_limit_ms(samples));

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
                            show_error("Something went wrong. Try again.".into());
                        }
                        let _ = tx.send(Msg::Delivered(job));
                    });
                }
            }
        }
    }
}

/// Turns a finished recording into typed text, and says what went wrong if it
/// could not.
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
    let password = bar::in_password_field();
    let outcome = match clip {
        Some(Ok(clip)) => {
            log(
                app,
                "info",
                format!("Heard {:.1} s, loudest {:.3}", clip.samples.len() as f32 / 16_000.0, clip.peak),
            );
            transcribe(app, &clip, password, is_wanted)
        }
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
                say(LATE.into());
            }
        }
        return;
    }

    // With text selected, a spoken instruction edits it instead.
    let selected = || field::now().field.map(|field| field.selected).filter(|text| !text.trim().is_empty());
    let editing = || {
        show("working", false, Some("Editing…".into()));
    };
    if let Some(edit) = outcome.as_ref().ok().and_then(|text| edit_selection(app, text, selected, editing)) {
        match edit {
            Ok(edit) => type_edit(app, edit),
            Err(message) => {
                log(app, "warn", format!("Could not edit the selection: {message}"));
                show_error(message);
            }
        }
        return;
    }

    match outcome {
        Ok(text) => {
            if let Ok(mut slot) = last_text.lock() {
                *slot = Some(text.clone());
            }
            if !password && !bar::in_password_field() {
                crate::history::record_dictation(app, &text);
            }
            let words = text.split_whitespace().count();
            let pasted = paste(app, &text);
            match pasted {
                Ok((typed, field)) => {
                    let generation = show("done", false, None);
                    bar::hide_after(generation, RESULT_PAUSE);
                    learn::watch(app, &typed, field);
                    tips::after_dictation(app, RESULT_PAUSE, bar::key, |_, text| bar::show_tip(text));
                    log(app, "info", format!("Typed {words} words"));
                }
                Err(message) => {
                    log(app, "error", format!("Could not type: {message}"));
                    show_error(format!(
                        "{message} Use Paste last dictation in Loudio's menu to try again."
                    ));
                }
            }
        }
        Err(message) => {
            log(app, "warn", format!("Nothing typed: {message}"));
            field::nothing_typed();
            show_error(message);
        }
    }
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
    if clip.peak < recorder::SILENCE_PEAK {
        return Err("No sound came from the microphone. Check that it is not muted.".into());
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
    recorder::save(clip, &path).map_err(|error| format!("{error}"))?;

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
            context_before: field::now().before().map(str::to_string),
        };
        tauri::async_runtime::block_on(crate::commands::transcribe_audio(app.clone(), request))
    });
    // The audio is not kept: a dictation can be anything, including a password
    // read aloud.
    let _ = std::fs::remove_file(&path);

    let response = result?;
    crate::hindsight::dictated(app, clip.samples.len() as u64 / 16, started.elapsed().as_millis() as u64, &response, &tone);
    let text = response.text;
    if text.trim().is_empty() {
        Err("Nothing was recognised.".into())
    } else if crate::speech::made_up(&text, voiced, &known_names(app)) {
        Err("Nothing was heard.".into())
    } else {
        if is_wanted() && !password && !bar::in_password_field() {
            crate::examples::record_dictation(app, &response.said, &text);
        }
        Ok(text)
    }
}

/// A crash between saving and deleting would leave dictated audio on disk;
/// this clears any such file when dictation starts.
fn remove_leftover_audio(app: &AppHandle) {
    let Ok(entries) = work_dir(app).and_then(|dir| Ok(std::fs::read_dir(dir)?)) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with("dictation-") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
