//! What Linux lets an app do from the background, through the desktop's portals.
//!
//! Wayland has no way for an app to read a key or type into another app on its
//! own, so both are asked for: a global shortcut, which tells when it is pressed
//! and when it is let go, and remote input, which types a paste into whatever has
//! the focus. The desktop asks the person once and remembers the answer.

use std::{
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use ashpd::{
    desktop::{
        clipboard::{Clipboard, SetSelectionOptions},
        global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut},
        notification::{Notification, NotificationProxy},
        remote_desktop::{DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions},
        PersistMode, Session,
    },
    AppID,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio::{
    sync::{mpsc, oneshot, Notify, OnceCell},
    time::{sleep, timeout},
};

use super::super::machine::Input;

const APP_ID: &str = "io.github.sudsarkar13.loudio";
/// A suggestion, written as the shortcuts specification has it; the desktop
/// lets the person pick another. One key that few apps use and the desktop does
/// not.
const PREFERRED_TRIGGER: &str = "Insert";
const NOTICE_ID: &str = "loudio-dictation";
const TEXT_TYPES: &[&str] = &["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];

/// Linux key codes for Ctrl and V.
const KEY_LEFTCTRL: i32 = 29;
const KEY_V: i32 = 47;

pub type OnKey = Arc<dyn Fn(Input) + Send + Sync>;

/// What the person has already allowed, kept so the next start asks nothing.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    shortcut_bound: bool,
    /// The desktop asks for the key only when it is given a shortcut it has not
    /// seen, so choosing a different key means binding under a new name.
    shortcut_slot: u32,
    /// The desktop hands out a new one each time the remote input is started.
    remote_token: Option<String>,
}

impl Saved {
    fn shortcut_id(&self) -> String {
        format!("dictate-hold-{}", self.shortcut_slot + 1)
    }
}

static SAVED_LOCK: Mutex<()> = Mutex::new(());

impl Saved {
    fn path(app: &AppHandle) -> Option<PathBuf> {
        crate::paths::app_data_dir(app)
            .ok()
            .map(|dir| dir.join("dictation-linux.json"))
    }

    fn load(app: &AppHandle) -> Self {
        Self::path(app)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn update(app: &AppHandle, change: impl FnOnce(&mut Self)) {
        let Some(path) = Self::path(app) else {
            return;
        };
        let _guard = SAVED_LOCK.lock();
        let mut saved = Self::load(app);
        change(&mut saved);
        if let Ok(text) = serde_json::to_string(&saved) {
            let _ = std::fs::write(path, text);
        }
    }
}

#[derive(Default)]
struct State {
    /// How the shortcut is written, once the desktop has bound it.
    shortcut: Option<String>,
    shortcut_running: bool,
    typing: bool,
    typing_running: bool,
    problem: Option<String>,
}

pub struct Snapshot {
    pub shortcut: Option<String>,
    pub typing: bool,
    pub problem: Option<String>,
}

struct Paste {
    text: String,
    reply: oneshot::Sender<Result<(), String>>,
}

#[derive(Default)]
pub struct Link {
    state: Mutex<State>,
    /// Told when the person wants to choose another key.
    restart: Notify,
    jobs: Mutex<Option<mpsc::UnboundedSender<Paste>>>,
}

impl Link {
    pub fn snapshot(&self) -> Snapshot {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Snapshot {
            shortcut: state.shortcut.clone(),
            typing: state.typing,
            problem: state.problem.clone(),
        }
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }

    /// Starts what is not running. Without `ask`, only what was allowed before
    /// is started, so no dialog appears out of the blue; `ask` is the person
    /// pressing Allow access.
    pub fn connect(self: &Arc<Self>, app: &AppHandle, on_key: OnKey, ask: bool) {
        let saved = Saved::load(app);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());

        if !state.shortcut_running && (ask || saved.shortcut_bound) {
            state.shortcut_running = true;
            state.problem = None;
            let (link, app, on_key) = (Arc::clone(self), app.clone(), on_key.clone());
            tauri::async_runtime::spawn(async move {
                // Ok means the person asked for another key: bind again.
                let ended = loop {
                    if let Err(problem) = watch_shortcut(&link, &app, on_key.clone()).await {
                        break Err::<(), String>(problem);
                    }
                };
                link.change(|state| {
                    state.shortcut_running = false;
                    state.shortcut = None;
                    if let Err(problem) = ended {
                        state.problem = Some(problem);
                    }
                });
            });
        }

        if !state.typing_running && (ask || saved.remote_token.is_some()) {
            state.typing_running = true;
            state.problem = None;
            let (link, app) = (Arc::clone(self), app.clone());
            tauri::async_runtime::spawn(async move {
                let ended = serve_typing(&link, &app).await;
                if let Ok(mut jobs) = link.jobs.lock() {
                    *jobs = None;
                }
                link.change(|state| {
                    state.typing_running = false;
                    state.typing = false;
                    if let Err(problem) = ended {
                        state.problem = Some(problem);
                    }
                });
            });
        }
    }

    /// The person wants another key: the desktop asks again.
    pub fn change_shortcut(self: &Arc<Self>, app: &AppHandle, on_key: OnKey) {
        Saved::update(app, |saved| saved.shortcut_slot += 1);
        let running = self.state.lock().is_ok_and(|state| state.shortcut_running);
        if running {
            self.restart.notify_one();
        } else {
            self.connect(app, on_key, true);
        }
    }

    /// Types `text` where the cursor is, by pasting it.
    pub fn paste(&self, text: String) -> Result<(), String> {
        let jobs = self
            .jobs
            .lock()
            .ok()
            .and_then(|jobs| jobs.clone())
            .ok_or_else(|| "Allow typing in Settings, Dictation, so Loudio can type for you.".to_string())?;
        let (reply, done) = oneshot::channel();
        jobs.send(Paste { text, reply })
            .map_err(|_| "Typing stopped. Try again.".to_string())?;
        done.blocking_recv()
            .map_err(|_| "Typing stopped. Try again.".to_string())?
    }
}

/// Words for a person, not a D-Bus error.
fn describe(error: ashpd::Error) -> String {
    match error {
        ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled) => {
            "Access was not given. Press Allow access and choose Allow.".into()
        }
        ashpd::Error::PortalNotFound(_) | ashpd::Error::RequiresVersion(..) => {
            "This desktop cannot do that: its portal is missing or too old.".into()
        }
        other => format!("{other}"),
    }
}

