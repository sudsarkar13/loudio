//! The keys held to dictate: any one key, or up to three together.
//!
//! Every system tells of keys in its own way. Here each key has one name, the
//! one web pages use (`KeyboardEvent.code`), which is also what is saved.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;

/// The most keys in one shortcut.
const MOST: usize = 3;

struct Def {
    /// As web pages name it, and as it is saved.
    code: &'static str,
    /// As it is printed, where all keyboards agree.
    label: &'static str,
    /// Windows' virtual key code; 0 if Windows does not tell of it.
    win: u16,
    /// macOS's virtual key code; `NO_MAC` if a Mac has none.
    mac: u16,
    /// As X and Wayland desktops name it.
    xkb: &'static str,
}

const NO_MAC: u16 = u16::MAX;

/// Windows' code for every key it has no name for. fn is one of them, told from
/// the others by its place on the keyboard.
const NAMELESS: u16 = 0xFF;
/// The place of fn, where a keyboard tells of it: "wake up", an extended key.
const FN_SCAN: u32 = 0x63;

const fn def(code: &'static str, label: &'static str, win: u16, mac: u16, xkb: &'static str) -> Def {
    Def { code, label, win, mac, xkb }
}

/// The modifiers come first, in the order a shortcut is written in. Escape,
/// Enter and Tab are left out: they cancel a dictation and work the window in
/// which a shortcut is chosen.
#[rustfmt::skip]
const KEYS: &[Def] = &[
    def("Fn", "fn", NAMELESS, 63, "XF86WakeUp"),
    def("ControlLeft", "", 0xA2, 59, "Control_L"),
    def("ControlRight", "", 0xA3, 62, "Control_R"),
    def("AltLeft", "", 0xA4, 58, "Alt_L"),
    def("AltRight", "", 0xA5, 61, "Alt_R"),
    def("ShiftLeft", "", 0xA0, 56, "Shift_L"),
    def("ShiftRight", "", 0xA1, 60, "Shift_R"),
    def("MetaLeft", "", 0x5B, 55, "Super_L"),
    def("MetaRight", "", 0x5C, 54, "Super_R"),

    def("KeyA", "A", 0x41, 0, "a"), def("KeyB", "B", 0x42, 11, "b"), def("KeyC", "C", 0x43, 8, "c"),
    def("KeyD", "D", 0x44, 2, "d"), def("KeyE", "E", 0x45, 14, "e"), def("KeyF", "F", 0x46, 3, "f"),
    def("KeyG", "G", 0x47, 5, "g"), def("KeyH", "H", 0x48, 4, "h"), def("KeyI", "I", 0x49, 34, "i"),
    def("KeyJ", "J", 0x4A, 38, "j"), def("KeyK", "K", 0x4B, 40, "k"), def("KeyL", "L", 0x4C, 37, "l"),
    def("KeyM", "M", 0x4D, 46, "m"), def("KeyN", "N", 0x4E, 45, "n"), def("KeyO", "O", 0x4F, 31, "o"),
    def("KeyP", "P", 0x50, 35, "p"), def("KeyQ", "Q", 0x51, 12, "q"), def("KeyR", "R", 0x52, 15, "r"),
    def("KeyS", "S", 0x53, 1, "s"), def("KeyT", "T", 0x54, 17, "t"), def("KeyU", "U", 0x55, 32, "u"),
    def("KeyV", "V", 0x56, 9, "v"), def("KeyW", "W", 0x57, 13, "w"), def("KeyX", "X", 0x58, 7, "x"),
    def("KeyY", "Y", 0x59, 16, "y"), def("KeyZ", "Z", 0x5A, 6, "z"),
    def("Digit0", "0", 0x30, 29, "0"), def("Digit1", "1", 0x31, 18, "1"), def("Digit2", "2", 0x32, 19, "2"),
    def("Digit3", "3", 0x33, 20, "3"), def("Digit4", "4", 0x34, 21, "4"), def("Digit5", "5", 0x35, 23, "5"),
    def("Digit6", "6", 0x36, 22, "6"), def("Digit7", "7", 0x37, 26, "7"), def("Digit8", "8", 0x38, 28, "8"),
    def("Digit9", "9", 0x39, 25, "9"),
    def("Minus", "-", 0xBD, 27, "minus"), def("Equal", "=", 0xBB, 24, "equal"),
    def("BracketLeft", "[", 0xDB, 33, "bracketleft"), def("BracketRight", "]", 0xDD, 30, "bracketright"),
    def("Backslash", "\\", 0xDC, 42, "backslash"), def("Semicolon", ";", 0xBA, 41, "semicolon"),
    def("Quote", "'", 0xDE, 39, "apostrophe"), def("Backquote", "`", 0xC0, 50, "grave"),
    def("Comma", ",", 0xBC, 43, "comma"), def("Period", ".", 0xBE, 47, "period"),
    def("Slash", "/", 0xBF, 44, "slash"), def("IntlBackslash", "<", 0xE2, 10, "less"),
    def("Space", "Space", 0x20, 49, "space"), def("Backspace", "Backspace", 0x08, 51, "BackSpace"),
    def("Delete", "Delete", 0x2E, 117, "Delete"), def("Home", "Home", 0x24, 115, "Home"),
    def("End", "End", 0x23, 119, "End"), def("PageUp", "Page Up", 0x21, 116, "Page_Up"),
    def("PageDown", "Page Down", 0x22, 121, "Page_Down"), def("ArrowLeft", "←", 0x25, 123, "Left"),
    def("ArrowUp", "↑", 0x26, 126, "Up"), def("ArrowRight", "→", 0x27, 124, "Right"),
    def("ArrowDown", "↓", 0x28, 125, "Down"),
    def("Numpad0", "keypad 0", 0x60, 82, "KP_0"), def("Numpad1", "keypad 1", 0x61, 83, "KP_1"),
    def("Numpad2", "keypad 2", 0x62, 84, "KP_2"), def("Numpad3", "keypad 3", 0x63, 85, "KP_3"),
    def("Numpad4", "keypad 4", 0x64, 86, "KP_4"), def("Numpad5", "keypad 5", 0x65, 87, "KP_5"),
    def("Numpad6", "keypad 6", 0x66, 88, "KP_6"), def("Numpad7", "keypad 7", 0x67, 89, "KP_7"),
    def("Numpad8", "keypad 8", 0x68, 91, "KP_8"), def("Numpad9", "keypad 9", 0x69, 92, "KP_9"),
    def("NumpadMultiply", "keypad *", 0x6A, 67, "KP_Multiply"), def("NumpadAdd", "keypad plus", 0x6B, 69, "KP_Add"),
    def("NumpadSubtract", "keypad -", 0x6D, 78, "KP_Subtract"), def("NumpadDecimal", "keypad .", 0x6E, 65, "KP_Decimal"),
    def("NumpadDivide", "keypad /", 0x6F, 75, "KP_Divide"),

    def("Insert", "Insert", 0x2D, 114, "Insert"), def("Pause", "Pause", 0x13, NO_MAC, "Pause"),
    def("ScrollLock", "Scroll Lock", 0x91, NO_MAC, "Scroll_Lock"), def("PrintScreen", "Print Screen", 0x2C, NO_MAC, "Print"),
    def("ContextMenu", "Menu", 0x5D, 110, "Menu"), def("CapsLock", "Caps Lock", 0x14, 57, "Caps_Lock"),
    def("NumLock", "Num Lock", 0x90, 71, "Num_Lock"),
    def("F1", "F1", 0x70, 122, "F1"), def("F2", "F2", 0x71, 120, "F2"), def("F3", "F3", 0x72, 99, "F3"),
    def("F4", "F4", 0x73, 118, "F4"), def("F5", "F5", 0x74, 96, "F5"), def("F6", "F6", 0x75, 97, "F6"),
    def("F7", "F7", 0x76, 98, "F7"), def("F8", "F8", 0x77, 100, "F8"), def("F9", "F9", 0x78, 101, "F9"),
    def("F10", "F10", 0x79, 109, "F10"), def("F11", "F11", 0x7A, 103, "F11"), def("F12", "F12", 0x7B, 111, "F12"),
    def("F13", "F13", 0x7C, 105, "F13"), def("F14", "F14", 0x7D, 107, "F14"), def("F15", "F15", 0x7E, 113, "F15"),
    def("F16", "F16", 0x7F, 106, "F16"), def("F17", "F17", 0x80, 64, "F17"), def("F18", "F18", 0x81, 79, "F18"),
    def("F19", "F19", 0x82, 80, "F19"), def("F20", "F20", 0x83, 90, "F20"), def("F21", "F21", 0x84, NO_MAC, "F21"),
    def("F22", "F22", 0x85, NO_MAC, "F22"), def("F23", "F23", 0x86, NO_MAC, "F23"), def("F24", "F24", 0x87, NO_MAC, "F24"),
    def("AudioVolumeMute", "Mute", 0xAD, NO_MAC, "XF86AudioMute"),
    def("AudioVolumeDown", "Volume down", 0xAE, NO_MAC, "XF86AudioLowerVolume"),
    def("AudioVolumeUp", "Volume up", 0xAF, NO_MAC, "XF86AudioRaiseVolume"),
    def("MediaTrackNext", "Next track", 0xB0, NO_MAC, "XF86AudioNext"),
    def("MediaTrackPrevious", "Previous track", 0xB1, NO_MAC, "XF86AudioPrev"),
    def("MediaStop", "Stop", 0xB2, NO_MAC, "XF86AudioStop"),
    def("MediaPlayPause", "Play", 0xB3, NO_MAC, "XF86AudioPlay"),
    def("LaunchMail", "Mail", 0xB4, NO_MAC, "XF86Mail"),
    def("MediaSelect", "Media", 0xB5, NO_MAC, "XF86AudioMedia"),
    def("LaunchApp1", "App 1", 0xB6, NO_MAC, "XF86Explorer"),
    def("LaunchApp2", "Calculator", 0xB7, NO_MAC, "XF86Calculator"),
    def("BrowserBack", "Browser back", 0xA6, NO_MAC, "XF86Back"),
    def("BrowserForward", "Browser forward", 0xA7, NO_MAC, "XF86Forward"),
    def("BrowserRefresh", "Browser refresh", 0xA8, NO_MAC, "XF86Reload"),
    def("BrowserStop", "Browser stop", 0xA9, NO_MAC, "XF86Stop"),
    def("BrowserSearch", "Search", 0xAA, NO_MAC, "XF86Search"),
    def("BrowserFavorites", "Favorites", 0xAB, NO_MAC, "XF86Favorites"),
    def("BrowserHome", "Browser home", 0xAC, NO_MAC, "XF86HomePage"),
];

