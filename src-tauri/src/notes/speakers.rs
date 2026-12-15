//! Telling the other people on a call apart: "Speaker 1", "Speaker 2".
//!
//! sherpa-onnx's speaker diarization (Apache-2.0) runs over the call's sound
//! once notes stop. The whole recording at once, rather than piece by piece as
//! it is heard, so each voice is compared with every other and keeps one
//! number for the whole meeting. The engine and its two models are downloaded
//! on request, about 55 MB.

use std::{
    io::Read,
    ops::Range,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::paths::runtime_dir;
use crate::process::quiet_command;
use crate::transcription::TimedWord;

pub const PROGRESS_EVENT: &str = "notes://speakers-download";

const RELEASES: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download";
const VERSION: &str = "v2.0.3";

struct Asset {
    /// Path under the releases URL.
    path: String,
    bytes: u64,
    /// The file's SHA-256, checked before it is used.
    sha256: Option<&'static str>,
}

/// The engine for this computer: the command-line tools with their libraries.
fn engine_asset() -> Option<Asset> {
    let (name, bytes, sha256) = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        (
            "sherpa-onnx-v2.0.3-osx-arm64-shared-no-tts",
            20_241_643,
            "611aee84500fbc8a1295c05c15afeefa74380602ddc1a212e8a703cfe76981fd",
        )
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        (
            "sherpa-onnx-v2.0.3-osx-x64-shared-no-tts",
            22_792_603,
            "d44a9a15dfd318e4db403676056fd89a4984b363dd466a74f130928eb62a325d",
        )
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        (
            "sherpa-onnx-v2.0.3-linux-x64-shared-no-tts",
            27_264_882,
            "c16987540bc90cd10bab271023b2dcfb0864892b5af74cb1c9a9c7f1c4efe3af",
        )
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        (
            "sherpa-onnx-v2.0.3-win-x64-shared-MD-MinSizeRel-no-tts",
            22_698_265,
            "090745b7aa577af32004e177079a91d49d477615811e832a20f8e7cac5e6a90c",
        )
    } else {
        return None;
    };
    Some(Asset { path: format!("{VERSION}/{name}.tar.bz2"), bytes, sha256: Some(sha256) })
}

/// Finds where speech is and where one voice gives way to another.
fn segmentation_asset() -> Asset {
    Asset {
        path: "speaker-segmentation-models/sherpa-onnx-pyannote-segmentation-3-0.tar.bz2".into(),
        bytes: 6_958_444,
        // Not published with the release; taken from the file it serves.
        sha256: Some("24615ee884c897d9d2ba09bb4d30da6bb1b15e685065962db5b02e76e4996488"),
    }
}

/// Turns a stretch of speech into a voiceprint; trained on English and
/// Chinese, and works on voices whatever the language.
fn embedding_asset() -> Asset {
    Asset {
        path: "speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx"
            .into(),
        bytes: 28_281_165,
        sha256: Some("53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b"),
    }
}

/// How alike two stretches must sound to be one person. Higher gives fewer
/// speakers; sherpa-onnx's own examples use 0.5 to 0.9. No one value suits
/// every call: on a real one with 4 speakers 0.7 heard 8 and 0.85 heard 4, but
/// on a test mix of 6 voices 0.7 heard 4 and 0.85 heard 3. Telling the engine
/// the number was right 96% and 97% of the time on those two.
const CLUSTER_THRESHOLD: f32 = 0.7;

fn dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = runtime_dir(app)?.join("speakers");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn file_name(asset: &Asset) -> &str {
    asset.path.rsplit('/').next().unwrap_or(&asset.path)
}

fn engine_binary(app: &AppHandle) -> Result<PathBuf> {
    let asset = engine_asset().ok_or_else(|| anyhow!("Speaker labels are not available on this computer."))?;
    let folder = file_name(&asset).trim_end_matches(".tar.bz2").to_string();
    let exe = if cfg!(windows) {
        "sherpa-onnx-offline-speaker-diarization.exe"
    } else {
        "sherpa-onnx-offline-speaker-diarization"
    };
    Ok(dir(app)?.join(folder).join("bin").join(exe))
}

fn segmentation_model(app: &AppHandle) -> Result<PathBuf> {
    Ok(dir(app)?.join("sherpa-onnx-pyannote-segmentation-3-0").join("model.onnx"))
}

fn embedding_model(app: &AppHandle) -> Result<PathBuf> {
    Ok(dir(app)?.join(file_name(&embedding_asset())))
}

