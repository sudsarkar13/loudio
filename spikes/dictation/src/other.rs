//! Windows and Linux: Enter in the terminal stands in for the hotkey, so this
//! tests capture and paste only. Global hotkeys are a separate experiment.

use std::{sync::mpsc::Sender, thread, time::Duration};

use anyhow::Result;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

use crate::Trigger;

/// Time to click into the target field after pressing Enter.
pub const PASTE_DELAY: Duration = Duration::from_secs(3);

pub fn permission_report() -> String {
    String::new()
}

pub fn request_permissions() {}

pub fn listen(sender: Sender<Trigger>) -> Result<()> {
    println!("Press Enter to start recording and Enter again to stop. Ctrl+C quits.");
    thread::spawn(move || {
        let mut recording = false;
        for _ in std::io::stdin().lines() {
            recording = !recording;
            let trigger = if recording {
                Trigger::Press
            } else {
                Trigger::Release
            };
            if sender.send(trigger).is_err() {
                break;
            }
        }
    });
    Ok(())
}

pub fn send_paste() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default())?;
    enigo.key(Key::Control, Direction::Press)?;
    let typed = enigo.key(Key::Unicode('v'), Direction::Click);
    enigo.key(Key::Control, Direction::Release)?;
    typed?;
    Ok(())
}