/// How many of `KEYS` are modifiers.
const MODIFIERS: u8 = 9;

/// One key, as its place in `KEYS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(u8);

// Each system uses its own part.
#[allow(dead_code)]
impl Key {
    pub const FN: Self = Self(0);
    pub const CONTROL_LEFT: Self = Self(1);
    pub const CONTROL_RIGHT: Self = Self(2);
    pub const ALT_RIGHT: Self = Self(4);

    fn find(test: impl Fn(&Def) -> bool) -> Option<Self> {
        KEYS.iter().position(test).map(|at| Self(at as u8))
    }

    fn def(self) -> &'static Def {
        &KEYS[usize::from(self.0)]
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::find(|key| key.code == code)
    }

    pub fn from_windows(code: u16, scan: u32, is_extended: bool) -> Option<Self> {
        if code == NAMELESS && !(scan == FN_SCAN && is_extended) {
            return None;
        }
        Self::find(|key| key.win == code && code != 0)
    }

    pub fn from_mac(code: u16) -> Option<Self> {
        Self::find(|key| key.mac == code && code != NO_MAC)
    }

    pub fn code(self) -> &'static str {
        self.def().code
    }

    pub fn windows(self) -> u16 {
        self.def().win
    }

    pub fn mac(self) -> u16 {
        self.def().mac
    }

    pub fn modifiers() -> impl Iterator<Item = Self> {
        (0..MODIFIERS).map(Self)
    }

    /// A key that does nothing alone and is held with others.
    pub fn is_modifier(self) -> bool {
        self.0 < MODIFIERS
    }

    /// Whether this system tells apps of it at all.
    fn is_heard(self) -> bool {
        if cfg!(windows) {
            self.windows() != 0
        } else if cfg!(target_os = "macos") {
            self.mac() != NO_MAC
        } else {
            true
        }
    }

    /// As it is printed on this system's keyboards.
    pub fn label(self) -> &'static str {
        let [control, alt, meta] = if cfg!(target_os = "macos") {
            [["left ⌃ control", "right ⌃ control"], ["left ⌥ option", "right ⌥ option"], ["left ⌘ command", "right ⌘ command"]]
        } else if cfg!(windows) {
            [["left Ctrl", "right Ctrl"], ["left Alt", "right Alt"], ["left Windows key", "right Windows key"]]
        } else {
            [["left Ctrl", "right Ctrl"], ["left Alt", "right Alt"], ["left Super", "right Super"]]
        };
        match self.code() {
            "ControlLeft" => control[0],
            "ControlRight" => control[1],
            "AltLeft" => alt[0],
            "AltRight" => alt[1],
            "MetaLeft" => meta[0],
            "MetaRight" => meta[1],
            "ShiftLeft" => "left Shift",
            "ShiftRight" => "right Shift",
            _ => self.def().label,
        }
    }
}

