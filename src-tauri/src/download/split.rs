//! Fetching one large file over several connections at once. A server that
//! slows each connection down, as Hugging Face often does, gives several of
//! them more between them.
//!
//! The file is cut into pieces. Each lands in its own file beside the `.part`
//! file, and is added to the end of it once everything before it has arrived.
//! So the `.part` file is always the start of the real file, a download begun
//! over one connection carries on from where it was, and pausing, quitting or
//! a dropped network loses nothing.

use std::{
    collections::HashSet,
    fs::OpenOptions,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anyhow::{anyhow, Context, Result};
use tokio::task::JoinSet;

use crate::process::quiet_command;

use super::{backoff_secs, size_of, DownloadEvent, Tracked, MAX_FRUITLESS_ATTEMPTS, STALL_SECONDS};

const CONNECTIONS: usize = 8;
pub const PIECE: u64 = 8 * 1024 * 1024;

/// Whether to split: enough is left to be worth it, and the server will send
/// a part of the file when asked for one.
pub async fn possible(url: &str, part_path: &Path, total: u64) -> bool {
    if total.saturating_sub(size_of(part_path)) < 2 * PIECE {
        return false;
    }
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    quiet_command("curl")
        .args(["-sL", "--connect-timeout", "15", "--max-time", "30"])
        .args(["--range", "0-0", "-o", nowhere, "-w", "%{http_code}", url])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        // 206: "partial content".
        .is_ok_and(|output| output.stdout == b"206")
}

/// The ranges still to fetch, as (first byte, byte after the last). They end
/// on multiples of `size`, so a later run cuts the file in the same places and
/// finds the pieces it already has.
fn pieces(from: u64, total: u64, size: u64) -> Vec<(u64, u64)> {
    let mut ranges = Vec::new();
    let mut start = from;
    while start < total {
        let end = ((start / size + 1) * size).min(total);
        ranges.push((start, end));
        start = end;
    }
    ranges
}

fn piece_path(part_path: &Path, start: u64) -> PathBuf {
    let mut name = part_path.as_os_str().to_owned();
    name.push(format!(".{start}"));
    PathBuf::from(name)
}

/// Every piece file lying beside `part_path`.
fn piece_files(part_path: &Path) -> Vec<PathBuf> {
    let (Some(folder), Some(name)) = (part_path.parent(), part_path.file_name()) else {
        return Vec::new();
    };
    let prefix = format!("{}.", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .strip_prefix(&prefix)
                .is_some_and(|start| start.parse::<u64>().is_ok())
        })
        .map(|entry| entry.path())
        .collect()
}

/// Bytes of a download already on this computer.
pub fn received(part_path: &Path) -> u64 {
    size_of(part_path) + piece_files(part_path).iter().map(|path| size_of(path)).sum::<u64>()
}

pub fn remove_pieces(part_path: &Path) {
    for path in piece_files(part_path) {
        let _ = std::fs::remove_file(path);
    }
}

/// Downloads the rest of `url` into `part_path`, `CONNECTIONS` pieces at a time.
pub async fn download(
    url: &str,
    part_path: &Path,
    total: u64,
    piece: u64,
    on_event: &mut impl FnMut(DownloadEvent),
) -> Result<()> {
    let ranges = pieces(size_of(part_path), total, piece);
    // Dropping this, as pausing does, stops every connection.
    let mut running = JoinSet::new();
    let mut started = 0;
    let mut finished = HashSet::new();
    let mut joined = 0;
    let mut ticker = tokio::time::interval(Duration::from_millis(400));

    while joined < ranges.len() {
        while running.len() < CONNECTIONS && started < ranges.len() {
            let (start, end) = ranges[started];
            let fetch = fetch_piece(url.to_string(), piece_path(part_path, start), start, end);
            let index = started;
            running.spawn(async move { fetch.await.map(|()| index) });
            started += 1;
        }
        tokio::select! {
            Some(result) = running.join_next() => {
                finished.insert(result.context("A download connection stopped")??);
                while finished.contains(&joined) {
                    append(&piece_path(part_path, ranges[joined].0), part_path)?;
                    joined += 1;
                }
            }
            _ = ticker.tick() => {
                let waiting: u64 = ranges[joined..]
                    .iter()
                    .map(|&(start, _)| size_of(&piece_path(part_path, start)))
                    .sum();
                on_event(DownloadEvent::Progress {
                    received: size_of(part_path) + waiting,
                    total: Some(total),
                });
            }
        }
    }
    on_event(DownloadEvent::Progress { received: size_of(part_path), total: Some(total) });
    Ok(())
}

fn append(piece: &Path, part_path: &Path) -> Result<()> {
    let mut from = std::fs::File::open(piece)?;
    let mut to = OpenOptions::new().create(true).append(true).open(part_path)?;
    std::io::copy(&mut from, &mut to).context("Could not save the download")?;
    std::fs::remove_file(piece)?;
    Ok(())
}

