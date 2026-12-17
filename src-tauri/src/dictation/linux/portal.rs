//! What Linux lets an app do from the background, through the desktop's portals.
//!
//! Wayland has no way for an app to read a key or type into another app on its
//! own, so both are asked for: a global shortcut, which tells when it is pressed
//! and when it is let go, and remote input, which types a paste into whatever has
//! the focus. The desktop asks the person once and remembers the answer.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

use ashpd::{
    desktop::{
        clipboard::Clipboard,
        global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut},
        notification::{Notification, NotificationProxy},
        remote_desktop::{DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions},
        PersistMode, ResponseError, Session,
    },
    AppID,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio::{
    sync::{mpsc, oneshot, watch, Notify, OnceCell},
    time::{sleep, timeout},
};

use super::{super::machine::Input, clipboard::Loan};

const APP_ID: &str = "io.github.sudsarkar13.loudio";
/// A suggestion, written as the shortcuts specification has it; the desktop
/// lets the person pick another. One key that few apps use and the desktop does
/// not.
const PREFERRED_TRIGGER: &str = "Insert";
/// A held key is told of again sooner than this; later, it was pressed anew.
const REPEATS_WITHIN: Duration = Duration::from_millis(1000);
/// Setting up typing again takes a moment; longer means the desktop is asking.
const RECONNECTS_WITHIN: Duration = Duration::from_secs(5);
const NOTICE_ID: &str = "loudio-dictation";

/// Linux key codes.
const KEY_BACKSPACE: i32 = 14;
const KEY_LEFTCTRL: i32 = 29;
const KEY_LEFTSHIFT: i32 = 42;
const KEY_V: i32 = 47;
const KEY_INSERT: i32 = 110;

pub type OnKey = Arc<dyn Fn(Input) + Send + Sync>;

/// What the person has already allowed, kept so the next start asks nothing.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    shortcut_bound: bool,
    /// The desktop asks for the key only when it is given a shortcut it has not
    /// seen, so choosing a different key means binding under a new name.
    shortcut_slot: u32,
    /// The same for the second key.
    second_slot: u32,
    /// Whether there is a second key.
    second_key: bool,
    /// What was pressed in Loudio's window, for the desktop to suggest.
    trigger: Option<String>,
    second_trigger: Option<String>,
    /// The desktop hands out a new one each time the remote input is started.
    remote_token: Option<String>,
}

impl Saved {
    fn shortcut_id(&self) -> String {
        format!("dictate-hold-{}", self.shortcut_slot + 1)
    }

    fn second_id(&self) -> Option<String> {
        self.second_key.then(|| format!("dictate-second-{}", self.second_slot + 1))
    }
}

/// Which of the two keys to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    First,
    Second,
}

static SAVED_LOCK: Mutex<()> = Mutex::new(());

impl Saved {
    /// The keys of `other`, and nothing else of it.
    fn take_keys(&mut self, other: Self) {
        self.shortcut_slot = other.shortcut_slot;
        self.second_slot = other.second_slot;
        self.second_key = other.second_key;
        self.trigger = other.trigger;
        self.second_trigger = other.second_trigger;
    }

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
    /// How the keys are written, once the desktop has bound them.
    shortcut: Option<String>,
    second: Option<String>,
    shortcut_running: bool,
    /// Loudio may type, even if the desktop ended the connection for now.
    typing: bool,
    typing_running: bool,
    problem: Option<String>,
}

pub struct Snapshot {
    pub shortcut: Option<String>,
    pub second: Option<String>,
    pub typing: bool,
    pub problem: Option<String>,
}

struct Paste {
    text: String,
    /// Terminals have their own keys for pasting, and people change them, but
    /// seldom Shift+Insert.
    terminal: bool,
    /// Characters before the cursor to take away first.
    erase: usize,
    reply: oneshot::Sender<Result<(), String>>,
}

#[derive(Default)]
pub struct Link {
    state: Mutex<State>,
    /// Told when the person wants to choose another key.
    restart: Notify,
    /// The keys before that, to go back to if none is chosen.
    before: Mutex<Option<Saved>>,
    jobs: Mutex<Option<mpsc::UnboundedSender<Paste>>>,
}

impl Link {
    pub fn snapshot(&self) -> Snapshot {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Snapshot {
            shortcut: state.shortcut.clone(),
            second: state.second.clone(),
            typing: state.typing,
            problem: state.problem.clone(),
        }
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }

    /// Starts what is not running. Without `ask`, only what was allowed before
    /// is started; `ask` is the person pressing Allow access. The key comes
    /// first, and typing once it is there: the desktop asks again for what was
    /// taken away, and its dialogs would open on top of each other.
    pub fn connect(self: &Arc<Self>, app: &AppHandle, on_key: OnKey, ask: bool) {
        let saved = Saved::load(app);
        let has_key = self.state.lock().is_ok_and(|state| state.shortcut.is_some());
        if has_key || !(ask || saved.shortcut_bound) {
            self.start_typing(app, ask);
            return;
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());

        if !state.shortcut_running {
            state.shortcut_running = true;
            state.problem = None;
            let (link, app, on_key) = (Arc::clone(self), app.clone(), on_key.clone());
            tauri::async_runtime::spawn(async move {
                let mut then_typing = Some(ask);
                // Ok means the person asked for another key: bind again.
                let ended = loop {
                    let watched = watch_shortcut(&link, &app, on_key.clone(), then_typing).await;
                    then_typing = None;
                    if let Err(problem) = watched {
                        let before = link.before.lock().ok().and_then(|mut before| before.take());
                        if let Some(before) = before {
                            Saved::update(&app, |saved| saved.take_keys(before));
                            continue;
                        }
                        break Err::<(), String>(problem);
                    }
                };
                link.change(|state| {
                    state.shortcut_running = false;
                    state.shortcut = None;
                    state.second = None;
                    if let Err(problem) = ended {
                        state.problem = Some(problem);
                    }
                });
            });
        }
    }

    fn start_typing(self: &Arc<Self>, app: &AppHandle, ask: bool) {
        let allowed = Saved::load(app).remote_token.is_some();
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.typing_running && (ask || allowed) {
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
                    if let Err(problem) = ended {
                        state.typing = false;
                        state.problem = Some(problem);
                    }
                });
            });
        }
    }

    /// The person wants another key: the desktop asks again.
    pub fn change_key(
        self: &Arc<Self>,
        app: &AppHandle,
        on_key: OnKey,
        which: Which,
        trigger: Option<String>,
    ) {
        if let Ok(mut before) = self.before.lock() {
            let saved = Saved::load(app);
            *before = saved.shortcut_bound.then_some(saved);
        }
        Saved::update(app, |saved| match which {
            Which::First => {
                saved.shortcut_slot += 1;
                saved.trigger = trigger;
            }
            Which::Second => {
                saved.second_slot += 1;
                saved.second_key = true;
                saved.second_trigger = trigger;
            }
        });
        self.bind_again(app, on_key);
    }

    /// Back to one key.
    pub fn remove_second_key(self: &Arc<Self>, app: &AppHandle, on_key: OnKey) {
        Saved::update(app, |saved| saved.second_key = false);
        self.bind_again(app, on_key);
    }

    fn bind_again(self: &Arc<Self>, app: &AppHandle, on_key: OnKey) {
        let running = self.state.lock().is_ok_and(|state| state.shortcut_running);
        if running {
            self.restart.notify_one();
        } else {
            self.connect(app, on_key, true);
        }
    }

    fn jobs(&self) -> Option<mpsc::UnboundedSender<Paste>> {
        self.jobs.lock().ok().and_then(|jobs| jobs.clone())
    }

    /// Sets up typing again if the desktop ended it, as GNOME does whenever the
    /// screen is locked. Not before there is something to type: it is refused
    /// while locked, and the person may have ended it on purpose.
    fn reconnect(self: &Arc<Self>, app: &AppHandle) -> Option<mpsc::UnboundedSender<Paste>> {
        self.start_typing(app, false);
        let started = Instant::now();
        while started.elapsed() < RECONNECTS_WITHIN {
            let running = self.state.lock().is_ok_and(|state| state.typing_running);
            let jobs = self.jobs();
            if jobs.is_some() || !running {
                return jobs;
            }
            thread::sleep(Duration::from_millis(50));
        }
        None
    }

    /// Types `text` where the cursor is, by pasting it.
    pub fn paste(self: &Arc<Self>, app: &AppHandle, text: String, terminal: bool, erase: usize) -> Result<(), String> {
        let jobs = self
            .jobs()
            .or_else(|| self.reconnect(app))
            .ok_or_else(|| "Allow typing in Settings, General, so Loudio can type for you.".to_string())?;
        let (reply, done) = oneshot::channel();
        jobs.send(Paste { text, terminal, erase, reply })
            .map_err(|_| "Typing stopped. Try again.".to_string())?;
        done.blocking_recv()
            .map_err(|_| "Typing stopped. Try again.".to_string())?
    }
}