/// Keys held together to dictate. Never empty, sorted, each key once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut([Option<Key>; MOST]);

// Each system uses its own part.
#[allow(dead_code)]
impl Shortcut {
    /// Until one is chosen. On Windows not fn: many keyboards do not tell of it.
    pub const DEFAULT: Self =
        Self([Some(if cfg!(windows) { Key::CONTROL_RIGHT } else { Key::FN }), None, None]);

    fn new(mut keys: Vec<Key>) -> Option<Self> {
        keys.sort_unstable();
        keys.dedup();
        if keys.is_empty() || keys.len() > MOST {
            return None;
        }
        let mut all = [None; MOST];
        for (place, key) in all.iter_mut().zip(keys) {
            *place = Some(key);
        }
        Some(Self(all))
    }

    /// From the saved setting: names joined by "+", or one of the four names
    /// older versions saved. `None` for "none" and anything unknown. On Windows
    /// the old "fn" is the default, right Ctrl; fn itself, once chosen, is "Fn".
    pub fn from_setting(value: &str) -> Option<Self> {
        let value = match value {
            "fn" if cfg!(windows) => "ControlRight",
            "fn" => "Fn",
            "rightOption" => "AltRight",
            "rightCommand" => "MetaRight",
            "rightControl" => "ControlRight",
            other => other,
        };
        Self::new(value.split('+').map(Key::from_code).collect::<Option<Vec<_>>>()?)
    }

