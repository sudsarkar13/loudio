//! Turns key presses into dictation actions.
//!
//! Pure on purpose: time is passed in, nothing is read from the system, so every
//! rule here is covered by a test and behaves the same on every platform.
//!
//! The gestures:
//! - Hold the key to record; release to finish.
//! - A hold shorter than [`TAP_MAX_MS`] is a tap and records nothing. Press again
//!   within [`DOUBLE_TAP_MS`] of that tap and recording locks (hands-free); press
//!   once more to finish.
//! - Escape cancels. Another key pressed during a hold cancels it, so shortcuts
//!   that include the dictation key are not recorded.

/// A hold shorter than this is a tap.
pub const TAP_MAX_MS: u64 = 250;
/// The second press of a double tap must come this soon after the first release.
pub const DOUBLE_TAP_MS: u64 = 450;
/// A recording is stopped by itself after this long.
pub const MAX_RECORDING_MS: u64 = 20 * 60 * 1000;

/// How long to wait for a dictation of this many samples to be written down. One
/// that takes longer is given up on, so one stuck job can never block every
/// later one. A slow computer needs about as long as was spoken, and a busy one
/// more.
#[cfg_attr(not(desktop), allow(dead_code))]
pub fn processing_limit_ms(samples: usize) -> u64 {
    const AT_LEAST_MS: u64 = 3 * 60 * 1000;
    const SAMPLES_PER_MS: u64 = 16;
    AT_LEAST_MS + 3 * samples as u64 / SAMPLES_PER_MS
}

/// What the Bar says when a dictation that was given up on arrives after all.
#[cfg_attr(not(desktop), allow(dead_code))]
pub const LATE: &str = "The long dictation is ready. Use Paste last dictation.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    KeyDown,
    KeyUp,
    Escape,
    /// Any other key. The machine never learns which one. Linux has no key
    /// hook of its own, so only macOS and Windows send it.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    OtherKey,
    /// The clock moving on; sent regularly while recording.
    Tick,
    /// The previous recording has been transcribed and delivered, or has failed.
    Finished,
    /// The system stopped reporting the key (a locked screen, a disabled tap), so
    /// whether it is still held is unknown.
    Reset,
    /// A click on the Bar: start hands-free, or finish a hands-free recording.
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancel {
    Tap,
    Escape,
    OtherKey,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Start { locked: bool },
    Stop,
    Cancel(Cancel),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Holding { since: u64 },
    Locked { since: u64 },
    Processing,
}

#[derive(Debug)]
pub struct Machine {
    state: State,
    last_tap_released_at: Option<u64>,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    pub fn new() -> Self {
        Self {
            state: State::Idle,
            last_tap_released_at: None,
        }
    }

    /// Recording because the key is held (not hands-free).
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn is_holding(&self) -> bool {
        matches!(self.state, State::Holding { .. })
    }

    #[cfg(test)]
    pub fn is_recording(&self) -> bool {
        matches!(self.state, State::Holding { .. } | State::Locked { .. })
    }

    /// Back to idle, for when dictation is switched off mid-gesture.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn handle(&mut self, input: Input, now: u64) -> Option<Action> {
        if input == Input::Reset {
            self.last_tap_released_at = None;
            return match self.state {
                State::Holding { .. } | State::Locked { .. } => {
                    self.state = State::Idle;
                    Some(Action::Cancel(Cancel::Reset))
                }
                // The result is already on its way; leave it be.
                State::Idle | State::Processing => None,
            };
        }