/// Portals tell apps apart by an id, which an app outside a sandbox has to give.
async fn register(app_id: &'static str) {
    static REGISTERED: OnceCell<()> = OnceCell::const_new();
    REGISTERED
        .get_or_init(|| async {
            if let Ok(id) = AppID::try_from(app_id) {
                if let Err(error) = ashpd::register_host_app(id).await {
                    eprintln!("Could not register Loudio with the desktop portals: {error}");
                }
            }
        })
        .await;
}

/// How the person reads a key: "<Control><Alt>d" and "Press d" come out as
/// "Ctrl+Alt+D" and "D".
fn written(trigger: &str) -> String {
    trigger
        .trim_start_matches("Press ")
        .replace('<', "")
        .replace('>', "+")
        .split('+')
        .filter(|key| !key.is_empty())
        .map(|key| match key {
            "Control" => "Ctrl".to_string(),
            key => key[..1].to_uppercase() + &key[1..],
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn trigger_of(shortcuts: &[Shortcut], id: &str) -> Option<String> {
    shortcuts
        .iter()
        .find(|shortcut| shortcut.id() == id)
        .map(|shortcut| written(shortcut.trigger_description()))
        .filter(|trigger| !trigger.is_empty())
}

/// Binds the shortcut and passes on each press and release until it ends.
async fn watch_shortcut(link: &Arc<Link>, app: &AppHandle, on_key: OnKey) -> Result<(), String> {
    register(APP_ID).await;
    let id = Saved::load(app).shortcut_id();
    let portal = GlobalShortcuts::new().await.map_err(describe)?;
    let session = portal.create_session(Default::default()).await.map_err(describe)?;

    // Listening starts before binding, so no press is missed.
    let mut pressed = Box::pin(portal.receive_activated().await.map_err(describe)?);
    let mut released = Box::pin(portal.receive_deactivated().await.map_err(describe)?);
    let mut changed = Box::pin(portal.receive_shortcuts_changed().await.map_err(describe)?);

    let wanted = NewShortcut::new(id.as_str(), "Hold to dictate").preferred_trigger(PREFERRED_TRIGGER);
    let bound = portal
        .bind_shortcuts(&session, &[wanted], None, Default::default())
        .await
        .map_err(describe)?
        .response()
        .map_err(describe)?;
    let trigger = trigger_of(bound.shortcuts(), &id).ok_or("No shortcut was chosen.")?;
    Saved::update(app, |saved| saved.shortcut_bound = true);
    super::bar::set_key(&trigger);
    link.change(|state| state.shortcut = Some(trigger));

    loop {
        tokio::select! {
            Some(event) = pressed.next() => {
                if event.shortcut_id() == id {
                    on_key(Input::KeyDown);
                }
            }
            Some(event) = released.next() => {
                if event.shortcut_id() == id {
                    on_key(Input::KeyUp);
                }
            }
            Some(event) = changed.next() => {
                if let Some(trigger) = trigger_of(event.shortcuts(), &id) {
                    super::bar::set_key(&trigger);
                    link.change(|state| state.shortcut = Some(trigger));
                }
            }
            _ = link.restart.notified() => {
                let _ = session.close().await;
                link.change(|state| state.shortcut = None);
                return Ok(());
            }
            else => break,
        }
    }
    Err("The shortcut stopped working. Press Allow access to set it again.".into())
}

/// Starts the remote input and answers each paste until the session ends.
async fn serve_typing(link: &Arc<Link>, app: &AppHandle) -> Result<(), String> {
    register(APP_ID).await;
    let remote = Arc::new(RemoteDesktop::new().await.map_err(describe)?);
    let clipboard = Arc::new(Clipboard::new().await.map_err(describe)?);
    let session = Arc::new(remote.create_session(Default::default()).await.map_err(describe)?);

    // The clipboard has to be asked for before the session starts.
    clipboard
        .request(&session, Default::default())
        .await
        .map_err(describe)?;
    let saved = Saved::load(app);
    remote
        .select_devices(
            &session,
            SelectDevicesOptions::default()
                .set_devices(DeviceType::KEYBOARD)
                .set_persist_mode(PersistMode::ExplicitlyRevoked)
                .set_restore_token(saved.remote_token.as_deref()),
        )
        .await
        .map_err(describe)?;
    let started = match remote.start(&session, None, Default::default()).await {
        Ok(request) => request.response(),
        Err(error) => Err(error),
    };
    let started = match started {
        Ok(started) => started,
        Err(error) => {
            // A refused token is no use again.
            Saved::update(app, |saved| saved.remote_token = None);
            return Err(describe(error));
        }
    };
    Saved::update(app, |saved| {
        saved.remote_token = started.restore_token().map(str::to_string);
    });
    if !started.devices().contains(DeviceType::KEYBOARD) {
        return Err("Typing was not allowed.".into());
    }
    if !started.is_clipboard_enabled() {
        return Err("This desktop does not let Loudio paste for you.".into());
    }

    // Whatever the focused app asks for while pasting is answered from here. The
    // listening starts before anything is put on the clipboard, so no request
    // is missed.
    let text = Arc::new(Mutex::new(String::new()));
    let (listening, ready) = oneshot::channel();
    {
        let (clipboard, session, text) = (clipboard.clone(), session.clone(), text.clone());
        tauri::async_runtime::spawn(async move {
            let transfers = match clipboard.receive_selection_transfer::<RemoteDesktop>().await {
                Ok(transfers) => transfers,
                Err(error) => {
                    let _ = listening.send(Err(describe(error)));
                    return;
                }
            };
            let mut transfers = Box::pin(transfers);
            let _ = listening.send(Ok(()));
            while let Some((_, _, serial)) = transfers.next().await {
                let bytes = text.lock().map(|text| text.clone().into_bytes()).unwrap_or_default();
                let written = match clipboard.selection_write(&session, serial).await {
                    Ok(fd) => write_all(fd.into(), bytes).await,
                    Err(_) => false,
                };
                let _ = clipboard.selection_write_done(&session, serial, written).await;
            }
        });
    }
    ready.await.map_err(|_| "Typing could not start.".to_string())??;

    let (jobs, mut pasted) = mpsc::unbounded_channel::<Paste>();
    if let Ok(mut slot) = link.jobs.lock() {
        *slot = Some(jobs);
    }
    link.change(|state| state.typing = true);

    while let Some(job) = pasted.recv().await {
        let outcome = timeout(
            Duration::from_secs(10),
            type_paste(&remote, &clipboard, &session, &text, job.text),
        )
        .await
        .unwrap_or_else(|_| Err("Typing took too long.".into()));
        let failed = outcome.is_err();
        let _ = job.reply.send(outcome);
        if failed {
            return Err("Typing stopped working. Press Allow access to set it up again.".into());
        }
    }
    Ok(())
}

async fn write_all(fd: std::os::fd::OwnedFd, bytes: Vec<u8>) -> bool {
    tauri::async_runtime::spawn_blocking(move || std::fs::File::from(fd).write_all(&bytes).is_ok())
        .await
        .unwrap_or(false)
}

/// Puts `text` on the clipboard and presses Ctrl+V.
async fn type_paste(
    remote: &RemoteDesktop,
    clipboard: &Clipboard,
    session: &Session<RemoteDesktop>,
    held: &Mutex<String>,
    text: String,
) -> Result<(), String> {
    if let Ok(mut held) = held.lock() {
        *held = text;
    }
    clipboard
        .set_selection(session, SetSelectionOptions::default().set_mime_types(TEXT_TYPES))
        .await
        .map_err(|error| describe(error.into()))?;
    sleep(Duration::from_millis(80)).await;

    for (key, state) in [
        (KEY_LEFTCTRL, KeyState::Pressed),
        (KEY_V, KeyState::Pressed),
        (KEY_V, KeyState::Released),
        (KEY_LEFTCTRL, KeyState::Released),
    ] {
        remote
            .notify_keyboard_keycode(session, key, state, Default::default())
            .await
            .map_err(describe)?;
        sleep(Duration::from_millis(15)).await;
    }
    Ok(())
}

/// What the one dictation notice should say, or `None` to take it away. One
/// task sends them in order, so a late "listening" cannot cover a result.
static NOTICES: OnceLock<mpsc::UnboundedSender<Option<String>>> = OnceLock::new();

/// Loudio's notice on the desktop, in place of the Bar: GNOME lets no app keep a
/// window above the others, but it does show a notice. The same notice is
/// updated as dictation goes from listening to typing, and removed when done.
pub fn show(message: Option<String>) {
    let notices = NOTICES.get_or_init(|| {
        let (sender, mut received) = mpsc::unbounded_channel::<Option<String>>();
        tauri::async_runtime::spawn(async move {
            register(APP_ID).await;
            let Ok(proxy) = NotificationProxy::new().await else {
                return;
            };
            while let Some(message) = received.recv().await {
                let result = match message {
                    Some(message) => {
                        proxy
                            .add_notification(
                                NOTICE_ID,
                                Notification::new("Loudio").body(message.as_str()),
                            )
                            .await
                    }
                    None => proxy.remove_notification(NOTICE_ID).await,
                };
                if let Err(error) = result {
                    eprintln!("Could not update the dictation notice: {error}");
                }
            }
        });
        sender
    });
    let _ = notices.send(message);
}

#[cfg(test)]
mod tests {
    use super::written;

    #[test]
    fn keys_are_written_the_way_they_are_read() {
        assert_eq!(written("<Control><Alt>space"), "Ctrl+Alt+Space");
        assert_eq!(written("<Control><Shift>d"), "Ctrl+Shift+D");
        assert_eq!(written("Press WakeUp"), "WakeUp");
        assert_eq!(written("Ctrl+Alt+Space"), "Ctrl+Alt+Space");
    }
}
