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
    /// idle, listening, working, done or error.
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

    fn toggle_notes(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = crate::notes::toggle(app).await;
        });
    }

    fn paste_last(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = super::paste_last(&app);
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
                eprintln!("The Bar's service could not start: {error}");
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

/// The text around the cursor in the app being dictated into.
pub struct AroundCursor {
    pub before: String,
    pub after: String,
}

/// Asked of the extension: apps tell the shell this for input methods, and
/// nothing outside it can read another app's text. `None` where the app does
/// not say (terminals), for a password, or without the extension.
pub fn around_cursor() -> Option<AroundCursor> {
    if !attached() {
        return None;
    }
    let extension = EXTENSION.lock().ok()?.clone()?;
    let connection = CONNECTION.get()?;
    let asked = async {
        let reply = connection
            .call_method(
                Some(extension.as_str()),
                "/io/github/sudsarkar13/LoudioBar",
                Some("io.github.sudsarkar13.LoudioBar"),
                "AroundCursor",
                &(),
            )
            .await
            .ok()?;
        let (known, before, after): (bool, String, String) = reply.body().deserialize().ok()?;
        known.then_some(AroundCursor { before, after })
    };
    tauri::async_runtime::block_on(async {
        tokio::time::timeout(std::time::Duration::from_millis(400), asked).await.ok().flatten()
    })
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
