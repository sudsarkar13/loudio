//! A short tip above the Bar after each dictation, one feature at a time.
//! Closed with its button or after a few seconds; Settings > Dictation turns
//! them off.

use std::{
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Duration,
};

use tauri::AppHandle;

/// Which tip comes next; they rotate so each one is seen.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The tips, with `{key}` standing for the key the person holds.
const TIPS: [&str; 9] = [
    "Say “new line” or “new paragraph” to break the text.",
    "Press {key} twice to dictate hands-free, and once more to finish.",
    "Press Escape while recording to cancel.",
    "Fix a misheard word right after dictating, and Loudio learns it.",
    "Choose Clearer in Tone and Loudio tidies your grammar as well.",
    "Add names and jargon in Dictionary so they come out right.",
    "Save a snippet to type a long text by saying a short phrase.",
    "Speaking two languages? Pause briefly when you switch.",
    "Point at the Bar and click the microphone to dictate without a key.",
];

fn tip_text(index: usize, key: &str) -> String {
    // Only macOS lets an app see Escape pressed in another one.
    let tips: Vec<&str> =
        TIPS.iter().copied().filter(|tip| cfg!(target_os = "macos") || !tip.contains("Escape")).collect();
    tips[index % tips.len()].replace("{key}", key)
}

fn enabled(app: &AppHandle) -> bool {
    crate::paths::settings_path(app)
        .and_then(|path| crate::models::AppSettings::load_or_default(&path))
        .map(|settings| settings.show_tips)
        .unwrap_or(false)
}

/// Shows the next tip once the result has left the Bar.
pub fn after_dictation(app: &AppHandle, wait: Duration, key: fn() -> String, show: fn(&AppHandle, String)) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(wait + Duration::from_millis(300));
        if !enabled(&app) {
            return;
        }
        let index = NEXT.fetch_add(1, Ordering::SeqCst);
        show(&app, tip_text(index, &key()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tips_rotate_and_name_the_key() {
        assert!(tip_text(1, "right ⌥ option").contains("right ⌥ option"));
        let shown = TIPS.len() - usize::from(cfg!(not(target_os = "macos")));
        assert_eq!(tip_text(0, "fn"), tip_text(shown, "fn"));
        assert!(TIPS.iter().all(|tip| tip.chars().count() < 80));
    }
}
