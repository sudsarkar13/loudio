//! Which call app is using the microphone on Linux. PipeWire knows every app's
//! sound streams, and `pw-dump` (in the same package as the recorder) tells of
//! each change as it happens.
//!
//! Muting can take an app off the microphone in the middle of a call, so a call
//! also goes on for as long as the sound that came with it still plays.

use std::{
    collections::HashMap,
    io::BufReader,
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

/// Wait this long before watching again, should the sound server restart.
const RETRY: Duration = Duration::from_secs(10);
/// An app may open its speakers a little before its microphone. Sound that
/// played longer before the call than this is something else, such as music.
const SOUND_BEFORE: Duration = Duration::from_secs(10);
/// Chrome opens its sound anew whenever the microphone goes on or off; a gap
/// this short is no break in it.
const GAP: Duration = Duration::from_secs(2);

static STREAMS: LazyLock<Mutex<Streams>> = LazyLock::new(Mutex::default);

/// The name to show for a call app, from its program's file name.
fn call_app(program: &str) -> Option<&'static str> {
    Some(match program.to_lowercase().as_str() {
        "zoom" => "Zoom",
        "teams" | "teams-for-linux" => "Microsoft Teams",
        "webex" | "ciscocollabhost" => "Webex",
        "slack" => "Slack",
        "discord" | "discordcanary" | "discordptb" | "vesktop" => "Discord",
        "skypeforlinux" => "Skype",
        "signal-desktop" => "Signal",
        "telegram" | "telegram-desktop" => "Telegram",
        // A call in a browser: Google Meet, Teams or Zoom on the web.
        "chrome" => "Chrome",
        "chromium" | "chromium-browser" => "Chromium",
        "firefox" | "firefox-bin" => "Firefox",
        "brave" => "Brave",
        "msedge" => "Edge",
        "opera" => "Opera",
        "vivaldi" | "vivaldi-bin" => "Vivaldi",
        _ => return None,
    })
}

/// A call app's stream that sound is going through now.
#[derive(Clone, Copy)]
struct Stream {
    app: &'static str,
    microphone: bool,
}

/// What an app plays, through however many streams.
struct Sound {
    since: Instant,
    stopped: Option<Instant>,
}

struct Call {
    app: &'static str,
    since: Instant,
    /// When it was last known to be going on.
    seen: Instant,
}

#[derive(Default)]
struct Streams {
    running: HashMap<u64, Stream>,
    sounds: HashMap<&'static str, Sound>,
    call: Option<Call>,
}

impl Streams {
    /// One object as `pw-dump` prints it; one that is gone has no `info`.
    fn update(&mut self, object: &Value, now: Instant) {
        let Some(id) = object["id"].as_u64() else {
            return;
        };
        let stream = running_stream(&object["info"]);
        let before = match stream {
            Some(stream) => self.running.insert(id, stream),
            None => self.running.remove(&id),
        };
        for stream in [before, stream].into_iter().flatten() {
            self.follow_sound(stream.app, now);
        }
    }

    fn follow_sound(&mut self, app: &'static str, now: Instant) {
        let playing = self.running.values().any(|stream| stream.app == app && !stream.microphone);
        match (playing, self.sounds.get_mut(app)) {
            (true, Some(sound)) if sound.stopped.is_none_or(|at| now - at < GAP) => sound.stopped = None,
            (true, _) => {
                self.sounds.insert(app, Sound { since: now, stopped: None });
            }
            (false, Some(sound)) => {
                sound.stopped.get_or_insert(now);
            }
            (false, None) => {}
        }
    }

    /// The app in a call now, if any.
    fn call(&mut self, now: Instant) -> Option<&'static str> {
        let current = self.call.as_ref().map(|call| call.app);
        // The one already in a call first, if several use the microphone.
        let on_microphone = self
            .running
            .values()
            .filter(|stream| stream.microphone)
            .map(|stream| stream.app)
            .max_by_key(|app| Some(*app) == current);
        match on_microphone {
            Some(app) if current != Some(app) => self.call = Some(Call { app, since: now, seen: now }),
            None if !self.still_heard(now) => self.call = None,
            _ => {}
        }
        let call = self.call.as_mut()?;
        call.seen = now;
        Some(call.app)
    }

    /// Whether the sound that came with the call has played on since.
    fn still_heard(&self, now: Instant) -> bool {
        let Some(call) = &self.call else {
            return false;
        };
        self.sounds.get(call.app).is_some_and(|sound| {
            sound.stopped.is_none_or(|at| now - at < GAP)
                && sound.since + SOUND_BEFORE >= call.since
                && sound.since <= call.seen + GAP
        })
    }
}