/// Whether the engine and both models are on this computer.
/// Space the engine and its models take, when downloaded.
pub fn installed_bytes(app: &AppHandle) -> Option<u64> {
    fn size(path: &Path) -> u64 {
        match std::fs::read_dir(path) {
            Ok(entries) => entries.flatten().map(|entry| size(&entry.path())).sum(),
            Err(_) => std::fs::symlink_metadata(path).map(|meta| meta.len()).unwrap_or(0),
        }
    }
    dir(app).ok().map(|dir| size(&dir))
}

/// Deletes the engine and its models.
pub fn remove(app: &AppHandle) -> Result<()> {
    let dir = dir(app)?;
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}

pub fn is_installed(app: &AppHandle) -> bool {
    [engine_binary(app), segmentation_model(app), embedding_model(app)]
        .into_iter()
        .all(|path| path.is_ok_and(|path| path.exists()))
}

pub fn is_supported() -> bool {
    engine_asset().is_some()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub message: String,
    pub percent: Option<u8>,
    pub done: bool,
    pub error: bool,
}

fn emit(app: &AppHandle, progress: Progress) {
    let _ = app.emit(PROGRESS_EVENT, progress);
}

pub fn sha256_of(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Downloads one asset into the folder, checks it, and unpacks it if it is an
/// archive. `done_before` and `total` place it in the overall progress.
async fn fetch(app: &AppHandle, asset: &Asset, done_before: u64, total: u64) -> Result<()> {
    let folder = dir(app)?;
    let target = folder.join(file_name(asset));
    let part = folder.join(format!("{}.part", file_name(asset)));
    let url = format!("{RELEASES}/{}", asset.path);

    let mut reported = None;
    crate::download::download_resumable(&url, &part, Some(asset.bytes), |event| match event {
        crate::download::DownloadEvent::Progress { received, .. } => {
            let percent = ((done_before + received) * 100 / total.max(1)).min(99) as u8;
            if reported != Some(percent) {
                reported = Some(percent);
                emit(app, Progress {
                    message: format!("{} of {} MB", (done_before + received) / 1_000_000, total / 1_000_000),
                    percent: Some(percent),
                    done: false,
                    error: false,
                });
            }
        }
        crate::download::DownloadEvent::Retrying { wait_secs } => emit(app, Progress {
            message: format!("Connection lost. Resuming in {wait_secs} s…"),
            percent: None,
            done: false,
            error: false,
        }),
    })
    .await?;

    if let Some(expected) = asset.sha256 {
        let actual = sha256_of(&part)?;
        if actual != expected {
            let _ = std::fs::remove_file(&part);
            return Err(anyhow!("{} did not download correctly. Try again.", file_name(asset)));
        }
    }

    if file_name(asset).ends_with(".tar.bz2") {
        // macOS, Linux and Windows 10 and later all ship a tar that reads bzip2.
        #[cfg(windows)]
        let tar = crate::windows_tools::system_tar();
        #[cfg(not(windows))]
        let tar = "tar";
        let status = quiet_command(tar)
            .arg("-xjf")
            .arg(&part)
            .arg("-C")
            .arg(&folder)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .context("Could not unpack the download")?;
        let _ = std::fs::remove_file(&part);
        if !status.success() {
            return Err(anyhow!("Could not unpack {}.", file_name(asset)));
        }
    } else {
        std::fs::rename(&part, &target)?;
    }
    Ok(())
}

/// Downloads the engine and models, resuming after interruptions.
pub async fn install(app: &AppHandle) -> Result<()> {
    if is_installed(app) {
        return Ok(());
    }
    let engine = engine_asset().ok_or_else(|| anyhow!("Speaker labels are not available on this computer."))?;
    let assets = [engine, segmentation_asset(), embedding_asset()];
    let total: u64 = assets.iter().map(|asset| asset.bytes).sum();
    crate::disk::ensure_room_for(&dir(app)?, total * 3, "speaker labels")?;

    let mut done = 0;
    for asset in &assets {
        let needed = match file_name(asset) {
            name if name.starts_with("sherpa-onnx-v") => !engine_binary(app)?.exists(),
            name if name.starts_with("sherpa-onnx-pyannote") => !segmentation_model(app)?.exists(),
            _ => !embedding_model(app)?.exists(),
        };
        if needed {
            if let Err(error) = fetch(app, asset, done, total).await {
                let message = format!("{error:#}");
                emit(app, Progress { message: message.clone(), percent: None, done: true, error: true });
                return Err(anyhow!(message));
            }
        }
        done += asset.bytes;
    }
    emit(app, Progress {
        message: "Speaker labels are ready.".into(),
        percent: Some(100),
        done: true,
        error: false,
    });
    Ok(())
}

/// One stretch of one voice, in seconds from the start of the recording.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub start: f32,
    pub end: f32,
    pub speaker: u32,
}

