//! The Bar on Linux. GNOME lets no app keep a window above the others, so a
//! small shell extension (gnome-extension/) draws it, and this is the service on
//! the session bus that tells it what to show and hears what was clicked.

use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Mutex, OnceLock,
};

use futures_util::StreamExt;
use tauri::AppHandle;
use tokio::sync::mpsc;
use zbus::{connection, interface, message::Header, Connection};

pub const NAME: &str = "io.github.sudsarkar13.Loudio";
const PATH: &str = "/io/github/sudsarkar13/Loudio";
const INTERFACE: &str = "io.github.sudsarkar13.Loudio.Bar";

/// What the Bar shows, as it is sent to the extension.
#[derive(Clone, Default)]
struct Now {
    /// idle, listening, working, learning, done or error.
    state: String,
    locked: bool,
    message: String,
    /// The key to hold, as written in the hint.
    key: String,
    notes: bool,
    /// Dictation is switched on.
    enabled: bool,
    /// Stay on screen as a thin dash while idle.
    always: bool,
}

impl Now {
    fn fields(&self) -> (String, bool, String, String, bool, bool, bool) {
        (
            // Nothing has happened yet: at rest.
            if self.state.is_empty() { "idle".to_string() } else { self.state.clone() },
            self.locked,
            self.message.clone(),
            self.key.clone(),
            self.notes,
            self.enabled,
            self.always,
        )
    }
}

enum Update {
    Changed(Now),
    Level(f64),
    Learned(LearnedCard),
    Tip(String),
    Offer(String),
}

/// A fix just learned, for the card above the Bar.
pub struct LearnedCard {
    pub heard: String,
    pub intended: String,
    /// Fixed once more before it is used ("Noted"), or learned.
    pub noted: bool,
    /// The dictation as it reads now, after the fix.
    pub text: String,
    /// The same mistake, or a close spelling, still in that text.
    pub leftovers: Vec<crate::spelling::Fix>,
}

static NOW: Mutex<Now> = Mutex::new(Now {
    state: String::new(),
    locked: false,
    message: String::new(),
    key: String::new(),
    notes: false,
    enabled: false,
    always: false,
});
static UPDATES: OnceLock<mpsc::UnboundedSender<Update>> = OnceLock::new();
/// The extension has said it is showing the Bar.
static ATTACHED: AtomicBool = AtomicBool::new(false);
/// Each change gets a number, so a delayed hide never hides a newer state.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The extension's name on the bus, while it is showing the Bar.
static EXTENSION: Mutex<Option<String>> = Mutex::new(None);
static CONNECTION: OnceLock<Connection> = OnceLock::new();

struct Service {
    app: AppHandle,
}

#[interface(name = "io.github.sudsarkar13.Loudio.Bar")]
impl Service {
    fn get_state(&self) -> (String, bool, String, String, bool, bool, bool) {
        NOW.lock().map(|now| now.fields()).unwrap_or_default()
    }

    /// A click on the microphone, or on the Bar while it listens hands-free.
    fn toggle_dictation(&self) {
        super::toggle(&self.app);
    }

    /// Escape, pressed while Loudio listens.
    fn cancel(&self) {
        super::cancel(&self.app);
    }

    /// A key of several, "Ctrl+Alt+D", was let go one by one.
    fn key_up(&self) {
        super::key_up(&self.app);
    }

    fn toggle_notes(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(message) = crate::notes::toggle(app).await {
                super::show_error(message);
            }
        });
    }

    fn paste_last(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = super::paste_last(&app);
        });
    }

    /// The call offer's button.
    fn take_notes(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(message) = crate::notes::meetings::take_offered(&app).await {
                super::show_error(message);
            }
        });
    }

    /// The learned card's button: the same mistake fixed wherever it is left.
    fn fix_learned(&self) {
        tauri::async_runtime::spawn_blocking(|| match super::learn::fix_leftovers() {
            Ok(message) => {
                let generation = super::show("done", false, Some(message));
                hide_after(generation, super::MESSAGE_PAUSE);
            }
            Err(message) => super::show_error(message),
        });
    }

    /// The extension is showing the Bar, so no notices are needed. Cleared when
    /// it says so, or when it leaves the bus.
    async fn attach(&self, #[zbus(header)] header: Header<'_>, #[zbus(connection)] connection: &Connection) {
        ATTACHED.store(true, Ordering::SeqCst);
        let Some(sender) = header.sender().map(|sender| sender.to_string()) else {
            return;
        };
        if let Ok(mut extension) = EXTENSION.lock() {
            *extension = Some(sender.clone());
        }
        let connection = connection.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(bus) = zbus::fdo::DBusProxy::new(&connection).await else {
                return;
            };
            let Ok(mut changes) = bus.receive_name_owner_changed().await else {
                return;
            };
            while let Some(change) = changes.next().await {
                let Ok(args) = change.args() else {
                    continue;
                };
                if args.name().as_str() == sender && args.new_owner().is_none() {
                    ATTACHED.store(false, Ordering::SeqCst);
                    return;
                }
            }
        });
    }

    fn detach(&self) {
        ATTACHED.store(false, Ordering::SeqCst);
    }
}