        match self.state {
            State::Idle => self.idle(input, now),
            State::Holding { since } => self.holding(input, now, since),
            State::Locked { since } => self.locked(input, now, since),
            State::Processing => {
                if input == Input::Finished {
                    self.state = State::Idle;
                }
                None
            }
        }
    }

    fn idle(&mut self, input: Input, now: u64) -> Option<Action> {
        match input {
            Input::KeyDown => {
                let is_double = self
                    .last_tap_released_at
                    .is_some_and(|released| now.saturating_sub(released) <= DOUBLE_TAP_MS);
                self.last_tap_released_at = None;
                if is_double {
                    self.state = State::Locked { since: now };
                    Some(Action::Start { locked: true })
                } else {
                    self.state = State::Holding { since: now };
                    Some(Action::Start { locked: false })
                }
            }
            Input::Toggle => {
                self.last_tap_released_at = None;
                self.state = State::Locked { since: now };
                Some(Action::Start { locked: true })
            }
            // Typing between two taps means they were not a double tap.
            Input::OtherKey | Input::Escape => {
                self.last_tap_released_at = None;
                None
            }
            _ => None,
        }
    }

    fn holding(&mut self, input: Input, now: u64, since: u64) -> Option<Action> {
        match input {
            Input::KeyUp => {
                if now.saturating_sub(since) < TAP_MAX_MS {
                    self.state = State::Idle;
                    self.last_tap_released_at = Some(now);
                    Some(Action::Cancel(Cancel::Tap))
                } else {
                    self.state = State::Processing;
                    Some(Action::Stop)
                }
            }
            Input::Escape => {
                self.state = State::Idle;
                Some(Action::Cancel(Cancel::Escape))
            }
            Input::OtherKey => {
                self.state = State::Idle;
                Some(Action::Cancel(Cancel::OtherKey))
            }
            Input::Tick => self.stop_if_too_long(now, since),
            // Key repeat while held; a click while the key is held changes nothing.
            Input::KeyDown | Input::Finished | Input::Reset | Input::Toggle => None,
        }
    }

    fn locked(&mut self, input: Input, now: u64, since: u64) -> Option<Action> {
        match input {
            Input::KeyDown | Input::Toggle => {
                self.state = State::Processing;
                Some(Action::Stop)
            }
            Input::Escape => {
                self.state = State::Idle;
                Some(Action::Cancel(Cancel::Escape))
            }
            Input::Tick => self.stop_if_too_long(now, since),
            // The release of the second tap, and typing elsewhere while hands-free.
            Input::KeyUp | Input::OtherKey | Input::Finished | Input::Reset => None,
        }
    }

    fn stop_if_too_long(&mut self, now: u64, since: u64) -> Option<Action> {
        if now.saturating_sub(since) >= MAX_RECORDING_MS {
            self.state = State::Processing;
            Some(Action::Stop)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_dictation_is_waited_for_longer() {
        assert_eq!(processing_limit_ms(0), 180_000);
        // Four minutes of speech, which took 233 s on a laptop.
        assert_eq!(processing_limit_ms(4 * 60 * 16_000), 15 * 60 * 1000);
    }

    fn machine() -> Machine {
        Machine::new()
    }

    #[test]
    fn holding_then_releasing_records_and_stops() {
        let mut m = machine();
        assert_eq!(m.handle(Input::KeyDown, 0), Some(Action::Start { locked: false }));
        assert!(m.is_recording());
        assert_eq!(m.handle(Input::KeyUp, 2_000), Some(Action::Stop));
        assert!(!m.is_recording());
    }

    #[test]
    fn a_short_press_is_a_tap_and_records_nothing() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::KeyUp, 100), Some(Action::Cancel(Cancel::Tap)));
    }

    #[test]
    fn the_tap_boundary_is_exact() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::KeyUp, TAP_MAX_MS - 1), Some(Action::Cancel(Cancel::Tap)));

        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::KeyUp, TAP_MAX_MS), Some(Action::Stop));
    }

    #[test]
    fn a_second_press_soon_after_a_tap_locks_hands_free() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 100);
        assert_eq!(m.handle(Input::KeyDown, 300), Some(Action::Start { locked: true }));
        // Releasing the second press does nothing; the recording continues.
        assert_eq!(m.handle(Input::KeyUp, 380), None);
        assert!(m.is_recording());
        // Another press finishes it.
        assert_eq!(m.handle(Input::KeyDown, 5_000), Some(Action::Stop));
    }

    #[test]
    fn a_slow_second_press_is_a_new_hold() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 100);
        let late = 100 + DOUBLE_TAP_MS + 1;
        assert_eq!(m.handle(Input::KeyDown, late), Some(Action::Start { locked: false }));
    }

    #[test]
    fn the_double_tap_window_includes_its_last_millisecond() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 100);
        let edge = 100 + DOUBLE_TAP_MS;
        assert_eq!(m.handle(Input::KeyDown, edge), Some(Action::Start { locked: true }));
    }

    #[test]
    fn typing_between_two_taps_means_no_double_tap() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 100);
        m.handle(Input::OtherKey, 150);
        assert_eq!(m.handle(Input::KeyDown, 200), Some(Action::Start { locked: false }));
    }

    #[test]
    fn escape_cancels_a_hold_and_a_locked_recording() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::Escape, 1_000), Some(Action::Cancel(Cancel::Escape)));
        assert!(!m.is_recording());

        m.handle(Input::KeyDown, 2_000);
        m.handle(Input::KeyUp, 2_050);
        m.handle(Input::KeyDown, 2_200);
        assert_eq!(m.handle(Input::Escape, 3_000), Some(Action::Cancel(Cancel::Escape)));
    }

    #[test]
    fn a_click_starts_hands_free_and_a_second_click_finishes() {
        let mut m = machine();
        assert_eq!(m.handle(Input::Toggle, 0), Some(Action::Start { locked: true }));
        // Typing elsewhere while hands-free does not stop it.
        assert_eq!(m.handle(Input::OtherKey, 500), None);
        assert_eq!(m.handle(Input::Toggle, 3_000), Some(Action::Stop));
        // Nothing new starts while the last one is processed.
        assert_eq!(m.handle(Input::Toggle, 3_100), None);
        m.handle(Input::Finished, 4_000);
        assert_eq!(m.handle(Input::Toggle, 4_100), Some(Action::Start { locked: true }));
    }

    #[test]
    fn a_click_while_the_key_is_held_changes_nothing() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::Toggle, 300), None);
        assert_eq!(m.handle(Input::KeyUp, 900), Some(Action::Stop));
    }

    #[test]
    fn another_key_during_a_hold_cancels_it() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::OtherKey, 500), Some(Action::Cancel(Cancel::OtherKey)));
    }

    #[test]
    fn typing_while_hands_free_does_not_cancel() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 100);
        m.handle(Input::KeyDown, 200);
        assert_eq!(m.handle(Input::OtherKey, 1_000), None);
        assert!(m.is_recording());
    }

    #[test]
    fn key_repeat_during_a_hold_is_ignored() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::KeyDown, 500), None);
        assert_eq!(m.handle(Input::KeyUp, 1_000), Some(Action::Stop));
    }

    #[test]
    fn nothing_new_starts_while_the_last_one_is_processing() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 1_000);
        assert_eq!(m.handle(Input::KeyDown, 1_100), None);
        assert_eq!(m.handle(Input::Escape, 1_200), None);
        assert_eq!(m.handle(Input::Finished, 2_000), None);
        assert_eq!(m.handle(Input::KeyDown, 2_100), Some(Action::Start { locked: false }));
    }

    #[test]
    fn a_recording_stops_by_itself_after_the_limit() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 100);
        m.handle(Input::KeyDown, 200);
        assert_eq!(m.handle(Input::Tick, MAX_RECORDING_MS - 1), None);
        assert_eq!(m.handle(Input::Tick, 200 + MAX_RECORDING_MS), Some(Action::Stop));
    }

    #[test]
    fn stray_releases_and_ticks_while_idle_do_nothing() {
        let mut m = machine();
        assert_eq!(m.handle(Input::KeyUp, 0), None);
        assert_eq!(m.handle(Input::Tick, 10), None);
        assert_eq!(m.handle(Input::Finished, 20), None);
    }

    #[test]
    fn reset_returns_to_idle_mid_gesture() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.reset();
        assert!(!m.is_recording());
        assert_eq!(m.handle(Input::KeyDown, 10), Some(Action::Start { locked: false }));
    }

    #[test]
    fn a_reset_during_a_hold_or_a_lock_stops_recording_without_a_result() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert_eq!(m.handle(Input::Reset, 500), Some(Action::Cancel(Cancel::Reset)));
        assert!(!m.is_recording());

        m.handle(Input::KeyDown, 1_000);
        m.handle(Input::KeyUp, 1_050);
        m.handle(Input::KeyDown, 1_200);
        assert_eq!(m.handle(Input::Reset, 2_000), Some(Action::Cancel(Cancel::Reset)));
    }

    #[test]
    fn a_reset_while_processing_changes_nothing() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        m.handle(Input::KeyUp, 1_000);
        assert_eq!(m.handle(Input::Reset, 1_100), None);
        // Still processing: a new press is ignored until it finishes.
        assert_eq!(m.handle(Input::KeyDown, 1_200), None);
    }

    #[test]
    fn holding_is_told_apart_from_hands_free() {
        let mut m = machine();
        m.handle(Input::KeyDown, 0);
        assert!(m.is_holding());
        m.handle(Input::KeyUp, 100);
        m.handle(Input::KeyDown, 200);
        assert!(m.is_recording());
        assert!(!m.is_holding());
    }
}