    pub fn setting(self) -> String {
        self.keys().map(Key::code).collect::<Vec<_>>().join("+")
    }

    pub fn keys(self) -> impl Iterator<Item = Key> {
        self.0.into_iter().flatten()
    }

    pub fn has(self, key: Key) -> bool {
        self.0.contains(&Some(key))
    }

    /// The key that is not a modifier, if there is one.
    pub fn main(self) -> Option<Key> {
        self.keys().find(|key| !key.is_modifier())
    }

    fn is_within(self, other: Self) -> bool {
        self.keys().all(|key| other.has(key))
    }

    /// As the Bar and Settings write it: "left Ctrl + Space".
    pub fn label(self) -> String {
        self.keys().map(Key::label).collect::<Vec<_>>().join(" + ")
    }

    /// As the shortcuts specification of Linux desktops has it: "CTRL+ALT+d".
    /// A modifier alone goes by its own name.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn trigger(self) -> String {
        let last = self.main().or_else(|| self.keys().last());
        self.keys()
            .filter(|&key| Some(key) != last)
            .map(|key| match key.code() {
                "ControlLeft" | "ControlRight" => "CTRL",
                "AltLeft" | "AltRight" => "ALT",
                "ShiftLeft" | "ShiftRight" => "SHIFT",
                "MetaLeft" | "MetaRight" => "LOGO",
                _ => key.def().xkb,
            })
            .chain(last.map(|key| key.def().xkb))
            .collect::<Vec<_>>()
            .join("+")
    }

    /// Why it cannot be used, if so. `other` is the shortcut beside it.
    fn problem(self, other: Option<Self>) -> Option<String> {
        if self.keys().filter(|key| !key.is_modifier()).count() > 1 {
            return Some("Use one key, or one key together with Ctrl, Alt, Shift and the like.".into());
        }
        if cfg!(target_os = "macos") && self.keys().any(|key| key.code() == "CapsLock") {
            return Some("macOS does not tell when Caps Lock is let go, so it cannot be held.".into());
        }
        let other = other?;
        if self == other {
            return Some("This is your other shortcut already.".into());
        }
        // The shorter one would start before the longer one is complete.
        if other.is_within(self) {
            return Some(format!("{} already starts dictation by itself. Choose keys without it.", other.label()));
        }
        if self.is_within(other) {
            return Some(format!("Your other shortcut, {}, includes this. Choose another key.", other.label()));
        }
        None
    }

    /// What using it takes away, if anything.
    fn note(self) -> Option<String> {
        if cfg!(target_os = "linux") {
            return None;
        }
        let label = self.label();
        let is_alone = self.keys().count() == 1;
        match self.main() {
            Some(_) if !is_alone => {
                Some("While dictation is on, other apps no longer get this shortcut.".into())
            }
            Some(_) => Some(format!(
                "While dictation is on, {label} no longer does its usual job in any app."
            )),
            // macOS lets the other apps have it too.
            None if is_alone && cfg!(windows) && !self.has(Key::FN) => {
                Some(if self.keys().any(|key| key.code().starts_with("Meta")) {
                    format!("The {label} with another key still works, but alone it no longer opens Start.")
                } else {
                    format!("Using {label} with another key still works, but with a click it does not.")
                })
            }
            None => None,
        }
    }
}

