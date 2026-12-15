//! Windows: the held key, and the keys pressed to type into the focused app.
//!
//! The dictation key is kept from the other apps while it is held, so talking
//! and clicking or pressing Alt+Tab to change apps work together: with Ctrl seen
//! as down, a click would select, the wheel would zoom, and Alt+Tab would stay
//! open. Pressed together with another key it is given back, so that shortcuts
//! made with it still work.

use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, AtomicU16, AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Result};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM},
    Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
    System::{
        StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS},
        Threading::{
            GetCurrentProcess, GetCurrentThread, OpenProcess, OpenProcessToken, SetThreadPriority,
            PROCESS_QUERY_LIMITED_INFORMATION, THREAD_PRIORITY_TIME_CRITICAL,
        },
    },
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{
            CallNextHookEx, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
            GetWindowThreadProcessId, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK,
            KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_UP, MSG, WH_KEYBOARD_LL, WM_TIMER,
        },
    },
};

use super::{machine::Input, HoldKey};

/// Marks the keys Loudio presses itself, so its own listener leaves them alone.
const OURS: usize = 0x4C4F_5544;
/// Windows drops a listener that was slow to answer, without a word. A busy
/// computer makes one slow, and transcribing makes the computer busy.
const LISTEN_AGAIN_MS: u32 = 60_000;
/// The Ctrl that Windows adds by itself before AltGr.
const ALT_GR_SCAN: u32 = 0x21D;

/// The key being watched, changed live from Settings.
static HOLD_KEY: AtomicU8 = AtomicU8::new(HoldKey::RightControl as u8);
static SECOND_KEY: AtomicU8 = AtomicU8::new(NO_KEY);
const NO_KEY: u8 = u8::MAX;
static ENABLED: AtomicBool = AtomicBool::new(false);
/// The dictation key that is down, or 0. Windows cannot be asked: it was not
/// told about the key.
static HELD: AtomicU16 = AtomicU16::new(0);

/// Windows never sees fn: the keyboard keeps it to itself.
fn real(key: HoldKey) -> HoldKey {
    if key == HoldKey::Fn {
        HoldKey::RightControl
    } else {
        key
    }
}

pub fn set_hold_key(key: HoldKey) {
    HOLD_KEY.store(real(key) as u8, Ordering::SeqCst);
}

/// The second key, if any; the same key as the first counts as none.
pub fn set_second_key(key: Option<HoldKey>) {
    let value = key.map(real).filter(|&key| key != hold_key()).map_or(NO_KEY, |key| key as u8);
    SECOND_KEY.store(value, Ordering::SeqCst);
}

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
}

fn key_from(value: u8) -> HoldKey {
    [HoldKey::RightOption, HoldKey::RightCommand]
        .into_iter()
        .find(|&key| key as u8 == value)
        .unwrap_or(HoldKey::RightControl)
}

pub fn hold_key() -> HoldKey {
    key_from(HOLD_KEY.load(Ordering::SeqCst))
}

pub fn second_key() -> Option<HoldKey> {
    match SECOND_KEY.load(Ordering::SeqCst) {
        NO_KEY => None,
        value => Some(key_from(value)),
    }
}

/// The keys as the Bar names them: "right Ctrl" or "right Ctrl or right Alt".
pub fn keys_label() -> String {
    match second_key() {
        Some(second) => format!("{} or {}", hold_key().label(), second.label()),
        None => hold_key().label().to_string(),
    }
}

fn code(key: HoldKey) -> VIRTUAL_KEY {
    match key {
        HoldKey::RightOption => VK_RMENU,
        HoldKey::RightCommand => VK_RWIN,
        HoldKey::Fn | HoldKey::RightControl => VK_RCONTROL,
    }
}

/// Windows has no switch for an app to see the keys or type; only the
/// microphone can be off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub input_monitoring: bool,
    pub accessibility: bool,
}