/// Puts the service on the bus. Called once, as dictation starts.
pub fn start(app: &AppHandle) {
    let (sender, mut updates) = mpsc::unbounded_channel::<Update>();
    if UPDATES.set(sender).is_err() {
        return;
    }
    let app = app.clone();
    let logs = app.clone();
    tauri::async_runtime::spawn(async move {
        let built = async {
            connection::Builder::session()?
                .name(NAME)?
                .serve_at(PATH, Service { app })?
                .build()
                .await
        }
        .await;
        let connection = match built {
            Ok(connection) => connection,
            Err(error) => {
                let message = format!("The Bar's service could not start: {error}");
                crate::diagnostics::say(&logs, "error", "bar", message, serde_json::Value::Null);
                return;
            }
        };
        let _ = CONNECTION.set(connection.clone());
        while let Some(update) = updates.recv().await {
            let sent = match update {
                Update::Changed(now) => {
                    connection.emit_signal(None::<&str>, PATH, INTERFACE, "Changed", &now.fields()).await
                }
                Update::Level(level) => {
                    connection.emit_signal(None::<&str>, PATH, INTERFACE, "Level", &(level,)).await
                }
                Update::Learned(card) => {
                    let left: Vec<(String, u32)> =
                        card.leftovers.into_iter().map(|fix| (fix.from, fix.count as u32)).collect();
                    let card = (card.heard, card.intended, card.noted, card.text, left);
                    // To the extension alone: it holds what someone wrote.
                    let extension = EXTENSION.lock().ok().and_then(|extension| extension.clone());
                    connection.emit_signal(extension.as_deref(), PATH, INTERFACE, "Learned", &card).await
                }
                Update::Tip(text) => {
                    connection.emit_signal(None::<&str>, PATH, INTERFACE, "Tip", &(text,)).await
                }
                Update::Offer(text) => {
                    connection.emit_signal(None::<&str>, PATH, INTERFACE, "Offer", &(text,)).await
                }
            };
            if let Err(error) = sent {
                eprintln!("The Bar could not be told: {error}");
            }
        }
    });
}

fn send(update: Update) {
    if let Some(updates) = UPDATES.get() {
        let _ = updates.send(update);
    }
}

fn change(change: impl FnOnce(&mut Now)) {
    let Ok(mut now) = NOW.lock() else {
        return;
    };
    change(&mut now);
    send(Update::Changed(now.clone()));
}

/// Whether the extension is showing the Bar right now.
pub fn attached() -> bool {
    ATTACHED.load(Ordering::SeqCst)
}

/// Asks the extension something about the app in use: apps tell the shell about
/// their text for input methods, and nothing outside it can read another app's.
/// `None` without the extension, or with one too old to know the question.
fn ask<B, R>(method: &str, body: &B) -> Option<R>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: serde::de::DeserializeOwned + zbus::zvariant::Type,
{
    if !attached() {
        return None;
    }
    let extension = EXTENSION.lock().ok()?.clone()?;
    let connection = CONNECTION.get()?;
    let asked = connection.call_method(
        Some(extension.as_str()),
        "/io/github/sudsarkar13/LoudioBar",
        Some("io.github.sudsarkar13.LoudioBar"),
        method,
        body,
    );
    let reply = tauri::async_runtime::block_on(async {
        tokio::time::timeout(std::time::Duration::from_millis(400), asked).await.ok()?.ok()
    })?;
    reply.body().deserialize().ok()
}

/// Loudio has just typed: the extension notices from now on whether the person
/// clicks or presses a key.
pub fn typed() {
    let _: Option<()> = ask("Typed", &());
}

/// Whether the cursor is still where Loudio's typing left it. `false` with an
/// extension older than version 8.
pub fn untouched() -> bool {
    ask("Untouched", &()).unwrap_or(false)
}