/// One range of the file into `path`, resuming after any failure.
async fn fetch_piece(url: String, path: PathBuf, start: u64, end: u64) -> Result<()> {
    let length = end - start;
    let mut fruitless = 0u32;
    loop {
        let have = size_of(&path);
        if have == length {
            return Ok(());
        }
        // Longer than its range: not something resuming can repair.
        if have > length {
            std::fs::remove_file(&path)?;
            continue;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let mut child = quiet_command("curl")
            .args(["-fsSL", "--connect-timeout", "15"])
            .args(["--speed-limit", "1", "--speed-time", STALL_SECONDS])
            .arg("--range")
            .arg(format!("{}-{}", start + have, end - 1))
            .arg(&url)
            .stdin(Stdio::null())
            .stdout(Stdio::from(file))
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("Could not start curl")?;
        let _tracked = Tracked::new(child.id());
        child.wait().await.context("curl did not finish")?;

        if size_of(&path) == length {
            return Ok(());
        }
        if size_of(&path) > have {
            fruitless = 0;
        } else {
            fruitless += 1;
        }
        if fruitless >= MAX_FRUITLESS_ATTEMPTS {
            return Err(anyhow!(
                "The download stopped making progress. What arrived is kept, and it continues from there next time"
            ));
        }
        tokio::time::sleep(Duration::from_secs(backoff_secs(fruitless.max(1)))).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    const SIZE: u64 = 64 * 1024;

    /// A local server that sends the ranges asked for, `pause` apart in 4 KB
    /// blocks, and counts the bytes it sent.
    async fn serve(file: Arc<Vec<u8>>, pause: Duration) -> (String, Arc<AtomicU64>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let sent = Arc::new(AtomicU64::new(0));
        let counter = sent.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (file, counter) = (file.clone(), counter.clone());
                tokio::spawn(async move {
                    let mut request = vec![0u8; 4096];
                    let read = stream.read(&mut request).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..read]).to_lowercase();
                    let Some(range) = request.split("range: bytes=").nth(1) else {
                        return;
                    };
                    let mut ends = range.lines().next().unwrap().trim().split('-');
                    let first: usize = ends.next().unwrap().parse().unwrap();
                    let last: usize = ends.next().unwrap().parse().unwrap();
                    let body = &file[first..=last];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {first}-{last}/{}\r\nConnection: close\r\n\r\n",
                        body.len(),
                        file.len()
                    );
                    if stream.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    for block in body.chunks(4096) {
                        if stream.write_all(block).await.is_err() {
                            return;
                        }
                        counter.fetch_add(block.len() as u64, Ordering::SeqCst);
                        tokio::time::sleep(pause).await;
                    }
                });
            }
        });
        (url, sent)
    }

    fn sample() -> Arc<Vec<u8>> {
        Arc::new((0..1_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect())
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("loudio-split-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join("model.bin.part")
    }

    #[test]
    fn pieces_end_on_the_same_marks_wherever_they_start() {
        assert_eq!(pieces(0, 25, 10), vec![(0, 10), (10, 20), (20, 25)]);
        assert_eq!(pieces(13, 25, 10), vec![(13, 20), (20, 25)]);
        assert!(pieces(25, 25, 10).is_empty());
    }

    #[tokio::test]
    async fn carries_on_from_a_partial_file_and_gets_every_byte() {
        let file = sample();
        let (url, sent) = serve(file.clone(), Duration::ZERO).await;
        let part = scratch("whole");
        std::fs::write(&part, &file[..100_000]).unwrap();

        download(&url, &part, file.len() as u64, SIZE, &mut |_| {}).await.unwrap();

        assert_eq!(std::fs::read(&part).unwrap(), *file);
        assert!(piece_files(&part).is_empty());
        assert_eq!(sent.load(Ordering::SeqCst), file.len() as u64 - 100_000);
    }

    #[tokio::test]
    async fn stopping_partway_keeps_what_arrived() {
        let file = sample();
        let (url, _) = serve(file.clone(), Duration::from_millis(40)).await;
        let part = scratch("paused");
        let total = file.len() as u64;

        // Paused: the download is dropped once some of it is there, however long
        // a busy computer takes to start curl.
        let mut ignore = |_| {};
        let some_arrived = async {
            while received(&part) == 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::select! {
            _ = download(&url, &part, total, SIZE, &mut ignore) => panic!("it ended before it was paused"),
            arrived = tokio::time::timeout(Duration::from_secs(30), some_arrived) => arrived.expect("nothing arrived"),
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        let kept = received(&part);
        assert!(kept > 0 && kept < total, "kept {kept} bytes");

        // Resumed, from a server that has not sent anything yet.
        let (url, sent) = serve(file.clone(), Duration::ZERO).await;
        download(&url, &part, total, SIZE, &mut ignore).await.unwrap();

        assert_eq!(std::fs::read(&part).unwrap(), *file);
        assert_eq!(sent.load(Ordering::SeqCst), total - kept);
    }
}