pub fn access() -> Access {
    Access { input_monitoring: true, accessibility: true }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Microphone {
    Denied,
    Allowed,
}

/// Settings > Privacy & security > Microphone: its switch for everything, and
/// the one for desktop apps.
pub fn microphone() -> Microphone {
    const CONSENT: &str =
        r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    let denied = |path: &str| {
        windows_registry::CURRENT_USER
            .open(path)
            .and_then(|key| key.get_string("Value"))
            .is_ok_and(|value| value == "Deny")
    };
    if denied(CONSENT) || denied(&format!(r"{CONSENT}\NonPackaged")) {
        Microphone::Denied
    } else {
        Microphone::Allowed
    }
}

pub fn request_access() {
    if microphone() == Microphone::Denied {
        open_privacy_settings();
    }
}

pub fn open_privacy_settings() {
    let _ = std::process::Command::new("explorer").arg("ms-settings:privacy-microphone").spawn();
}

pub fn open_keyboard_settings() {}

pub fn fn_key_conflict() -> bool {
    false
}

/// Whether the dictation key is still held, as far as Loudio can tell. Over a
/// locked screen or an administrator's window its release is never reported.
pub fn key_is_down() -> bool {
    if HELD.load(Ordering::SeqCst) == 0 {
        return false;
    }
    if screen_is_locked() || front_is_out_of_reach() {
        HELD.store(0, Ordering::SeqCst);
        return false;
    }
    true
}

/// A locked screen, or Windows asking for an administrator's yes.
fn screen_is_locked() -> bool {
    // SAFETY: the desktop is closed again as soon as it was opened.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(_) => true,
        }
    }
}

/// Whether the app in front runs as administrator while Loudio does not:
/// Windows then passes no keys between them.
fn front_is_out_of_reach() -> bool {
    // SAFETY: plain queries; the process is closed after use.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        if pid == 0 || pid == std::process::id() || is_elevated(GetCurrentProcess()) {
            return false;
        }
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let elevated = is_elevated(process);
        let _ = CloseHandle(process);
        elevated
    }
}

/// # Safety
/// `process` must be an open process.
unsafe fn is_elevated(process: HANDLE) -> bool {
    let mut token = HANDLE::default();
    // An administrator's program does not let others look.
    if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_err() {
        return true;
    }
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    let read = GetTokenInformation(
        token,
        TokenElevation,
        Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
        std::mem::size_of::<TOKEN_ELEVATION>() as u32,
        &mut size,
    );
    let _ = CloseHandle(token);
    read.is_ok() && elevation.TokenIsElevated != 0
}

/// One key going down or up, as Windows reports it.
#[derive(Debug, Clone, Copy)]
struct Key {
    code: VIRTUAL_KEY,
    scan: u32,
    extended: bool,
    is_down: bool,
}

/// What to do about a key.
#[derive(Debug, Default, PartialEq)]
struct Answer {
    input: Option<Input>,
    /// No other app gets it.
    keep: bool,
    /// The dictation key is given back, and this key pressed after it.
    give_back: Option<VIRTUAL_KEY>,
}

/// What the listener remembers about the dictation key.
#[derive(Debug, Default)]
struct Hold {
    /// 0 when none is held.
    held: u16,
    /// The other apps were told it is down after all.
    is_given_back: bool,
}

impl Hold {
    /// `is_switching`: Alt or the Windows key is down, so the key changes apps
    /// or windows.
    fn answer(&mut self, key: Key, watched: &[VIRTUAL_KEY], is_enabled: bool, is_switching: bool) -> Answer {
        let kept = Answer { keep: true, ..Answer::default() };
        let passed = Answer::default();

        if key.code == VK_LCONTROL && key.scan == ALT_GR_SCAN {
            let ours = watched.contains(&VK_RMENU)
                && (is_enabled || self.held == VK_RMENU.0)
                && !self.is_given_back;
            return if ours { kept } else { passed };
        }
        if self.held != 0 && key.code.0 == self.held {
            if key.is_down {
                // It repeats while held.
                return Answer { keep: !self.is_given_back, ..Answer::default() };
            }
            let answer = Answer { input: Some(Input::KeyUp), keep: !self.is_given_back, give_back: None };
            *self = Self::default();
            return answer;
        }
        if !key.is_down {
            return passed;
        }
        if self.held == 0 && is_enabled && watched.contains(&key.code) {
            *self = Self { held: key.code.0, is_given_back: false };
            return Answer { input: Some(Input::KeyDown), ..kept };
        }
        if is_switching || is_quiet(key.code) {
            return passed;
        }
        if key.code == VK_ESCAPE {
            return Answer { input: Some(Input::Escape), ..passed };
        }
        if self.held != 0 && !self.is_given_back {
            self.is_given_back = true;
            return Answer {
                input: Some(Input::OtherKey),
                keep: true,
                give_back: Some(VIRTUAL_KEY(self.held)),
            };
        }
        Answer { input: Some(Input::OtherKey), ..passed }
    }
}