/// The process of the terminal in use. `None` in any other app, and with an
/// extension older than version 7.
pub fn terminal() -> Option<u32> {
    ask("Terminal", &()).filter(|pid| *pid != 0)
}

/// Makes `text` the selection if a terminal is in use, for it to paste. Whether
/// one is.
pub fn select_for_terminal(text: &str) -> bool {
    ask("SelectForTerminal", &(text,)).unwrap_or(false)
}

/// Whether the window in use is the one Loudio last typed into.
pub fn typed_here() -> bool {
    ask("TypedHere", &()).unwrap_or(false)
}

/// Whether the focused field is a password or a PIN, or a terminal is asking for
/// one. `false` where that cannot be told, as with an extension older than
/// version 5.
pub fn in_password_field() -> bool {
    ask("InPassword", &()).unwrap_or(false) || terminal().is_some_and(super::terminal::asks_password)
}

/// Types `text` into a password field or a terminal, without the clipboard:
/// clipboard history apps would keep it. Whether it was typed.
pub fn type_password(text: &str) -> bool {
    ask("TypePassword", &(text,)).unwrap_or(false)
}

/// The field in use, or as much of a long one as its app tells: its text
/// before the cursor, what is selected, and the text after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub before: String,
    pub selected: String,
    pub after: String,
}

impl Field {
    pub fn text(&self) -> String {
        [self.before.as_str(), &self.selected, &self.after].concat()
    }
}

/// `None` where the app does not say (terminals), and for a password.
pub fn field() -> Option<Field> {
    if let Some(own) = crate::dictation::own_field::now() {
        return Some(Field { before: own.before, selected: own.selected, after: own.after });
    }
    let (known, text, start, end): (bool, String, u32, u32) = ask("Field", &())?;
    if !known {
        return None;
    }
    let mut chars = text.chars();
    let before = chars.by_ref().take(start as usize).collect();
    let selected = chars.by_ref().take(end.saturating_sub(start) as usize).collect();
    Some(Field { before, selected, after: chars.collect() })
}

/// Puts `new` in place of `old`, which starts `start` characters into the field.
/// Only if it is still there, and nothing is selected.
pub fn replace(start: usize, old: &str, new: &str) -> bool {
    ask("Replace", &(start as u32, old, new)).unwrap_or(false)
}

/// Shows a fix just learned above the Bar; it goes by itself after a while.
pub fn show_learned(card: LearnedCard) {
    send(Update::Learned(card));
}

/// Shows a tip above the Bar, where it stays on screen at rest.
pub fn show_tip(text: String) {
    send(Update::Tip(text));
}

/// Offers to take notes in a call; `None` takes the offer away. Whether the Bar
/// is there to show it.
pub fn offer(text: Option<String>) -> bool {
    send(Update::Offer(text.unwrap_or_default()));
    attached() && NOW.lock().is_ok_and(|now| now.enabled)
}

/// Whether the Bar still shows what `state` returned `generation` for.
pub fn is_current(generation: u64) -> bool {
    GENERATION.load(Ordering::SeqCst) == generation
}

pub fn at_rest() -> bool {
    NOW.lock().is_ok_and(|now| now.state.is_empty() || now.state == "idle")
}

/// The key to hold, as the desktop writes it.
pub fn key() -> String {
    NOW.lock()
        .ok()
        .map(|now| now.key.clone())
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| "fn".into())
}

/// Dictation switched on or off, and whether the dash stays while idle.
pub fn configure(enabled: bool, always: bool) {
    change(|now| {
        now.enabled = enabled;
        now.always = always;
    });
}

/// The key to hold, as the hint writes it.
pub fn set_key(key: &str) {
    change(|now| now.key = key.to_string());
}

pub fn set_notes(recording: bool) {
    change(|now| now.notes = recording);
}

/// What the Bar shows now. Returns a number to give to [`hide_after`].
pub fn state(state: &'static str, locked: bool, message: Option<String>) -> u64 {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    change(|now| {
        now.state = state.into();
        now.locked = locked;
        now.message = message.unwrap_or_default();
    });
    generation
}

/// The message while working, if a dictation is being worked on.
pub fn working(message: String) {
    change(|now| {
        if now.state == "working" {
            now.message = message;
        }
    });
}

/// Back to rest after `pause`, unless something newer was shown meanwhile.
pub fn hide_after(generation: u64, pause: std::time::Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(pause);
        if GENERATION.load(Ordering::SeqCst) == generation {
            state("idle", false, None);
        }
    });
}

/// How loud it is, from 0 to 1.
pub fn level(level: f32) {
    send(Update::Level(f64::from(level)));
}