/// Reads the engine's lines: "0.318 -- 6.865 speaker_00".
pub fn parse_turns(output: &str) -> Vec<Turn> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let start = parts.next()?.parse().ok()?;
            (parts.next()? == "--").then_some(())?;
            let end = parts.next()?.parse().ok()?;
            let speaker = parts.next()?.strip_prefix("speaker_")?.parse().ok()?;
            Some(Turn { start, end, speaker })
        })
        .collect()
}

/// Who speaks when in a 16 kHz mono wav, among `count` people when known.
pub async fn diarize(app: &AppHandle, wav: &Path, count: Option<u32>) -> Result<Vec<Turn>> {
    if !is_installed(app) {
        return Err(anyhow!("Download speaker labels on the Notes page to tell voices apart."));
    }
    let binary = engine_binary(app)?;
    // On an M1: 5 minutes of sound take 61 s on one core, 27 s on four, and
    // longer again on six. The result is the same.
    let threads = std::thread::available_parallelism().map_or(1, |cores| cores.get() / 2).clamp(1, 4);
    let mut command = quiet_command(&binary);
    command
        .arg(format!("--segmentation.num-threads={threads}"))
        .arg(format!("--embedding.num-threads={threads}"))
        .arg(match count {
            Some(count) => format!("--clustering.num-clusters={count}"),
            None => format!("--clustering.cluster-threshold={CLUSTER_THRESHOLD}"),
        })
        .arg(format!("--segmentation.pyannote-model={}", segmentation_model(app)?.display()))
        .arg(format!("--embedding.model={}", embedding_model(app)?.display()))
        .arg(wav)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    // The libraries sit beside the tools; Windows looks for them on PATH.
    #[cfg(windows)]
    if let Some(bin) = binary.parent() {
        let lib = bin.parent().map(|root| root.join("lib")).unwrap_or_default();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin.to_path_buf(), lib];
        paths.extend(std::env::split_paths(&path));
        command.env("PATH", std::env::join_paths(paths)?);
    }
    // About a tenth of real time on an M1; allow far more.
    let output = tokio::time::timeout(Duration::from_secs(30 * 60), command.output())
        .await
        .map_err(|_| anyhow!("Telling speakers apart took too long."))?
        .context("Could not run the speaker engine")?;
    if !output.status.success() {
        return Err(anyhow!("The speaker engine stopped with {}.", output.status));
    }
    Ok(parse_turns(&String::from_utf8_lossy(&output.stdout)))
}

/// The speaker who talks most during `start_ms..end_ms`, numbered from 1 in
/// the order voices are first heard.
pub fn speaker_for(turns: &[Turn], start_ms: u64, end_ms: u64) -> Option<u32> {
    let (start, end) = (start_ms as f32 / 1000.0, end_ms as f32 / 1000.0);
    let mut order: Vec<u32> = Vec::new();
    for turn in turns {
        if !order.contains(&turn.speaker) {
            order.push(turn.speaker);
        }
    }
    let mut overlap: Vec<(u32, f32)> = Vec::new();
    for turn in turns {
        let shared = turn.end.min(end) - turn.start.max(start);
        if shared > 0.0 {
            match overlap.iter_mut().find(|(speaker, _)| *speaker == turn.speaker) {
                Some((_, total)) => *total += shared,
                None => overlap.push((turn.speaker, shared)),
            }
        }
    }
    let (speaker, _) = overlap.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    order.iter().position(|&s| s == speaker).map(|index| index as u32 + 1)
}