/// Keys that write nothing and start no shortcut alone: they do not cancel a
/// dictation. Print Screen is here so the screen can be captured while talking.
fn is_quiet(code: VIRTUAL_KEY) -> bool {
    matches!(
        code,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU
            | VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL | VK_SNAPSHOT
    )
        // Volume, media and the like.
        || (VK_BROWSER_BACK.0..=VK_LAUNCH_APP2.0).contains(&code.0)
}

struct Listener {
    on_input: Box<dyn Fn(Input, Instant)>,
    /// Keys to press, from a thread of their own: pressing one here would call
    /// the listener from inside itself.
    give_back: mpsc::Sender<(VIRTUAL_KEY, Key)>,
    hold: Hold,
}

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

fn is_down(code: VIRTUAL_KEY) -> bool {
    // SAFETY: a plain query.
    (unsafe { GetAsyncKeyState(i32::from(code.0)) } as u16) & 0x8000 != 0
}

/// Called by Windows for every key, before any app has it. Only the kind of key
/// is passed on (the dictation key, Escape, or "something else"), never which
/// letter was typed.
unsafe extern "system" fn on_key(code: i32, kind: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: Windows passes this struct with every key.
        let event = &*(data.0 as *const KBDLLHOOKSTRUCT);
        if event.dwExtraInfo != OURS && heard(event) {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, kind, data)
}

/// Whether the key is kept from the other apps.
fn heard(event: &KBDLLHOOKSTRUCT) -> bool {
    let at = Instant::now();
    let key = Key {
        code: VIRTUAL_KEY(event.vkCode as u16),
        scan: event.scanCode,
        extended: event.flags.contains(LLKHF_EXTENDED),
        is_down: !event.flags.contains(LLKHF_UP),
    };
    let first = code(hold_key());
    let watched = [first, second_key().map_or(first, code)];
    let is_switching = [VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].into_iter().any(is_down);
    LISTENER.with(|listener| {
        let Ok(mut listener) = listener.try_borrow_mut() else {
            return false;
        };
        let Some(listener) = listener.as_mut() else {
            return false;
        };
        // Forgotten meanwhile: its release was not reported.
        if listener.hold.held != 0 && HELD.load(Ordering::SeqCst) == 0 {
            listener.hold = Hold::default();
        }
        let answer = listener.hold.answer(key, &watched, ENABLED.load(Ordering::SeqCst), is_switching);
        HELD.store(listener.hold.held, Ordering::SeqCst);
        if let Some(held) = answer.give_back {
            let _ = listener.give_back.send((held, key));
        }
        if let Some(input) = answer.input {
            (listener.on_input)(input, at);
        }
        answer.keep
    })
}

fn listen() -> Result<HHOOK> {
    // SAFETY: `on_key` lives as long as the program.
    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) }
        .map_err(|error| anyhow!("Windows did not let Loudio watch the key ({error})."))
}

/// Starts watching the key on its own thread, which lives as long as the app.
pub fn start_listener(on_input: impl Fn(Input, Instant) + Send + 'static) -> Result<()> {
    let (ready, started) = mpsc::channel();
    let (give_back, given_back) = mpsc::channel::<(VIRTUAL_KEY, Key)>();

    thread::spawn(move || {
        for (held, key) in given_back {
            press(&[(held, true, true), (key.code, key.extended, true)]);
        }
    });
    thread::spawn(move || {
        // SAFETY: this thread's own priority. Every key waits for the answer.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        }
        LISTENER.with(|listener| {
            *listener.borrow_mut() =
                Some(Listener { on_input: Box::new(on_input), give_back, hold: Hold::default() });
        });
        let mut hook = match listen() {
            Ok(hook) => hook,
            Err(error) => {
                let _ = ready.send(Err(error));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        // SAFETY: a plain message loop, which is what calls `on_key`.
        unsafe {
            SetTimer(None, 0, LISTEN_AGAIN_MS, None);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_TIMER && HELD.load(Ordering::SeqCst) == 0 {
                    // The new one first, so that no key falls between them.
                    if let Ok(again) = listen() {
                        let _ = UnhookWindowsHookEx(hook);
                        hook = again;
                    }
                }
                DispatchMessageW(&message);
            }
        }
    });

    started.recv().map_err(|_| anyhow!("The key could not be watched."))?
}

/// Why nothing can be typed now, if so.
pub fn typing_blocked() -> Option<&'static str> {
    front_is_out_of_reach().then_some(
        "Windows lets no app type into one that runs as administrator. The text is on the clipboard.",
    )
}