/// Words for a person, not a D-Bus error.
fn describe(error: ashpd::Error) -> String {
    match error {
        ashpd::Error::Response(ResponseError::Cancelled) => {
            "Access was not given. Press Allow access to be asked again.".into()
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
/// "Ctrl+Alt+D" and "D". Some laptops, Lenovo's among them, send fn as WakeUp.
fn written(trigger: &str) -> String {
    trigger
        .trim_start_matches("Press ")
        .replace('<', "")
        .replace('>', "+")
        .split('+')
        .filter(|key| !key.is_empty())
        .map(|key| match key {
            "Control" => "Ctrl".to_string(),
            "WakeUp" | "XF86WakeUp" | "Fn" | "XF86Fn" => "fn".to_string(),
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

/// Both keys as the Bar's hint writes them.
fn either(first: &str, second: Option<&str>) -> String {
    second.map_or_else(|| first.to_string(), |second| format!("{first} or {second}"))
}

/// Binds the keys and passes on each press and release until it ends.
/// `then_typing` sets up typing once the keys are bound, asking for it or not.
async fn watch_shortcut(
    link: &Arc<Link>,
    app: &AppHandle,
    on_key: OnKey,
    then_typing: Option<bool>,
) -> Result<(), String> {
    register(APP_ID).await;
    let saved = Saved::load(app);
    let (id, second_id) = (saved.shortcut_id(), saved.second_id());
    let portal = GlobalShortcuts::new().await.map_err(describe)?;
    let session = portal.create_session(Default::default()).await.map_err(describe)?;

    // Listening starts before binding, so no press is missed.
    let mut pressed = Box::pin(portal.receive_activated().await.map_err(describe)?);
    let mut released = Box::pin(portal.receive_deactivated().await.map_err(describe)?);
    let mut changed = Box::pin(portal.receive_shortcuts_changed().await.map_err(describe)?);

    let mut wanted =
        vec![NewShortcut::new(id.as_str(), "Key to hold")
            .preferred_trigger(saved.trigger.as_deref().unwrap_or(PREFERRED_TRIGGER))];
    wanted.extend(second_id.as_deref().map(|id| {
        NewShortcut::new(id, "Second key").preferred_trigger(saved.second_trigger.as_deref())
    }));
    let bound = portal
        .bind_shortcuts(&session, &wanted, None, Default::default())
        .await
        .map_err(describe)?
        .response()
        .map_err(|error| {
            // Said no: not asked again at every start, only after Allow access.
            if matches!(error, ashpd::Error::Response(ResponseError::Cancelled)) {
                Saved::update(app, |saved| saved.shortcut_bound = false);
            }
            describe(error)
        })?;
    let first = trigger_of(bound.shortcuts(), &id).ok_or("No key was chosen.")?;
    let second = second_id.as_ref().and_then(|id| trigger_of(bound.shortcuts(), id));
    // The desktop's dialog was closed without a second key.
    Saved::update(app, |saved| {
        saved.shortcut_bound = true;
        saved.second_key = second.is_some();
    });
    if let Ok(mut before) = link.before.lock() {
        *before = None;
    }
    let tell = |first: String, second: Option<String>| {
        super::bar::set_key(&either(&first, second.as_deref()));
        link.change(|state| (state.shortcut, state.second) = (Some(first), second));
    };
    tell(first, second);
    if let Some(ask) = then_typing {
        link.start_typing(app, ask);
    }

    let is_ours = |other: &str| other == id || Some(other) == second_id.as_deref();
    // A key that is held repeats, and the desktop tells of each as a new press:
    // a second tap held a little long would end hands-free as it began.
    let mut held: HashMap<String, Instant> = HashMap::new();
    loop {
        tokio::select! {
            Some(event) = pressed.next() => {
                let key = event.shortcut_id();
                if is_ours(key) {
                    let before = held.insert(key.to_string(), Instant::now());
                    if before.is_none_or(|before| before.elapsed() > REPEATS_WITHIN) {
                        on_key(Input::KeyDown);
                    }
                }
            }
            Some(event) = released.next() => {
                let key = event.shortcut_id();
                if is_ours(key) {
                    held.remove(key);
                    on_key(Input::KeyUp);
                }
            }
            Some(event) = changed.next() => {
                if let Some(first) = trigger_of(event.shortcuts(), &id) {
                    let second = second_id.as_ref().and_then(|id| trigger_of(event.shortcuts(), id));
                    tell(first, second);
                }
            }
            _ = link.restart.notified() => {
                let _ = session.close().await;
                link.change(|state| (state.shortcut, state.second) = (None, None));
                return Ok(());
            }
            else => break,
        }
    }
    Err("The key stopped working. Press Allow access to set it again.".into())
}

/// Starts the remote input and answers each paste. `Ok` means the desktop ended
/// the session; what the person allowed still stands.
async fn serve_typing(link: &Arc<Link>, app: &AppHandle) -> Result<(), String> {
    register(APP_ID).await;
    let remote = RemoteDesktop::new().await.map_err(describe)?;
    let session = Arc::new(remote.create_session(Default::default()).await.map_err(describe)?);

    // The clipboard has to be asked for before the session starts.
    Clipboard::new()
        .await
        .map_err(describe)?
        .request(&session, Default::default())
        .await
        .map_err(describe)?;
    let mut closed = Box::pin(session.receive_closed().await.map_err(describe)?);
    let loan = Loan::open(Arc::clone(&session)).await.map_err(describe)?;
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
            // Refused by the person, the token is no use again. Refused by the
            // desktop, as on the lock screen, it is.
            if matches!(error, ashpd::Error::Response(ResponseError::Cancelled)) {
                Saved::update(app, |saved| saved.remote_token = None);
            }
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

    let (jobs, mut pasted) = mpsc::unbounded_channel::<Paste>();
    if let Ok(mut slot) = link.jobs.lock() {
        *slot = Some(jobs);
    }
    link.change(|state| state.typing = true);

    // What was on the clipboard before a paste, until it is given back.
    let mut owed = None;
    loop {
        let job = match owed.take() {
            None => tokio::select! {
                biased;
                _ = closed.next() => return Ok(()),
                job = pasted.recv() => job,
            },
            Some((mut asked, old, terminal)) => tokio::select! {
                biased;
                _ = closed.next() => return Ok(()),
                job = pasted.recv() => {
                    // Pasted over: the first dictation is not what to give back.
                    owed = Some((asked, old, terminal));
                    job
                }
                () = loan.give_back(&mut asked, &old, terminal) => continue,
            },
        };
        let Some(job) = job else {
            return Ok(());
        };
        let old = match owed.take() {
            Some((_, old, _)) if loan.is_ours() => old,
            _ => loan.contents().await,
        };
        let typing = type_paste(&remote, &loan, &session, job.text, job.terminal, job.erase);
        let outcome = timeout(Duration::from_secs(10), typing)
            .await
            .unwrap_or_else(|_| Err("Typing took too long.".into()));
        let failed = outcome.is_err();
        let _ = job.reply.send(outcome.map(|asked| owed = Some((asked, old, job.terminal))));
        if failed {
            return Err("Typing stopped working. Press Allow access to set it up again.".into());
        }
    }
}

/// Puts `text` on the clipboard and presses the keys that paste it. Returns the
/// count of requests for it from that moment on.
async fn type_paste(
    remote: &RemoteDesktop,
    loan: &Loan,
    session: &Session<RemoteDesktop>,
    text: String,
    terminal: bool,
    erase: usize,
) -> Result<watch::Receiver<u64>, String> {
    loan.put_text(text).await.map_err(describe)?;
    // Clipboard managers read a new copy at once; they are done by the time the
    // key is pressed, so what is asked for after it is the paste.
    sleep(Duration::from_millis(80)).await;

    let asked = loan.mark();
    let (hold, press) = if terminal { (KEY_LEFTSHIFT, KEY_INSERT) } else { (KEY_LEFTCTRL, KEY_V) };
    let mut keys = [(KEY_BACKSPACE, KeyState::Pressed), (KEY_BACKSPACE, KeyState::Released)].repeat(erase);
    keys.extend([
        (hold, KeyState::Pressed),
        (press, KeyState::Pressed),
        (press, KeyState::Released),
        (hold, KeyState::Released),
    ]);
    for (key, state) in keys {
        remote
            .notify_keyboard_keycode(session, key, state, Default::default())
            .await
            .map_err(describe)?;
        sleep(Duration::from_millis(15)).await;
    }
    Ok(asked)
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
    use super::{either, written, Saved};

    #[test]
    fn keys_are_written_the_way_they_are_read() {
        assert_eq!(written("<Control><Alt>space"), "Ctrl+Alt+Space");
        assert_eq!(written("<Control><Shift>d"), "Ctrl+Shift+D");
        assert_eq!(written("Press WakeUp"), "fn");
        assert_eq!(written("Press Fn"), "fn");
        assert_eq!(written("Ctrl+Alt+Space"), "Ctrl+Alt+Space");
        assert_eq!(either("fn", None), "fn");
        assert_eq!(either("fn", Some("F9")), "fn or F9");
    }

    #[test]
    fn a_key_saved_by_an_older_version_is_kept() {
        let saved: Saved = serde_json::from_str(r#"{"shortcutBound":true,"shortcutSlot":2}"#).unwrap();
        assert_eq!(saved.shortcut_id(), "dictate-hold-3");
        assert_eq!(saved.second_id(), None);
    }

    #[test]
    fn going_back_to_the_old_keys_keeps_the_typing_permission() {
        let before = Saved { shortcut_slot: 2, ..Saved::default() };
        let mut saved = Saved {
            shortcut_slot: 2,
            second_slot: 1,
            second_key: true,
            remote_token: Some("new".into()),
            ..Saved::default()
        };
        assert_eq!(saved.second_id().as_deref(), Some("dictate-second-2"));
        saved.take_keys(before);
        assert_eq!(saved.second_id(), None);
        assert_eq!(saved.remote_token.as_deref(), Some("new"));
    }
}