/// Splits a line's words where the voice changes: each run of words and who
/// said it, numbered like `speaker_for`. A change is moved to a sentence end
/// at most two words before or one after it, since word timings are rough. A
/// run under 0.4 s between two runs of the same voice is taken as a timing
/// slip and joined to them.
pub fn split_at_turns(words: &[TimedWord], turns: &[Turn]) -> Vec<(Option<u32>, Range<usize>)> {
    // Whisper gives some words no length; give them a moment to be placed.
    let mut who: Vec<Option<u32>> = words
        .iter()
        .map(|word| speaker_for(turns, word.start_ms, word.end_ms.max(word.start_ms + 50)))
        .collect();
    // Words between turns belong to whoever spoke before them.
    let mut last = who.iter().flatten().next().copied();
    for speaker in &mut who {
        match speaker {
            Some(found) => last = Some(*found),
            None => *speaker = last,
        }
    }

    let mut runs: Vec<(Option<u32>, Range<usize>)> = Vec::new();
    for (index, speaker) in who.iter().enumerate() {
        match runs.last_mut() {
            Some((previous, range)) if previous == speaker => range.end = index + 1,
            _ => runs.push((*speaker, index..index + 1)),
        }
    }

    // Timing slips: a short run inside one voice's speech.
    let lasts = |range: &Range<usize>| words[range.end - 1].end_ms.saturating_sub(words[range.start].start_ms);
    let mut index = 1;
    while index + 1 < runs.len() {
        if runs[index - 1].0 == runs[index + 1].0 && lasts(&runs[index].1) < 400 {
            let after = runs.remove(index + 1);
            runs.remove(index);
            runs[index - 1].1.end = after.1.end;
        } else {
            index += 1;
        }
    }

    let ends_sentence = |word: &TimedWord| {
        word.text
            .trim_end_matches(['"', '\'', ')', '\u{201D}', '\u{2019}'])
            .ends_with(['.', '?', '!'])
    };
    for k in 1..runs.len() {
        let at = runs[k].1.start;
        // Each side keeps at least one word.
        let (low, high) = (runs[k - 1].1.start + 1, runs[k].1.end - 1);
        let nearest = [Some(at), at.checked_sub(1), Some(at + 1), at.checked_sub(2)]
            .into_iter()
            .flatten()
            .find(|&cut| cut >= low && cut <= high && ends_sentence(&words[cut - 1]));
        if let Some(cut) = nearest {
            runs[k - 1].1.end = cut;
            runs[k].1.start = cut;
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_lines_are_read() {
        let output = "OfflineSpeakerDiarizationConfig(...)\nStarted\n0.318 -- 6.865 speaker_00\n7.017 -- 10.747 speaker_01\nnoise\n";
        assert_eq!(
            parse_turns(output),
            vec![
                Turn { start: 0.318, end: 6.865, speaker: 0 },
                Turn { start: 7.017, end: 10.747, speaker: 1 },
            ]
        );
    }

    #[test]
    fn each_line_goes_to_whoever_talks_most_in_it() {
        // Numbered in the order voices are first heard, whatever the engine
        // called them.
        let turns = vec![
            Turn { start: 0.0, end: 5.0, speaker: 3 },
            Turn { start: 5.0, end: 6.0, speaker: 0 },
            Turn { start: 6.0, end: 12.0, speaker: 0 },
            Turn { start: 12.0, end: 14.0, speaker: 3 },
        ];
        assert_eq!(speaker_for(&turns, 0, 5_500), Some(1));
        assert_eq!(speaker_for(&turns, 5_000, 13_000), Some(2));
        assert_eq!(speaker_for(&turns, 20_000, 25_000), None);
    }

    fn words(timed: &[(u64, u64, &str)]) -> Vec<TimedWord> {
        timed
            .iter()
            .map(|&(start_ms, end_ms, text)| TimedWord { start_ms, end_ms, text: text.into() })
            .collect()
    }

    fn texts(words: &[TimedWord], runs: &[(Option<u32>, Range<usize>)]) -> Vec<(Option<u32>, String)> {
        runs.iter()
            .map(|(speaker, range)| {
                let text: String = words[range.clone()].iter().map(|word| word.text.as_str()).collect();
                (*speaker, text.trim().to_string())
            })
            .collect()
    }

    #[test]
    fn a_quick_reply_gets_its_own_line() {
        // "Is the build ready?" then, with no pause, another voice: "Yes, it is."
        let said = words(&[
            (0, 300, " Is"),
            (300, 500, " the"),
            (500, 900, " build"),
            (900, 1500, " ready?"),
            (1500, 1800, " Yes,"),
            (1800, 1900, " it"),
            (1900, 2300, " is."),
        ]);
        // The engine hears the change of voice a little early.
        let turns = vec![
            Turn { start: 0.0, end: 1.1, speaker: 0 },
            Turn { start: 1.1, end: 2.4, speaker: 1 },
        ];
        let runs = split_at_turns(&said, &turns);
        assert_eq!(
            texts(&said, &runs),
            vec![(Some(1), "Is the build ready?".into()), (Some(2), "Yes, it is.".into())]
        );
    }

    #[test]
    fn one_voice_stays_one_line_through_a_timing_slip() {
        let said = words(&[(0, 400, " We"), (400, 700, " ship"), (700, 800, " on"), (800, 1300, " Friday.")]);
        let turns = vec![
            Turn { start: 0.0, end: 0.65, speaker: 0 },
            Turn { start: 0.65, end: 0.85, speaker: 1 },
            Turn { start: 0.85, end: 1.4, speaker: 0 },
        ];
        let runs = split_at_turns(&said, &turns);
        assert_eq!(texts(&said, &runs), vec![(Some(1), "We ship on Friday.".into())]);
    }
}
