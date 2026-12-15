//! What each key means while Loudio listens for its shortcuts. Pure, and shared
//! by macOS and Windows; only they know how to keep a key from other apps.
//!
//! The rule that keeps no key stuck: other apps are told that a key came up
//! only if they were told that it went down.

use super::{
    machine::Input,
    shortcut::{Key, Shortcut},
};

/// One key going down or up.
#[derive(Debug, Default, Clone, Copy)]
pub struct Press {
    /// `None` for a key that no shortcut can have.
    pub key: Option<Key>,
    pub is_down: bool,
    pub is_escape: bool,
    /// It writes nothing and starts nothing alone, so it cancels no dictation.
    pub is_quiet: bool,
    /// Alt or the Windows key is down with it: it changes apps or windows.
    pub is_switching: bool,
}

/// What to do about a key.
#[derive(Debug, Default, PartialEq)]
pub struct Answer {
    pub input: Option<Input>,
    /// No other app gets it.
    pub keep: bool,
    /// The shortcut's other keys, which the apps had already seen go down: they
    /// come up for them now, so talking and clicking work together.
    pub let_go: Vec<Key>,
    /// Keys the apps did not see go down, but that belong to the shortcut just
    /// pressed. They go down for them first, then this key.
    pub give_back: Vec<Key>,
}

/// What the listener remembers.
#[derive(Debug, Default)]
pub struct Hold {
    held: Option<Shortcut>,
    /// Keys that are down while the other apps think they are up.
    hidden: Vec<Key>,
}

impl Hold {
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn is_hidden(&self, key: Key) -> bool {
        self.hidden.contains(&key)
    }

    /// The shortcut that pressing `key` now completes. `is_down` says which keys
    /// the system knows to be down.
    pub fn completed_by(
        &self,
        key: Key,
        shortcuts: &[Shortcut],
        is_down: impl Fn(Key) -> bool,
    ) -> Option<Shortcut> {
        if self.is_held() {
            return None;
        }
        let is_down = |key: Key| self.is_hidden(key) || is_down(key);
        let is_complete = |shortcut: &Shortcut| {
            shortcut.has(key) && shortcut.keys().all(|other| other == key || is_down(other))
        };
        // With D as the key, Ctrl+D is still the app's own shortcut. AltGr comes
        // with a Ctrl of its own, and F keys can need fn.
        let is_another = |shortcut: &Shortcut| {
            shortcut.main().is_some()
                && Key::modifiers().any(|other| {
                    other != Key::FN
                        && !shortcut.has(other)
                        && !(other == Key::CONTROL_LEFT && shortcut.has(Key::ALT_RIGHT))
                        && is_down(other)
                })
        };
        shortcuts
            .iter()
            .copied()
            .filter(|shortcut| is_complete(shortcut) && !is_another(shortcut))
            .max_by_key(|shortcut| shortcut.keys().count())
    }

    pub fn answer(
        &mut self,
        press: Press,
        shortcuts: &[Shortcut],
        is_enabled: bool,
        is_down: impl Fn(Key) -> bool,
    ) -> Answer {
        if !press.is_down {
            return press.key.map_or_else(Answer::default, |key| self.release(key));
        }
        if let Some(key) = press.key {
            if self.is_hidden(key) {
                // It repeats while held.
                return Answer { keep: true, ..Answer::default() };
            }
            // One that is down already repeats; it was not pressed now.
            if is_enabled && !is_down(key) {
                if let Some(shortcut) = self.completed_by(key, shortcuts, &is_down) {
                    return self.start(key, shortcut);
                }
            }
        }
        if press.is_switching || press.is_quiet {
            return Answer::default();
        }
        if press.is_escape {
            return Answer { input: Some(Input::Escape), ..Answer::default() };
        }
        let give_back: Vec<Key> =
            self.hidden.iter().copied().filter(|key| key.is_modifier()).collect();
        self.hidden.retain(|key| !key.is_modifier());
        Answer { input: Some(Input::OtherKey), give_back, ..Answer::default() }
    }

    fn start(&mut self, key: Key, shortcut: Shortcut) -> Answer {
        let let_go =
            shortcut.keys().filter(|&other| other != key && !self.is_hidden(other)).collect();
        for key in shortcut.keys() {
            self.hide(key);
        }
        self.held = Some(shortcut);
        Answer { input: Some(Input::KeyDown), keep: true, let_go, ..Answer::default() }
    }