pub fn press_copy() -> Result<()> {
    let_go_of_modifiers();
    press_with(VK_CONTROL, VK_C, false)
}

/// Takes away `erase` characters before the cursor, then pastes.
pub fn press_paste(erase: usize) -> Result<()> {
    let_go_of_modifiers();
    for _ in 0..erase {
        sent(press(&[(VK_BACK, false, true), (VK_BACK, false, false)]))?;
    }
    if pastes_with_insert() {
        press_with(VK_SHIFT, VK_INSERT, true)
    } else {
        press_with(VK_CONTROL, VK_V, false)
    }
}

/// What the menu's Undo, Cut, Copy and the rest press, in Loudio's own window.
pub fn press_shortcut(key: char) -> Result<()> {
    press_with(VK_CONTROL, VIRTUAL_KEY(key as u16), false)
}

/// Terminals where Ctrl+V types a character of its own: Git Bash and PuTTY.
fn pastes_with_insert() -> bool {
    let mut name = [0_u16; 64];
    // SAFETY: `name` is a buffer of the length passed with it.
    let length = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    matches!(name.as_str(), "mintty" | "PuTTY" | "KiTTY")
}

/// With Alt or Shift still down the paste would be another shortcut. Waits for
/// the person to let go, then lets go for them.
fn let_go_of_modifiers() {
    const MODIFIERS: [(VIRTUAL_KEY, bool); 8] = [
        (VK_LSHIFT, false),
        (VK_RSHIFT, false),
        (VK_LCONTROL, false),
        (VK_RCONTROL, true),
        (VK_LMENU, false),
        (VK_RMENU, true),
        (VK_LWIN, true),
        (VK_RWIN, true),
    ];
    let started = Instant::now();
    loop {
        let down: Vec<_> = MODIFIERS.into_iter().filter(|&(code, _)| is_down(code)).collect();
        if down.is_empty() {
            return;
        }
        if started.elapsed() > Duration::from_millis(800) {
            let up: Vec<_> = down.into_iter().map(|(code, extended)| (code, extended, false)).collect();
            press(&up);
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn press_with(modifier: VIRTUAL_KEY, key: VIRTUAL_KEY, is_extended: bool) -> Result<()> {
    sent(press(&[
        (modifier, false, true),
        (key, is_extended, true),
        (key, is_extended, false),
        (modifier, false, false),
    ]))
}

fn sent(all: bool) -> Result<()> {
    all.then_some(()).ok_or_else(|| anyhow!("Windows did not take the key presses"))
}

/// Presses keys in one go: each with whether it is an extended key, and whether
/// it goes down. Whether Windows took them all.
fn press(keys: &[(VIRTUAL_KEY, bool, bool)]) -> bool {
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&(code, is_extended, goes_down)| {
            let mut flags = KEYBD_EVENT_FLAGS(0);
            if is_extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            if !goes_down {
                flags |= KEYEVENTF_KEYUP;
            }
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: code,
                        // SAFETY: a plain lookup.
                        wScan: unsafe { MapVirtualKeyW(u32::from(code.0), MAPVK_VK_TO_VSC) } as u16,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: OURS,
                    },
                },
            }
        })
        .collect();
    // SAFETY: whole INPUT structs, with their size.
    (unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) }) as usize == inputs.len()
}

