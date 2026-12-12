//! The clipboard, borrowed for a paste and then given back.
//!
//! The portal says who owns the clipboard and when an app asks for what is on
//! it, so the old contents go back once the dictation has been read, not after
//! a guess at how long that takes.

use std::{
    io::Write,
    os::fd::OwnedFd,
    sync::{Arc, Mutex},
    time::Duration,
};

use ashpd::desktop::{
    clipboard::{Clipboard, SetSelectionOptions},
    remote_desktop::RemoteDesktop,
    Session,
};
use futures_util::StreamExt;
use tokio::{
    io::AsyncReadExt,
    net::unix::pipe,
    sync::watch,
    task::JoinHandle,
    time::timeout,
};

const TEXT_TYPES: &[&str] = &["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];
/// Kept beside the text when the old clipboard has them. Formats private to one
/// app are not: there can be dozens, and each has to be read before pasting.
const OTHER_TYPES: &[&str] = &[
    "text/html",
    "text/rtf",
    "text/uri-list",
    "x-special/gnome-copied-files",
    "x-kde-passwordManagerHint",
];
/// The first of these the old clipboard has: an app offers one picture in all
/// the formats it can write.
const IMAGE_TYPES: &[&str] = &["image/png", "image/jpeg", "image/webp", "image/gif", "image/bmp"];

/// An app that does not hand over its copy in this time is not waited for.
const READ_WITHIN: Duration = Duration::from_millis(700);
/// More than this is not kept.
const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// A busy app reads the clipboard late; after this it is not going to.
const ASKED_WITHIN: Duration = Duration::from_secs(5);
/// An app can ask for more than one format, so it goes quiet before the old
/// contents go back.
const QUIET_FOR: Duration = Duration::from_millis(600);

/// What is on a clipboard, in each format it is offered in.
pub type Contents = Vec<(String, Arc<Vec<u8>>)>;

#[derive(Default)]
struct State {
    /// The formats another app's copy is offered in.
    offered: Vec<String>,
    /// The clipboard holds what Loudio put there.
    ours: bool,
    /// What Loudio put there.
    held: Contents,
}

pub struct Loan {
    clipboard: Clipboard,
    session: Arc<Session<RemoteDesktop>>,
    state: Arc<Mutex<State>>,
    /// How many times an app has asked for what Loudio holds.
    asked: watch::Receiver<u64>,
    listeners: Vec<JoinHandle<()>>,
}

impl Loan {
    /// Listens for who owns the clipboard and for requests to read it. The
    /// clipboard has to have been asked for, on a session not yet started, so
    /// that the first owner is heard of too.
    pub async fn open(session: Arc<Session<RemoteDesktop>>) -> Result<Self, ashpd::Error> {
        let clipboard = Clipboard::new().await?;
        let state = Arc::new(Mutex::new(State::default()));
        let (count, asked) = watch::channel(0);

        let (ready, listening) = tokio::sync::oneshot::channel();
        let owners = tokio::spawn({
            let state = Arc::clone(&state);
            async move {
                let Ok(clipboard) = Clipboard::new().await else { return };
                let Ok(changes) = clipboard.receive_selection_owner_changed::<RemoteDesktop>().await else {
                    return;
                };
                let mut changes = Box::pin(changes);
                let _ = ready.send(());
                while let Some((_, change)) = changes.next().await {
                    if let Ok(mut state) = state.lock() {
                        state.ours = change.session_is_owner() == Some(true);
                        state.offered = change.mime_types().to_vec();
                    }
                }
            }
        });
        let _ = listening.await;

        let (ready, listening) = tokio::sync::oneshot::channel();
        let requests = tokio::spawn({
            let (session, state) = (Arc::clone(&session), Arc::clone(&state));
            async move {
                let Ok(clipboard) = Clipboard::new().await else { return };
                let Ok(requests) = clipboard.receive_selection_transfer::<RemoteDesktop>().await else {
                    return;
                };
                let mut requests = Box::pin(requests);
                let _ = ready.send(());
                while let Some((_, format, serial)) = requests.next().await {
                    let bytes = state.lock().ok().and_then(|state| find(&state.held, &format));
                    let written = match (bytes, clipboard.selection_write(&session, serial).await) {
                        (Some(bytes), Ok(fd)) => write_all(fd.into(), bytes).await,
                        _ => false,
                    };
                    let _ = clipboard.selection_write_done(&session, serial, written).await;
                    count.send_modify(|count| *count += 1);
                }
            }
        });
        let _ = listening.await;

        Ok(Self { clipboard, session, state, asked, listeners: vec![owners, requests] })
    }

    pub fn is_ours(&self) -> bool {
        self.state.lock().is_ok_and(|state| state.ours)
    }

    /// What is on the clipboard now, to give back later.
    pub async fn contents(&self) -> Contents {
        let offered = {
            let Ok(state) = self.state.lock() else {
                return Contents::new();
            };
            if state.ours {
                return state.held.clone();
            }
            state.offered.clone()
        };
        let mut contents = Contents::new();
        for format in worth_keeping(&offered) {
            let Some(bytes) = self.read(format).await else {
                continue;
            };
            let bytes = Arc::new(bytes);
            if TEXT_TYPES.contains(&format) {
                contents.extend(TEXT_TYPES.iter().map(|format| (format.to_string(), Arc::clone(&bytes))));
            } else {
                contents.push((format.to_string(), bytes));
            }
        }
        contents
    }

    async fn read(&self, format: &str) -> Option<Vec<u8>> {
        let reading = async {
            let fd: OwnedFd = self.clipboard.selection_read(&self.session, format).await.ok()?.into();
            let mut bytes = Vec::new();
            let pipe = pipe::Receiver::from_owned_fd(fd).ok()?;
            pipe.take(MAX_BYTES + 1).read_to_end(&mut bytes).await.ok()?;
            (!bytes.is_empty() && bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
        };
        timeout(READ_WITHIN, reading).await.ok().flatten()
    }

    pub async fn put_text(&self, text: String) -> Result<(), ashpd::Error> {
        let bytes = Arc::new(text.into_bytes());
        self.put(TEXT_TYPES.iter().map(|format| (format.to_string(), Arc::clone(&bytes))).collect()).await
    }

    async fn put(&self, contents: Contents) -> Result<(), ashpd::Error> {
        let formats: Vec<String> = contents.iter().map(|(format, _)| format.clone()).collect();
        if let Ok(mut state) = self.state.lock() {
            state.held = contents;
        }
        let formats: Vec<&str> = formats.iter().map(String::as_str).collect();
        self.clipboard
            .set_selection(&self.session, SetSelectionOptions::default().set_mime_types(&formats))
            .await
    }

    /// Marks this moment; [`give_back`](Self::give_back) counts requests after it.
    pub fn mark(&self) -> watch::Receiver<u64> {
        let mut asked = self.asked.clone();
        asked.mark_unchanged();
        asked
    }

    /// Puts `old` back once the app pasted into has read the dictation. If no
    /// app does, the dictation stays, for the person to paste, except after a
    /// `terminal`, which can have read the selection instead. If something was
    /// copied meanwhile, that stays.
    pub async fn give_back(&self, asked: &mut watch::Receiver<u64>, old: &Contents, terminal: bool) {
        if old.is_empty() {
            return;
        }
        let read = matches!(timeout(ASKED_WITHIN, asked.changed()).await, Ok(Ok(())));
        if !read && !terminal {
            return;
        }
        while matches!(timeout(QUIET_FOR, asked.changed()).await, Ok(Ok(()))) {}
        if self.is_ours() {
            let _ = self.put(old.clone()).await;
        }
    }
}

impl Drop for Loan {
    fn drop(&mut self) {
        for listener in &self.listeners {
            listener.abort();
        }
    }
}

fn find(contents: &Contents, format: &str) -> Option<Arc<Vec<u8>>> {
    contents.iter().find(|(held, _)| held == format).map(|(_, bytes)| Arc::clone(bytes))
}

/// The formats to keep out of those on offer: the text once, whatever it is
/// called, one picture, and the few others most apps understand.
fn worth_keeping(offered: &[String]) -> Vec<&'static str> {
    let has = |format: &&&'static str| offered.iter().any(|offer| offer == **format);
    TEXT_TYPES
        .iter()
        .find(has)
        .into_iter()
        .chain(OTHER_TYPES.iter().filter(has))
        .chain(IMAGE_TYPES.iter().find(has))
        .copied()
        .collect()
}

async fn write_all(fd: OwnedFd, bytes: Arc<Vec<u8>>) -> bool {
    tokio::task::spawn_blocking(move || std::fs::File::from(fd).write_all(&bytes).is_ok())
        .await
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::worth_keeping;

    fn kept(offered: &[&str]) -> Vec<&'static str> {
        worth_keeping(&offered.iter().map(|format| format.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn text_is_read_once_whatever_it_is_called() {
        assert_eq!(kept(&["UTF8_STRING", "text/plain", "text/plain;charset=utf-8"]), ["text/plain;charset=utf-8"]);
        assert_eq!(kept(&["TEXT", "UTF8_STRING"]), ["UTF8_STRING"]);
    }

    #[test]
    fn one_picture_is_kept_and_private_formats_are_not() {
        assert_eq!(
            kept(&["image/bmp", "image/png", "text/html", "chromium/x-web-custom-data"]),
            ["text/html", "image/png"]
        );
        assert!(kept(&["chromium/x-web-custom-data"]).is_empty());
    }
}