/// The shortcuts being watched, changed live from Settings.
#[cfg(any(windows, target_os = "macos"))]
static WATCHED: Mutex<(Shortcut, Option<Shortcut>)> = Mutex::new((Shortcut::DEFAULT, None));

/// From the saved settings. The second one is left out if it is the first again.
#[cfg(any(windows, target_os = "macos"))]
pub fn watch(first: &str, second: &str) {
    let first = Shortcut::from_setting(first).unwrap_or(Shortcut::DEFAULT);
    let second = Shortcut::from_setting(second).filter(|&second| second != first);
    *WATCHED.lock().unwrap_or_else(|e| e.into_inner()) = (first, second);
}

/// The shortcut to hold, and another that does the same, if there is one.
#[cfg(any(windows, target_os = "macos"))]
pub fn watched() -> (Shortcut, Option<Shortcut>) {
    *WATCHED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The shortcuts as the Bar names them: "fn" or "fn or left Ctrl + Space".
#[cfg(any(windows, target_os = "macos"))]
pub fn watched_label() -> String {
    match watched() {
        (first, Some(second)) => format!("{} or {}", first.label(), second.label()),
        (first, None) => first.label(),
    }
}

/// How long keys go only to the window for choosing a shortcut, unless it asks
/// again: one that is gone without a word must not hold on to the keyboard.
const CAPTURE_FOR: Duration = Duration::from_secs(5);
static CAPTURE_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether a shortcut is being chosen: dictation waits meanwhile.
#[cfg_attr(not(desktop), allow(dead_code))]
pub fn is_capturing() -> bool {
    CAPTURE_UNTIL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|until| Instant::now() < until)
}

/// The window for choosing a shortcut is open, or closed.
#[tauri::command]
pub fn dictation_capture(is_open: bool) {
    *CAPTURE_UNTIL.lock().unwrap_or_else(|e| e.into_inner()) =
        is_open.then(|| Instant::now() + CAPTURE_FOR);
}

/// A key as a page shows it.
#[derive(Debug, Serialize)]
pub struct Printed {
    code: &'static str,
    label: &'static str,
}

impl From<Key> for Printed {
    fn from(key: Key) -> Self {
        Self { code: key.code(), label: key.label() }
    }
}

/// The keys of a saved shortcut; none for "none".
#[tauri::command]
pub fn dictation_shortcut_keys(setting: String) -> Vec<Printed> {
    Shortcut::from_setting(&setting)
        .map(|shortcut| shortcut.keys().map(Printed::from).collect())
        .unwrap_or_default()
}

/// What the window for choosing a shortcut shows.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    keys: Vec<Printed>,
    /// What to save; empty if it cannot be used.
    setting: String,
    problem: Option<String>,
    note: Option<String>,
}