/// The stream `info` describes, if it is a call app's and in use. Recording
/// what the computer plays is not using the microphone.
fn running_stream(info: &Value) -> Option<Stream> {
    let props = &info["props"];
    let microphone = match props["media.class"].as_str()? {
        "Stream/Input/Audio" => true,
        "Stream/Output/Audio" => false,
        _ => return None,
    };
    let of_speakers = microphone && props["stream.capture.sink"].to_string().contains("true");
    let app = call_app(props["application.process.binary"].as_str()?)?;
    (info["state"] == "running" && !of_speakers).then_some(Stream { app, microphone })
}

/// The app in a call now, if any.
pub fn current() -> Option<&'static str> {
    STREAMS.lock().ok()?.call(Instant::now())
}

/// Follows the sound server for as long as Loudio runs.
pub fn start() {
    thread::spawn(|| loop {
        match Command::new("pw-dump")
            .arg("--monitor")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let changes = serde_json::Deserializer::from_reader(BufReader::new(stdout))
                        .into_iter::<Vec<Value>>();
                    for objects in changes.map_while(Result::ok) {
                        if let Ok(mut streams) = STREAMS.lock() {
                            let now = Instant::now();
                            objects.iter().for_each(|object| streams.update(object, now));
                        }
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => {}
        }
        if let Ok(mut streams) = STREAMS.lock() {
            *streams = Streams::default();
        }
        thread::sleep(RETRY);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stream(id: u64, class: &str, program: &str, state: &str) -> Value {
        json!({ "id": id, "info": { "state": state, "props": {
            "media.class": class, "application.process.binary": program,
        }}})
    }

    const MIC: &str = "Stream/Input/Audio";
    const SOUND: &str = "Stream/Output/Audio";

    fn gone(id: u64) -> Value {
        json!({ "id": id, "info": null })
    }

    /// What is running, changed and asked about at seconds from a start.
    struct Clock(Streams, Instant);

    impl Clock {
        fn new() -> Self {
            Self(Streams::default(), Instant::now())
        }
        fn at(&mut self, seconds: u64, object: Value) {
            self.0.update(&object, self.1 + Duration::from_secs(seconds));
        }
        fn call(&mut self, seconds: u64) -> Option<&'static str> {
            self.0.call(self.1 + Duration::from_secs(seconds))
        }
    }

    #[test]
    fn a_call_lasts_while_its_app_uses_the_microphone() {
        let mut clock = Clock::new();
        clock.at(0, stream(1, SOUND, "zoom", "running"));
        assert_eq!(clock.call(0), None, "only playing sound");
        clock.at(0, gone(1));
        clock.at(5, stream(2, MIC, "zoom", "suspended"));
        assert_eq!(clock.call(5), None, "not listening yet");
        clock.at(6, stream(2, MIC, "zoom", "running"));
        assert_eq!(clock.call(60), Some("Zoom"));
        clock.at(61, gone(2));
        assert_eq!(clock.call(62), None);
    }

    #[test]
    fn muting_does_not_end_a_call_still_heard() {
        let mut clock = Clock::new();
        clock.at(0, stream(1, MIC, "chrome", "running"));
        clock.at(3, stream(2, SOUND, "chrome", "running"));
        assert_eq!(clock.call(4), Some("Chrome"));
        // Muted: Chrome closes the microphone and moves to a new stream.
        clock.at(20, gone(1));
        assert_eq!(clock.call(20), Some("Chrome"));
        clock.at(21, stream(2, SOUND, "chrome", "idle"));
        clock.at(21, stream(3, SOUND, "chrome", "running"));
        assert_eq!(clock.call(22), Some("Chrome"));
        assert_eq!(clock.call(90), Some("Chrome"));
        clock.at(91, gone(3));
        assert_eq!(clock.call(94), None);
        // A video opened after the call is not the call.
        clock.at(95, stream(4, SOUND, "chrome", "running"));
        assert_eq!(clock.call(96), None);
    }

    #[test]
    fn music_from_before_the_call_does_not_keep_it_going() {
        let mut clock = Clock::new();
        clock.at(0, stream(1, SOUND, "chrome", "running"));
        clock.at(30, stream(1, SOUND, "chrome", "idle"));
        clock.at(30, stream(2, SOUND, "chrome", "running"));
        clock.at(30, stream(3, MIC, "chrome", "running"));
        assert_eq!(clock.call(31), Some("Chrome"));
        clock.at(40, gone(3));
        assert_eq!(clock.call(41), None);
    }

    #[test]
    fn other_programs_and_recorded_speakers_are_not_calls() {
        let mut clock = Clock::new();
        clock.at(0, stream(1, MIC, "pw-record", "running"));
        let mut speakers = stream(2, MIC, "chrome", "running");
        speakers["info"]["props"]["stream.capture.sink"] = json!("true");
        clock.at(0, speakers);
        assert_eq!(clock.call(1), None);
    }
}