/// The window in front, as a number; 0 when there is none.
pub fn window_in_front() -> isize {
    // SAFETY: a plain query.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Whether a window is one of Loudio's own.
pub fn is_own_window(window: isize) -> bool {
    let mut pid = 0;
    // SAFETY: a plain query; a window that is gone gives 0.
    unsafe { GetWindowThreadProcessId(HWND(window as *mut _), Some(&mut pid)) };
    pid == std::process::id()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATCHED: [VIRTUAL_KEY; 2] = [VK_RCONTROL, VK_RMENU];

    fn key(code: VIRTUAL_KEY, is_down: bool) -> Key {
        Key { code, scan: 0, extended: false, is_down }
    }

    fn tell(hold: &mut Hold, code: VIRTUAL_KEY, is_down: bool) -> Answer {
        hold.answer(key(code, is_down), &WATCHED, true, false)
    }

    #[test]
    fn the_key_is_kept_from_other_apps_while_held() {
        let mut hold = Hold::default();
        let down = tell(&mut hold, VK_RCONTROL, true);
        assert_eq!(down, Answer { input: Some(Input::KeyDown), keep: true, give_back: None });
        // It repeats.
        assert_eq!(tell(&mut hold, VK_RCONTROL, true), Answer { input: None, keep: true, give_back: None });
        let up = tell(&mut hold, VK_RCONTROL, false);
        assert_eq!(up, Answer { input: Some(Input::KeyUp), keep: true, give_back: None });
        assert_eq!(hold.held, 0);
    }

    #[test]
    fn changing_apps_while_talking_does_not_cancel() {
        let mut hold = Hold::default();
        tell(&mut hold, VK_RCONTROL, true);
        assert_eq!(tell(&mut hold, VK_LMENU, true), Answer::default());
        assert_eq!(hold.answer(key(VK_TAB, true), &WATCHED, true, true), Answer::default());
        assert_eq!(hold.answer(key(VK_ESCAPE, true), &WATCHED, true, true), Answer::default());
        assert_eq!(tell(&mut hold, VK_SNAPSHOT, true), Answer::default());
        assert_eq!(tell(&mut hold, VK_VOLUME_UP, true), Answer::default());
        assert_eq!(tell(&mut hold, VK_RCONTROL, false).input, Some(Input::KeyUp));
    }

    #[test]
    fn a_shortcut_made_with_the_key_still_works() {
        let mut hold = Hold::default();
        tell(&mut hold, VK_RCONTROL, true);
        let letter = tell(&mut hold, VK_C, true);
        assert_eq!(
            letter,
            Answer { input: Some(Input::OtherKey), keep: true, give_back: Some(VK_RCONTROL) }
        );
        // From here on the apps see both, and the release.
        assert!(!tell(&mut hold, VK_C, false).keep);
        assert_eq!(tell(&mut hold, VK_V, true), Answer { input: Some(Input::OtherKey), ..Answer::default() });
        assert!(!tell(&mut hold, VK_RCONTROL, true).keep);
        assert!(!tell(&mut hold, VK_RCONTROL, false).keep);
    }

    #[test]
    fn escape_cancels_and_still_reaches_the_app() {
        let mut hold = Hold::default();
        tell(&mut hold, VK_RCONTROL, true);
        assert_eq!(tell(&mut hold, VK_ESCAPE, true), Answer { input: Some(Input::Escape), ..Answer::default() });
    }

    #[test]
    fn the_ctrl_that_comes_with_alt_gr_goes_with_it() {
        let added = |is_down| Key { code: VK_LCONTROL, scan: ALT_GR_SCAN, extended: false, is_down };
        let mut hold = Hold::default();
        assert!(hold.answer(added(true), &WATCHED, true, false).keep);
        assert!(tell(&mut hold, VK_RMENU, true).keep);
        assert!(hold.answer(added(false), &WATCHED, true, false).keep);
        assert!(tell(&mut hold, VK_RMENU, false).keep);
        // Not when right Alt is not a dictation key.
        assert!(!hold.answer(added(true), &[VK_RCONTROL], true, false).keep);
    }

    #[test]
    fn nothing_is_kept_while_dictation_is_off() {
        let mut hold = Hold::default();
        assert_eq!(hold.answer(key(VK_RCONTROL, true), &WATCHED, false, false), Answer::default());
        // Switched off while held: the release is kept like the press was.
        tell(&mut hold, VK_RCONTROL, true);
        assert!(hold.answer(key(VK_RCONTROL, false), &WATCHED, false, false).keep);
    }

    #[test]
    fn fn_stands_for_right_ctrl() {
        assert_eq!(real(HoldKey::Fn), HoldKey::RightControl);
        assert_eq!(code(HoldKey::RightOption), VK_RMENU);
        for key in [HoldKey::RightOption, HoldKey::RightCommand, HoldKey::RightControl] {
            assert_eq!(key_from(key as u8), key);
        }
    }
}
