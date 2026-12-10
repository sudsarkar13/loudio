//! Pausing a download from the app, and saying how far each one has got.
//!
//! A pause stops the connections and keeps the files; resuming is asking for
//! the same download again.

use std::{collections::BTreeMap, future::Future, sync::Mutex, time::Duration};

use anyhow::{anyhow, Result};

tokio::task_local! {
    /// The model being fetched by the current task, e.g. "whisper:small".
    static ID: String;
}

#[derive(Clone, Copy)]
struct State {
    received: u64,
    total: u64,
    pause: bool,
}

static RUNNING: Mutex<BTreeMap<String, State>> = Mutex::new(BTreeMap::new());

/// Runs `work`, whose downloads can be followed and paused under `id`.
pub async fn named<T>(id: String, work: impl Future<Output = T>) -> T {
    ID.scope(id, work).await
}

pub fn pause(id: &str) {
    if let Ok(mut running) = RUNNING.lock() {
        if let Some(state) = running.get_mut(id) {
            state.pause = true;
        }
    }
}

/// Every named download running now: its id, bytes received and total.
pub fn running() -> Vec<(String, u64, u64)> {
    RUNNING.lock().map_or_else(
        |_| Vec::new(),
        |running| {
            running
                .iter()
                .map(|(id, state)| (id.clone(), state.received, state.total))
                .collect()
        },
    )
}

/// What a paused download ends with.
#[derive(Debug)]
pub struct Paused;

impl std::fmt::Display for Paused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Paused. What has arrived is kept, and it continues from there")
    }
}

impl std::error::Error for Paused {}

/// One download's entry in the list, for as long as it runs. A download that
/// was not given a name has none, and cannot be paused.
pub(super) struct Transfer(Option<String>);

impl Transfer {
    pub fn start(received: u64, total: Option<u64>) -> Result<Self> {
        let Ok(id) = ID.try_with(Clone::clone) else {
            return Ok(Self(None));
        };
        let mut running = RUNNING.lock().map_err(|_| anyhow!("The download list is unavailable"))?;
        // Two writing the same file would spoil it.
        if running.contains_key(&id) {
            return Err(anyhow!("This is already downloading."));
        }
        let total = total.unwrap_or(0);
        running.insert(id.clone(), State { received, total, pause: false });
        Ok(Self(Some(id)))
    }

    pub fn received(&self, received: u64) {
        let Some(id) = &self.0 else { return };
        if let Ok(mut running) = RUNNING.lock() {
            if let Some(state) = running.get_mut(id) {
                state.received = received;
            }
        }
    }

    /// Returns once a pause is asked for.
    pub async fn paused(&self) {
        let Some(id) = &self.0 else {
            return std::future::pending().await;
        };
        loop {
            if RUNNING.lock().is_ok_and(|running| running.get(id).is_some_and(|state| state.pause)) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        if let (Some(id), Ok(mut running)) = (&self.0, RUNNING.lock()) {
            running.remove(id);
        }
    }
}