    fn release(&mut self, key: Key) -> Answer {
        let ends = self.held.is_some_and(|shortcut| shortcut.has(key));
        if ends {
            self.held = None;
        }
        Answer { input: ends.then_some(Input::KeyUp), keep: self.show(key), ..Answer::default() }
    }

    fn hide(&mut self, key: Key) {
        if !self.is_hidden(key) {
            self.hidden.push(key);
        }
    }

    /// Whether it was hidden.
    fn show(&mut self, key: Key) -> bool {
        let before = self.hidden.len();
        self.hidden.retain(|&other| other != key);
        self.hidden.len() < before
    }

    /// A key pressed in the window for choosing a shortcut: it only goes there.
    /// What the window is told, and whether the key is kept from everything else.
    /// `is_seen_down`: the other apps know it to be down already.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn capture(&mut self, key: Key, is_down: bool, is_seen_down: bool) -> (bool, bool) {
        self.held = None;
        if !is_down {
            return (true, self.show(key));
        }
        // Held since before the window opened, and repeating: it was not pressed
        // for it, and the apps must still hear it come up.
        if is_seen_down && !self.is_hidden(key) {
            return (false, true);
        }
        self.hide(key);
        (true, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A keyboard, and the keys the other apps know to be down.
    #[derive(Default)]
    struct Desk {
        hold: Hold,
        down: Vec<Key>,
        is_off: bool,
    }

    fn key(code: &str) -> Key {
        Key::from_code(code).unwrap()
    }

    impl Desk {
        fn press(&mut self, code: &str, is_down: bool, shortcuts: &[&str]) -> Answer {
            let shortcuts: Vec<_> =
                shortcuts.iter().filter_map(|one| Shortcut::from_setting(one)).collect();
            let pressed = Key::from_code(code);
            let press = Press {
                key: pressed,
                is_down,
                is_escape: code == "Escape",
                is_quiet: pressed.is_some_and(Key::is_modifier),
                is_switching: self.down.contains(&key("AltLeft")),
            };
            let down = self.down.clone();
            let answer = self.hold.answer(press, &shortcuts, !self.is_off, |key| down.contains(&key));
            self.down.retain(|key| !answer.let_go.contains(key));
            self.down.extend(&answer.give_back);
            if let (Some(pressed), false) = (pressed, answer.keep) {
                self.down.retain(|&other| other != pressed);
                if is_down {
                    self.down.push(pressed);
                }
            }
            answer
        }
    }

    #[test]
    fn a_key_held_since_before_choosing_is_not_left_stuck() {
        let mut hold = Hold::default();
        // It repeats in the window: nothing new, and nobody else needs it.
        assert_eq!(hold.capture(key("ControlLeft"), true, true), (false, true));
        // Its release must reach the apps.
        assert_eq!(hold.capture(key("ControlLeft"), false, true), (true, false));
    }

    const ONE: &[&str] = &["ControlRight", "AltRight"];
    const TWO: &[&str] = &["ControlLeft+Space", "ControlLeft+ShiftLeft"];

    #[test]
    fn one_key_is_kept_from_other_apps_while_held() {
        let mut desk = Desk::default();
        let down = desk.press("ControlRight", true, ONE);
        assert_eq!((down.input, down.keep), (Some(Input::KeyDown), true));
        // It repeats.
        let again = desk.press("ControlRight", true, ONE);
        assert_eq!((again.input, again.keep), (None, true));
        let up = desk.press("ControlRight", false, ONE);
        assert_eq!((up.input, up.keep), (Some(Input::KeyUp), true));
        assert!(!desk.hold.is_held());
    }

    #[test]
    fn two_keys_start_once_both_are_down() {
        for (first, second) in
            [("ControlLeft", "Space"), ("ControlLeft", "ShiftLeft"), ("ShiftLeft", "ControlLeft")]
        {
            let mut desk = Desk::default();
            let one = desk.press(first, true, TWO);
            assert_eq!((one.input, one.keep), (None, false), "{first}");
            let two = desk.press(second, true, TWO);
            assert_eq!((two.input, two.keep), (Some(Input::KeyDown), true));
            // The apps no longer see the first key either.
            assert_eq!(two.let_go, [key(first)]);
            assert!(desk.down.is_empty());
            // Letting go of either ends it, and neither release reaches an app.
            let up = desk.press(first, false, TWO);
            assert_eq!((up.input, up.keep), (Some(Input::KeyUp), true));
            let last = desk.press(second, false, TWO);
            assert_eq!((last.input, last.keep), (None, true));
        }
    }

    #[test]
    fn the_second_key_alone_is_typed() {
        let mut desk = Desk::default();
        assert_eq!(desk.press("Space", true, TWO).input, Some(Input::OtherKey));
        assert!(!desk.press("Space", false, TWO).keep);
    }

    #[test]
    fn the_second_key_can_be_pressed_again_with_the_first_still_held() {
        let mut desk = Desk::default();
        desk.press("ControlLeft", true, TWO);
        desk.press("Space", true, TWO);
        desk.press("Space", false, TWO);
        assert_eq!(desk.press("Space", true, TWO).input, Some(Input::KeyDown));
    }

    #[test]
    fn a_letter_as_the_key_leaves_the_shortcuts_made_with_it() {
        let letter: &[&str] = &["KeyD"];
        let mut desk = Desk::default();
        assert_eq!(desk.press("KeyD", true, letter).input, Some(Input::KeyDown));
        desk.press("KeyD", false, letter);
        for modifier in ["ControlLeft", "ShiftRight"] {
            desk.press(modifier, true, letter);
            let answer = desk.press("KeyD", true, letter);
            assert_eq!((answer.input, answer.keep), (Some(Input::OtherKey), false));
            desk.press("KeyD", false, letter);
            desk.press(modifier, false, letter);
        }
    }

    #[test]
    fn changing_apps_while_talking_does_not_cancel() {
        let mut desk = Desk::default();
        desk.press("ControlRight", true, ONE);
        assert_eq!(desk.press("AltLeft", true, ONE), Answer::default());
        assert_eq!(desk.press("Tab", true, ONE), Answer::default());
        assert_eq!(desk.press("AltLeft", false, ONE), Answer::default());
        assert_eq!(desk.press("ControlRight", false, ONE).input, Some(Input::KeyUp));
    }

    #[test]
    fn a_shortcut_made_with_the_key_still_works() {
        let mut desk = Desk::default();
        desk.press("ControlRight", true, ONE);
        let letter = desk.press("KeyC", true, ONE);
        assert_eq!(letter.input, Some(Input::OtherKey));
        assert_eq!(letter.give_back, [key("ControlRight")]);
        // From here on the apps see both, and the release.
        assert!(!desk.press("KeyC", false, ONE).keep);
        assert_eq!(desk.press("KeyV", true, ONE).give_back, []);
        let again = desk.press("ControlRight", true, ONE);
        assert_eq!((again.input, again.keep), (None, false));
        assert!(!desk.press("ControlRight", false, ONE).keep);
        // And then it dictates again.
        assert_eq!(desk.press("ControlRight", true, ONE).input, Some(Input::KeyDown));
    }

    #[test]
    fn a_longer_shortcut_of_the_app_gets_every_modifier() {
        let mut desk = Desk::default();
        desk.press("ControlLeft", true, TWO);
        desk.press("ShiftLeft", true, TWO);
        let letter = desk.press("KeyT", true, TWO);
        assert_eq!(letter.give_back.len(), 2);
        assert_eq!(desk.down.len(), 3);
        for code in ["KeyT", "ShiftLeft", "ControlLeft"] {
            assert!(!desk.press(code, false, TWO).keep, "{code}");
        }
        assert!(desk.down.is_empty());
    }

    #[test]
    fn escape_cancels_and_still_reaches_the_app() {
        let mut desk = Desk::default();
        desk.press("ControlRight", true, ONE);
        let escape = desk.press("Escape", true, ONE);
        assert_eq!((escape.input, escape.keep), (Some(Input::Escape), false));
    }

    #[test]
    fn nothing_is_kept_while_dictation_is_off() {
        let mut desk = Desk { is_off: true, ..Desk::default() };
        assert_eq!(desk.press("ControlRight", true, ONE), Answer::default());
        desk.press("ControlRight", false, ONE);
        // Switched off while held: the release is kept like the press was.
        desk.is_off = false;
        desk.press("ControlRight", true, ONE);
        desk.is_off = true;
        assert!(desk.press("ControlRight", false, ONE).keep);
    }

    #[test]
    fn choosing_a_shortcut_starts_nothing_and_leaves_no_key_stuck() {
        let mut desk = Desk::default();
        // Down before the window opened: its release goes to the apps.
        desk.press("ControlLeft", true, ONE);
        assert!(!desk.hold.capture(key("ControlLeft"), false, true).1);
        assert!(desk.hold.capture(key("AltRight"), true, false).1);
        // The window closes before the key comes up.
        let up = desk.press("AltRight", false, ONE);
        assert_eq!((up.input, up.keep), (None, true));
    }
}