/// Looks at the keys pressed in that window.
#[tauri::command]
pub fn dictation_check_shortcut(codes: Vec<String>, other: String) -> Checked {
    let mut known: Vec<Key> =
        codes.iter().filter_map(|code| Key::from_code(code)).filter(|key| key.is_heard()).collect();
    known.sort_unstable();
    let keys = known.iter().copied().map(Printed::from).collect();
    let refused = |problem: &str, keys| Checked {
        keys,
        setting: String::new(),
        problem: Some(problem.into()),
        note: None,
    };
    if known.len() < codes.len() {
        return refused("Loudio cannot use that key. Try another.", keys);
    }
    let Some(shortcut) = Shortcut::new(known) else {
        return refused("Use three keys at most.", keys);
    };
    let problem = shortcut.problem(Shortcut::from_setting(&other));
    Checked {
        keys,
        setting: if problem.is_none() { shortcut.setting() } else { String::new() },
        note: shortcut.note().filter(|_| problem.is_none()),
        problem,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(setting: &str) -> Shortcut {
        Shortcut::from_setting(setting).unwrap()
    }

    #[test]
    fn every_key_has_one_place() {
        for (at, key) in KEYS.iter().enumerate() {
            assert_eq!(Key::from_code(key.code), Some(Key(at as u8)));
            if key.win != 0 {
                assert_eq!(Key::from_windows(key.win, FN_SCAN, true), Some(Key(at as u8)), "{}", key.code);
            }
            if key.mac != NO_MAC {
                assert_eq!(Key::from_mac(key.mac), Some(Key(at as u8)), "{}", key.code);
            }
        }
        assert_eq!(Key::modifiers().count(), KEYS.iter().take_while(|key| key.code != "KeyA").count());
        assert_eq!(Key::from_code("Fn"), Some(Key::FN));
        assert_eq!(Key::from_code("ControlRight"), Some(Key::CONTROL_RIGHT));
        assert_eq!(Key::from_code("AltRight"), Some(Key::ALT_RIGHT));
    }

    #[test]
    fn keys_saved_by_older_versions_still_work() {
        assert_eq!(shortcut("fn"), Shortcut::DEFAULT);
        assert_eq!(shortcut("rightOption").setting(), "AltRight");
        assert_eq!(shortcut("rightCommand").setting(), "MetaRight");
        assert_eq!(shortcut("rightControl").setting(), "ControlRight");
        assert_eq!(Shortcut::from_setting("none"), None);
        assert_eq!(Shortcut::from_setting(""), None);
    }

    #[test]
    fn keys_are_written_in_one_order() {
        assert_eq!(shortcut("Space+ControlLeft").setting(), "ControlLeft+Space");
        assert_eq!(shortcut("ShiftLeft+ControlLeft"), shortcut("ControlLeft+ShiftLeft"));
        assert_eq!(shortcut("ShiftLeft+KeyD").label(), "left Shift + D");
    }

    #[test]
    fn any_one_key_can_be_chosen() {
        for key in ["AltLeft", "F9", "KeyD", "Space", "ShiftLeft", "ControlLeft"] {
            let checked = dictation_check_shortcut(vec![key.into()], "none".into());
            assert_eq!(checked.problem, None, "{key}");
            assert_eq!(checked.setting, key);
        }
    }

    #[test]
    fn what_cannot_work_is_refused_with_a_reason() {
        let check = |codes: &[&str], other: &str| {
            dictation_check_shortcut(codes.iter().map(|code| code.to_string()).collect(), other.into())
        };
        assert_eq!(check(&["ControlLeft", "ShiftLeft"], "fn").setting, "ControlLeft+ShiftLeft");
        for (codes, other) in [
            (&["KeyA", "KeyS"][..], "none"),
            (&["ControlLeft", "AltLeft", "ShiftLeft", "KeyA"], "none"),
            (&["Power"], "none"),
            (&["ControlRight"], "rightControl"),
            (&["ControlRight", "Space"], "rightControl"),
            (&["ControlRight"], "ControlRight+Space"),
        ] {
            let checked = check(codes, other);
            assert!(checked.problem.is_some(), "{codes:?}");
            assert!(checked.setting.is_empty());
        }
    }

    #[cfg(windows)]
    #[test]
    fn fn_can_be_chosen_on_windows() {
        let checked = dictation_check_shortcut(vec!["Fn".into()], "none".into());
        assert_eq!((checked.setting.as_str(), checked.problem), ("Fn", None));
        assert_eq!(shortcut("Fn").keys().collect::<Vec<_>>(), [Key::FN]);
        // Another key without a name is not fn.
        assert_eq!(Key::from_windows(NAMELESS, 0x64, true), None);
        assert_eq!(Key::from_windows(NAMELESS, FN_SCAN, false), None);
    }

    #[test]
    fn linux_desktops_get_the_keys_in_their_own_words() {
        assert_eq!(shortcut("ControlLeft+AltLeft+KeyD").trigger(), "CTRL+ALT+d");
        assert_eq!(shortcut("Insert").trigger(), "Insert");
        assert_eq!(shortcut("ControlRight").trigger(), "Control_R");
        assert_eq!(shortcut("ControlLeft+ShiftLeft").trigger(), "CTRL+Shift_L");
    }
}
