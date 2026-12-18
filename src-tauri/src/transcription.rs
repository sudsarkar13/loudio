use anyhow::{anyhow, Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;

use crate::{
    binaries::{
        ensure_python_whisper_runtime, forget_whisper_cli, known_whisper_cli, snap_name_for, snap_staging_dir,
        stage_file,
    },
    models::{AppSettings, RuntimeProfile, TranscriptionRequest, TranscriptionResponse},
    paths::{runtime_dir, work_dir},
    process::{emit_transcription_progress, quiet_command, run_command},
};

/// Fallback size assumed when the server will not report one (offline, proxy).
///
/// Deliberately generous: the largest model Loudio offers is ~3 GB, and
/// over-estimating refuses a risky download while under-estimating permits one
/// that fills the disk.
const GGML_MODEL_SIZE_GUESS: u64 = 3 * 1024 * 1024 * 1024;

pub fn model_name(settings: &AppSettings, profile: &RuntimeProfile) -> String {
    let custom = settings
        .custom_model
        .as_ref()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty());

    custom.unwrap_or(&profile.model).to_string()
}

/// Size the model weights should have upstream, or `None` when we cannot ask
/// (offline, proxy, transient failure). Used to tell a complete download apart
/// from a truncated one.
async fn remote_content_length(url: &str) -> Option<u64> {
    let (stdout, _) = run_command(
        "curl",
        &[
            "-sIL".into(),
            "--max-time".into(),
            "20".into(),
            url.to_string(),
        ],
    )
    .await
    .ok()?;

    // Follow-redirect responses stack up; the final header block is the real one.
    stdout
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<u64>().ok())?
        })
        .next_back()
}

/// Whether a model file of `len` bytes can be used as it is. One of unknown size
/// can: a download gets its name only when it is finished.
fn is_whole(len: u64, known: Option<u64>) -> bool {
    known.is_none_or(|known| len == known)
}

/// Whether the weights of `model` are here, and whole as far as Loudio knows.
pub fn has_ggml_model(app: &tauri::AppHandle, model: &str) -> bool {
    runtime_dir(app)
        .ok()
        .and_then(|dir| fs::metadata(dir.join("models").join(format!("ggml-{model}.bin"))).ok())
        .is_some_and(|file| is_whole(file.len(), crate::model_info::whisper_download_bytes(model)))
}

/// Downloads the ggml weights for `model` if they are not already present and
/// complete.
///
/// Downloads land in a `.part` file and are only promoted to the final name
/// after the byte count matches upstream. Without that, an interrupted download
/// (closing the app mid-transfer, a dropped connection, or an HTTP error page
/// saved verbatim because `curl` was not run with `-f`) leaves a short file that
/// `exists()` happily accepts forever — whisper.cpp then fails on every
/// subsequent run with "not all tensors loaded from model file".
pub async fn ensure_ggml_model(
    app: &tauri::AppHandle,
    model: &str,
    mut on_event: impl FnMut(crate::download::DownloadEvent),
) -> Result<PathBuf> {
    let model_path = runtime_dir(app)?
        .join("models")
        .join(format!("ggml-{model}.bin"));
    let part_path = model_path.with_extension("bin.part");
    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{model}.bin");

    let local_len = fs::metadata(&model_path).ok().map(|meta| meta.len());
    // Every dictation comes through here: the server is asked only about a file
    // that is missing or not the size it should be.
    if local_len.is_some_and(|len| is_whole(len, crate::model_info::whisper_download_bytes(model))) {
        return Ok(model_path);
    }
    let expected_len = remote_content_length(&url).await;

    match (local_len, expected_len) {
        (Some(local), Some(expected)) if local == expected => return Ok(model_path),
        // Offline with weights already on disk: trust them rather than blocking
        // an otherwise-working offline transcription.
        (Some(_), None) => return Ok(model_path),
        (Some(local), Some(expected)) => {
            emit_transcription_progress(
                app,
                None,
                format!(
                    "Model ggml-{model}.bin is incomplete ({local} of {expected} bytes). Re-downloading…"
                ),
                false,
                false,
            );
            // Resume from what we already have instead of starting over.
            let _ = fs::rename(&model_path, &part_path);
        }
        (None, _) => {
            emit_transcription_progress(
                app,
                None,
                format!("Downloading whisper model ggml-{model}.bin (one-time, may take a while)…"),
                false,
                false,
            );
        }
    }

    // Checked before curl starts: it writes until the filesystem is full, and a
    // full disk breaks unrelated software rather than just this download. The
    // expected size is known here whenever the server reported one.
    crate::disk::ensure_room_for(
        &model_path,
        expected_len.unwrap_or(GGML_MODEL_SIZE_GUESS),
        &format!("the {model} whisper model"),
    )?;

    crate::download::download_resumable(&url, &part_path, expected_len, &mut on_event)
        .await
        .with_context(|| format!("Failed to download whisper model ggml-{model}.bin"))?;

    let downloaded_len = fs::metadata(&part_path)
        .with_context(|| format!("Model download produced no file at {}", part_path.display()))?
        .len();

    if let Some(expected) = expected_len {
        if downloaded_len != expected {
            let _ = fs::remove_file(&part_path);
            return Err(anyhow!(
                "Model download for ggml-{model}.bin is incomplete ({downloaded_len} of {expected} bytes). Check the network connection and try again."
            ));
        }
    }

    fs::rename(&part_path, &model_path).with_context(|| {
        format!(
            "Failed to move downloaded model into place at {}",
            model_path.display()
        )
    })?;

    Ok(model_path)
}

/// Where whisper.cpp should read its input and write its output.
///
/// Normally that is Loudio's own runtime dir. A snap-packaged `whisper-cli`,
/// however, is confined by AppArmor and cannot see dot-directories in `$HOME`,
/// which is exactly where the app data dir lives — so for snap engines we
/// hardlink the audio and the model into the snap's own writable area first.
struct EngineWorkspace {
    audio: PathBuf,
    model: PathBuf,
    output_root: PathBuf,
    /// True when `audio` is a staged duplicate that should be removed once the
    /// run finishes. The staged *model* is deliberately kept — it is a hardlink
    /// that costs no extra disk and saves staging it again next time.
    staged: bool,
}

fn prepare_engine_workspace(
    app: &tauri::AppHandle,
    engine_bin: &str,
    audio_path: &Path,
    model_path: &Path,
) -> Result<EngineWorkspace> {
    let run_id = Uuid::new_v4().to_string();

    let Some(snap) = snap_name_for(engine_bin) else {
        return Ok(EngineWorkspace {
            audio: audio_path.to_path_buf(),
            model: model_path.to_path_buf(),
            output_root: runtime_dir(app)?.join("output").join(run_id),
            staged: false,
        });
    };

    let staging = snap_staging_dir(&snap)?;

    let audio_name = audio_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("input.wav");
    let model_name = model_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("model.bin");

    let audio = stage_file(audio_path, &staging, audio_name)
        .with_context(|| format!("Failed to stage audio for the snap-confined {snap} engine"))?;
    let model = stage_file(model_path, &staging, model_name).with_context(|| {
        format!("Failed to stage the whisper model for the snap-confined {snap} engine")
    })?;

    Ok(EngineWorkspace {
        audio,
        model,
        output_root: staging.join(run_id),
        staged: true,
    })
}

/// A file made for one transcription, deleted when that ends, however it ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// `audio` as a wav in `work`, or `None` when the engine can read it as it is.
///
/// whisper.cpp reads wav, mp3, flac and some ogg files, but not m4a, aac or
/// Opus, which is what phones and chat apps record. ffmpeg reads them all.
async fn converted_for_engine(audio: &Path, work: &Path) -> Result<Option<Scratch>> {
    let extension = audio
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if extension == "wav" {
        return Ok(None);
    }
    let wav = Scratch(work.join(format!("file-{}.wav", Uuid::new_v4())));
    match crate::binaries::convert_audio_to_wav_16k(audio, &wav.0).await {
        Ok(()) => Ok(Some(wav)),
        // The engine may still manage these by itself.
        Err(_) if matches!(extension.as_str(), "mp3" | "flac" | "ogg") => Ok(None),
        Err(error) => Err(error.context("This file has to be converted with ffmpeg first")),
    }
}

pub async fn transcribe_with_whisper_cpp(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
    profile: &RuntimeProfile,
) -> Result<TranscriptionResponse> {
    Ok(whisper_cpp(app, request, profile, false).await?.0)
}

/// One spoken word and when it was said, in milliseconds from the start of
/// the audio. `text` keeps whisper's leading space and attached punctuation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedWord {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// Transcribes like `transcribe_with_whisper_cpp` and also says when each word
/// was spoken. The words are empty when whisper's timings cannot be read.
pub async fn transcribe_with_word_times(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
    profile: &RuntimeProfile,
) -> Result<(TranscriptionResponse, Vec<TimedWord>)> {
    whisper_cpp(app, request, profile, true).await
}

/// Reads whisper.cpp's full JSON output (`-ojf`) into words, moved later by
/// `offset_ms`. Tokens are joined into words: a token starting with a space
/// starts a word, anything else (punctuation, the rest of a word) joins it.
/// `None` when the output is unreadable or a token holds a broken character,
/// which happens when a non-Latin letter is split across tokens.
pub fn read_word_times(json: &str, offset_ms: u64) -> Option<Vec<TimedWord>> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut words: Vec<TimedWord> = Vec::new();
    for segment in value.get("transcription")?.as_array()? {
        for token in segment.get("tokens")?.as_array()? {
            let text = token.get("text")?.as_str()?;
            // Whisper's own markers, such as "[_BEG_]" and "[_TT_328]".
            if text.is_empty() || (text.starts_with("[_") && text.ends_with(']')) {
                continue;
            }
            if text.contains('\u{FFFD}') {
                return None;
            }
            let offsets = token.get("offsets")?;
            let from = offsets.get("from")?.as_u64()? + offset_ms;
            let to = offsets.get("to")?.as_u64()? + offset_ms;
            match words.last_mut() {
                Some(word) if !text.starts_with(' ') => {
                    word.text.push_str(text);
                    word.end_ms = word.end_ms.max(to);
                }
                _ => words.push(TimedWord { start_ms: from, end_ms: to.max(from), text: text.to_string() }),
            }
        }
    }
    Some(words)
}

/// Reads and deletes one `-ojf` output file.
fn take_word_times(path: &Path, offset_ms: u64) -> Option<Vec<TimedWord>> {
    let bytes = fs::read(path).ok();
    let _ = fs::remove_file(path);
    read_word_times(&String::from_utf8_lossy(&bytes?), offset_ms)
}

/// Which whisper-cli runs, named without its path, which may hold a user name.
fn whisper_cli_source(bin: &str) -> &'static str {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let own = crate::own_tools::is_own(bin);
    #[cfg(target_os = "windows")]
    let own = crate::binaries::resolve_binary_path(bin).is_some_and(|path| crate::windows_tools::own("whisper-cli") == Some(path));
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let own = false;

    if own {
        "Loudio's own"
    } else if snap_name_for(bin).is_some() {
        "snap"
    } else {
        "installed"
    }
}

async fn whisper_cpp(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
    profile: &RuntimeProfile,
    timed: bool,
) -> Result<(TranscriptionResponse, Vec<TimedWord>)> {
    // Before the model, which is not worth its download without an engine.
    let whisper_cli = known_whisper_cli(request.settings.manual_engine_path.as_deref())
        .await
        .ok_or_else(|| {
            anyhow!("The speech engine is not installed. Open Help > System Readiness to set it up.")
        })?;
    let model = model_name(&request.settings, profile);
    let mut reported: Option<u64> = None;
    let model_path = ensure_ggml_model(app, &model, |event| match event {
        crate::download::DownloadEvent::Progress { received, total } => {
            let Some(total) = total.filter(|&total| total > 0) else {
                return;
            };
            let percent = received * 100 / total;
            if reported != Some(percent) {
                reported = Some(percent);
                emit_transcription_progress(
                    app,
                    None,
                    format!(
                        "Downloading the {model} speech model (one time): {} of {} MB ({percent}%)",
                        received / 1_000_000,
                        total / 1_000_000
                    ),
                    false,
                    false,
                );
            }
        }
        crate::download::DownloadEvent::Retrying { wait_secs } => emit_transcription_progress(
            app,
            None,
            format!("Connection lost. Resuming the download in {wait_secs} s…"),
            false,
            false,
        ),
    })
    .await?;

    let original = Path::new(&request.audio_path);
    let converted = converted_for_engine(original, &work_dir(app)?).await?;
    let audio = converted.as_ref().map_or(original, |wav| wav.0.as_path());
    let workspace = prepare_engine_workspace(app, &whisper_cli, audio, &model_path)?;
    let _staged = workspace.staged.then(|| Scratch(workspace.audio.clone()));

    if let Some(parent) = workspace.output_root.parent() {
        fs::create_dir_all(parent)?;
    }

    // Everything but the input and output names, which differ between one run
    // over the whole recording and one run over its phrases.
    let mut args: Vec<String> = vec![
        "-m".into(),
        workspace.model.to_string_lossy().to_string(),
        "-otxt".into(),
    ];
    if timed {
        args.push("-ojf".into());
    }

    // Passed unconditionally, including the literal "auto".
    //
    // whisper.cpp documents `-l` as defaulting to **en**, not to auto-detect, so
    // omitting the flag does not mean "work it out" — it asserts the audio is
    // English. The model then decodes Hindi (or any other language) *as* English
    // and emits an English translation, which is why Transcribe silently behaved
    // like Translate for every non-English speaker. "auto" is a value the flag
    // accepts, so the fix is to stop treating it as "no flag".
    args.push("-l".into());
    args.push(language_to_hear(&request.settings).to_string());

    // Whisper's translate task only ever targets English; the model has no
    // other translation direction. Transcribe keeps the spoken language.
    if request.settings.task == "translate" {
        args.push("-tr".into());
    }

    // Beam size and temperature were only ever passed to the Python fallback,
    // so the Advanced sliders did nothing for the default engine.
    args.push("-bs".into());
    args.push(request.settings.beam_size.to_string());
    args.push("-tp".into());
    args.push(request.settings.temperature.to_string());

    // Bias decoding toward the user's domain terms. --carry-initial-prompt
    // reapplies it to every window; without it only the first ~30s benefits,
    // which is useless for a long dictation.
    if let Some(prompt) = crate::vocabulary::build_initial_prompt(
        &request.settings.custom_vocabulary,
        &request.settings.learned_terms,
    ) {
        args.push("--prompt".into());
        args.push(prompt);
        args.push("--carry-initial-prompt".into());
    }

    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: "info".into(),
            scope: "transcribe".into(),
            message: "Speech engine".into(),
            fields: serde_json::json!({ "whisperCli": whisper_cli_source(&whisper_cli) }),
        },
    );
    let started = Instant::now();

    let mut heard = hear(&whisper_cli, &args, &workspace, &request.settings).await.inspect_err(|_| forget_whisper_cli())?;
    #[cfg(desktop)]
    if let Some(again) = hear_again(app, &whisper_cli, &args, &workspace, &request.settings, &heard).await {
        heard = again;
    }
    if !heard.corrected.is_empty() {
        crate::diagnostics::record(
            app,
            &crate::diagnostics::DiagnosticEvent {
                level: "info".into(),
                scope: "transcribe".into(),
                message: "Auto Detect guessed a language you do not speak, or was unsure; heard again".into(),
                fields: serde_json::json!({
                    "guesses": heard.corrected.iter().map(|(code, p)| format!("{code} ({p:.2})")).collect::<Vec<_>>(),
                    "used": heard.language,
                }),
            },
        );
    }
    let Heard { text, language, words, .. } = heard;
    let elapsed = started.elapsed().as_millis();

    // The prompt only raises the odds; confirmed corrections are exact.
    let text = crate::vocabulary::prepare_text(&text, &request.settings);

    let response = TranscriptionResponse {
        text,
        // On auto, report what the engine actually settled on rather than
        // nothing — that is the only way a user can tell a mis-detection apart
        // from a bad transcript.
        language_detected: language,
        elapsed_ms: elapsed,
        model_used: format!("whisper.cpp:{model}"),
        said: String::new(),
    };
    Ok((response, words))
}

/// What whisper.cpp is told of the language. Auto Detect is left out for a
/// person who speaks one: any other guess was thrown out for that one anyway,
/// after a faint recording heard in the wrong language had kept the engine
/// repeating itself for minutes, and guessing takes as long as a short dictation.
fn language_to_hear(settings: &AppSettings) -> &str {
    match settings.spoken_languages.as_slice() {
        [only] if settings.language == "auto" => only,
        _ => &settings.language,
    }
}

/// Runs the engine over the recording once.
async fn hear(
    whisper_cli: &str,
    args: &[String],
    workspace: &EngineWorkspace,
    settings: &AppSettings,
) -> Result<Heard> {
    let language = language_to_hear(settings);
    // With Auto Detect, each phrase is heard in its own language; see
    // `phrases`. Translation always produces English, so it gains nothing.
    if language == "auto" && settings.task != "translate" {
        let work = workspace
            .output_root
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        match transcribe_per_phrase(whisper_cli, args, &workspace.audio, &work, &settings.spoken_languages).await {
            Ok(Some(heard)) => return Ok(heard),
            Ok(None) => {}
            Err(error) => eprintln!("Phrase-by-phrase transcription failed, using one pass: {error:#}"),
        }
    }

    let mut whole_args: Vec<String> = vec![
        "-f".into(),
        workspace.audio.to_string_lossy().to_string(),
        "-of".into(),
        workspace.output_root.to_string_lossy().to_string(),
    ];
    whole_args.extend_from_slice(args);
    let spoken: &[String] = if language == "auto" { &settings.spoken_languages } else { &[] };
    let mut heard = transcribe_whole(whisper_cli, &whole_args, &workspace.output_root, spoken).await?;
    if language != "auto" {
        heard.language = Some(language.to_string());
    }
    Ok(heard)
}

/// Runs the engine a second time without the Dictionary, when somebody spoke
/// and hardly any text came back. Given a vocabulary, Whisper sometimes writes
/// one entry ("(PoA)") in place of 18 s of speech, which is then dropped as
/// made up and the words are lost. `None` when the first try stands.
#[cfg(desktop)]
async fn hear_again(
    app: &tauri::AppHandle,
    whisper_cli: &str,
    args: &[String],
    workspace: &EngineWorkspace,
    settings: &AppSettings,
    first: &Heard,
) -> Option<Heard> {
    use crate::speech::{is_too_little, letters_said};

    let plain = without_prompt(args)?;
    let samples = crate::wav::read_mono_16k(&workspace.audio).ok()?;
    // The sound's whole length first: it costs nothing, and is nearly always
    // enough to see that all is well.
    if !is_too_little(&first.text, samples.len() as f32 / 16_000.0) {
        return None;
    }
    let spoken = tauri::async_runtime::spawn_blocking(move || crate::notes::spoken_seconds(&samples)).await.ok()?;
    if !is_too_little(&first.text, spoken) {
        return None;
    }
    let again = hear(whisper_cli, &plain, workspace, settings).await.ok()?;
    let (before, after) = (letters_said(&first.text), letters_said(&again.text));
    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: "info".into(),
            scope: "transcribe".into(),
            message: "Little text came back for the speech there was; heard again without the Dictionary".into(),
            fields: serde_json::json!({ "spokenSeconds": spoken, "lettersBefore": before, "lettersAfter": after }),
        },
    );
    (after > before).then_some(again)
}

/// `args` without the Dictionary, or `None` when it was not given.
#[cfg(desktop)]
fn without_prompt(args: &[String]) -> Option<Vec<String>> {
    let at = args.iter().position(|arg| arg == "--prompt")?;
    let rest = args.iter().skip(at + 2).filter(|arg| *arg != "--carry-initial-prompt");
    Some(args[..at].iter().chain(rest).cloned().collect())
}

/// Transcribes the recording in one run (`args` names the input and output),
/// and again in the main language when Auto Detect guessed one the person does
/// not speak. `spoken` is empty unless Auto Detect is on.
async fn transcribe_whole(
    whisper_cli: &str,
    args: &[String],
    output_root: &Path,
    spoken: &[String],
) -> Result<Heard> {
    let (_stdout, stderr) = run_command(whisper_cli, args).await?;
    let mut language = parse_detected_language(&stderr);
    let mut corrected = Vec::new();
    if let Some(guess) = detections(&stderr).into_iter().next() {
        if let Some(main) = language_to_redo(&guess, spoken) {
            run_command(whisper_cli, &with_language(args, main)).await?;
            language = Some(main.to_string());
            corrected.push(guess);
        }
    }
    let txt_path = output_root.with_extension("txt");
    let text = fs::read_to_string(&txt_path)
        .with_context(|| format!("Missing transcription output file: {}", txt_path.display()))?;
    let _ = fs::remove_file(&txt_path);
    let words = if args.iter().any(|arg| arg == "-ojf") {
        take_word_times(&output_root.with_extension("json"), 0).unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(Heard { text, language, words, corrected })
}

/// What one whisper.cpp transcription produced.
struct Heard {
    text: String,
    /// The language the text is in, as far as is known.
    language: Option<String>,
    words: Vec<TimedWord>,
    /// Auto Detect's guesses that were thrown out, with how sure it was.
    corrected: Vec<(String, f32)>,
}

/// Every auto-detect line whisper.cpp printed, in order (one per input file):
/// `auto-detected language: ko (p = 0.420259)`.
fn detections(output: &str) -> Vec<(String, f32)> {
    let marker = "auto-detected language: ";
    output
        .lines()
        .filter_map(|line| {
            let rest = &line[line.find(marker)? + marker.len()..];
            let code: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            let p = rest.split("p = ").nth(1)?.trim_end_matches(')').trim().parse().ok()?;
            (!code.is_empty()).then_some((code, p))
        })
        .collect()
}

/// How sure Auto Detect must be of one of the person's other languages for it
/// to stand. Their main language always stands: correct English is sometimes
/// detected at p = 0.17 in a noisy room.
const OTHER_LANGUAGE_MIN_P: f32 = 0.5;

/// The language to transcribe in again when Auto Detect's guess is not one the
/// person speaks, or is one of their other languages but unsure. Tested on
/// short English clips made quiet or noisy: every wrong guess (Korean,
/// Japanese, Malay, Hindi...) had p below 0.59.
fn language_to_redo<'a>(guess: &(String, f32), spoken: &'a [String]) -> Option<&'a str> {
    let main = spoken.first()?;
    if &guess.0 == main {
        return None;
    }
    let stands = spoken.contains(&guess.0) && guess.1 >= OTHER_LANGUAGE_MIN_P;
    (!stands).then_some(main.as_str())
}

/// `args` with `-l` set to `language`.
fn with_language(args: &[String], language: &str) -> Vec<String> {
    let mut args = args.to_vec();
    match args.iter().position(|arg| arg == "-l") {
        Some(index) if index + 1 < args.len() => args[index + 1] = language.to_string(),
        _ => args.extend(["-l".to_string(), language.to_string()]),
    }
    args
}

/// Transcribes each phrase of `audio` separately, in one whisper.cpp run, and
/// joins the text. `None` when there is only one phrase or the audio cannot be
/// read here: the caller then transcribes the recording whole.
async fn transcribe_per_phrase(
    whisper_cli: &str,
    engine_args: &[String],
    audio: &Path,
    work: &Path,
    spoken: &[String],
) -> Result<Option<Heard>> {
    let mut scratch: Vec<PathBuf> = Vec::new();
    let result = per_phrase_run(whisper_cli, engine_args, audio, work, spoken, &mut scratch).await;
    for path in scratch {
        let _ = fs::remove_file(path);
    }
    result
}

async fn per_phrase_run(
    whisper_cli: &str,
    engine_args: &[String],
    audio: &Path,
    work: &Path,
    spoken: &[String],
    scratch: &mut Vec<PathBuf>,
) -> Result<Option<Heard>> {
    let id = Uuid::new_v4();
    let Ok(samples) = crate::wav::read_mono_16k(audio) else {
        return Ok(None);
    };

    let pieces = crate::phrases::split_at_pauses(&samples);
    if pieces.len() < 2 {
        return Ok(None);
    }

    // whisper.cpp names each result after its input: `<input>.txt`.
    let mut args: Vec<String> = Vec::new();
    let mut inputs: Vec<String> = Vec::new();
    let mut outputs: Vec<PathBuf> = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let path = work.join(format!("phrase-{id}-{index}.wav"));
        crate::wav::write_mono_16k(&path, &samples[piece.clone()])?;
        let output = PathBuf::from(format!("{}.txt", path.display()));
        scratch.push(path.clone());
        scratch.push(output.clone());
        outputs.push(output);
        args.push("-f".into());
        args.push(path.to_string_lossy().to_string());
        inputs.push(path.to_string_lossy().to_string());
    }
    let mut engine: Vec<String> = engine_args.to_vec();
    if let Some(context) = crate::phrases::audio_context_for(&pieces) {
        engine.push("-ac".into());
        engine.push(context.to_string());
        // Every phrase fits one window, so one pass each, without timestamps:
        // with them Whisper sometimes loops on a Hindi phrase ("तो तो तो…").
        // Word timings come separately. A longer phrase keeps them, to move
        // from one 30 s window to the next at a word boundary.
        engine.push("-nt".into());
    }
    args.extend(engine.iter().cloned());

    let timed = engine_args.iter().any(|arg| arg == "-ojf");
    let (_stdout, stderr) = run_command(whisper_cli, &args).await?;

    // Phrases heard in a language the person does not speak are heard again
    // in their main one, together in one more run that rewrites their files.
    let guesses = detections(&stderr);
    let mut languages: Vec<Option<String>> = guesses.iter().map(|(code, _)| Some(code.clone())).collect();
    let mut corrected = Vec::new();
    if guesses.len() == inputs.len() {
        let mut again: Vec<String> = Vec::new();
        let mut main = None;
        for (index, guess) in guesses.iter().enumerate() {
            if let Some(language) = language_to_redo(guess, spoken) {
                again.extend(["-f".to_string(), inputs[index].clone()]);
                languages[index] = Some(language.to_string());
                corrected.push(guess.clone());
                main = Some(language);
            }
        }
        if let Some(main) = main {
            again.extend(with_language(&engine, main));
            run_command(whisper_cli, &again).await?;
        }
    }
    let mut text = Vec::new();
    let mut words = Vec::new();
    for (output, piece) in outputs.iter().zip(&pieces) {
        text.push(
            fs::read_to_string(output)
                .with_context(|| format!("Missing transcription output file: {}", output.display()))?,
        );
        if timed {
            // Beside `<input>.txt`, whisper writes `<input>.json`.
            let json = output.with_extension("json");
            scratch.push(json.clone());
            let offset_ms = (piece.start as u64 * 1000) / 16_000;
            words.extend(take_word_times(&json, offset_ms).unwrap_or_default());
        }
    }
    let language = languages.into_iter().flatten().next().or_else(|| parse_detected_language(&stderr));
    Ok(Some(Heard { text: text.join(" "), language, words, corrected }))
}

/// Pulls the language code out of whisper.cpp's auto-detect line, which looks
/// like `whisper_full_with_state: auto-detected language: hi (p = 0.96)`.
///
/// Returns `None` when the line is absent, so a change in whisper.cpp's output
/// degrades to "unknown" rather than to a wrong answer.
fn parse_detected_language(output: &str) -> Option<String> {
    let marker = "auto-detected language: ";
    let start = output.find(marker)? + marker.len();
    let rest = &output[start..];

    let code: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();

    (!code.is_empty()).then_some(code)
}

pub async fn transcribe_with_python(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
    profile: &RuntimeProfile,
) -> Result<TranscriptionResponse> {
    let python_bin = ensure_python_whisper_runtime(app)
        .await
        .context("Python Whisper runtime is not ready")?;

    let model = model_name(&request.settings, profile);
    let run_id = Uuid::new_v4().to_string();
    let output_dir = runtime_dir(app)?.join("output").join(&run_id);
    fs::create_dir_all(&output_dir)?;

    let mut args = vec![
        // Unbuffered: python block-buffers stdout when it is a pipe, so without
        // this the `--verbose` segments only arrive in 8 KB bursts and the UI
        // shows no progress for the whole run.
        "-u".into(),
        "-m".into(),
        "whisper".into(),
        request.audio_path.clone(),
        "--model".into(),
        model.clone(),
        "--output_format".into(),
        "txt".into(),
        "--output_dir".into(),
        output_dir.to_string_lossy().to_string(),
        "--task".into(),
        request.settings.task.clone(),
        "--temperature".into(),
        request.settings.temperature.to_string(),
        "--beam_size".into(),
        request.settings.beam_size.to_string(),
        "--fp16".into(),
        "False".into(),
        "--verbose".into(),
        "True".into(),
    ];

    // Deliberately *not* mirroring the whisper.cpp branch above, which has to
    // pass "auto" explicitly. openai-whisper's `--language` defaults to None,
    // which already means auto-detect, and it rejects "auto" as a language name.
    // The two engines disagree on how auto is expressed; only their behaviour
    // has to match.
    if request.settings.language != "auto" {
        args.push("--language".into());
        args.push(request.settings.language.clone());
    }

    // Same biasing as the whisper.cpp path, so switching engines does not
    // silently change how domain terms are transcribed.
    if let Some(prompt) = crate::vocabulary::build_initial_prompt(
        &request.settings.custom_vocabulary,
        &request.settings.learned_terms,
    ) {
        args.push("--initial_prompt".into());
        args.push(prompt);
    }

    let mut child = quiet_command(&python_bin)
        .args(&args)
        // Whisper's own model cache lives here; keep it stable across runs.
        .env("PYTHONUNBUFFERED", "1")
        .stdout(std::process::Stdio::piped())
        // Captured rather than inherited: in a packaged build there is no
        // terminal attached, so an inherited stderr silently discards the very
        // message explaining why the fallback failed.
        .stderr(std::process::Stdio::piped())
        // Do not leave a multi-gigabyte whisper process running after the app
        // window goes away.
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("Failed to launch command: {python_bin}"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Failed to capture python whisper stdout"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| anyhow!("Failed to capture python whisper stderr"))?;

    // Drain stderr concurrently so a chatty run (pip/torch/ffmpeg warnings)
    // cannot fill the pipe buffer and deadlock the child.
    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut collected = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            collected.push_str(&line);
            collected.push('\n');
        }
        collected
    });

    let mut reader = BufReader::new(stdout).lines();
    let started = Instant::now();
    let mut partial = String::new();

    while let Some(line) = reader
        .next_line()
        .await
        .context("Failed reading whisper output")?
    {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        partial.push_str(trimmed);
        partial.push('\n');

        emit_transcription_progress(
            app,
            Some(partial.clone()),
            format!("Transcribing… {trimmed}"),
            false,
            false,
        );
    }

    let status = child
        .wait()
        .await
        .context("Failed waiting for python whisper process")?;
    let stderr_output = stderr_task.await.unwrap_or_default();

    if !status.success() {
        let detail = stderr_output
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("no error output captured");
        return Err(anyhow!(
            "Python Whisper process exited with status {status}: {detail}"
        ));
    }

    let elapsed = started.elapsed().as_millis();

    let stem = std::path::PathBuf::from(&request.audio_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or_else(|| anyhow!("Invalid audio file path"))?;

    let txt_path = output_dir.join(format!("{stem}.txt"));
    let text = if txt_path.exists() {
        fs::read_to_string(&txt_path).with_context(|| {
            format!(
                "Unable to read transcription output: {}",
                txt_path.display()
            )
        })?
    } else {
        let first_txt = fs::read_dir(&output_dir)
            .with_context(|| {
                format!(
                    "Unable to inspect output directory: {}",
                    output_dir.display()
                )
            })?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "txt"))
            .ok_or_else(|| anyhow!("No transcript file produced by Whisper"))?;

        fs::read_to_string(&first_txt).with_context(|| {
            format!(
                "Unable to read transcription output: {}",
                first_txt.display()
            )
        })?
    };

    let _ = fs::remove_dir_all(&output_dir);

    // Applied on both engine paths, so corrections hold regardless of which
    // engine ran.
    let text = crate::vocabulary::prepare_text(&text, &request.settings);

    Ok(TranscriptionResponse {
        text,
        language_detected: if request.settings.language == "auto" {
            None
        } else {
            Some(request.settings.language.clone())
        },
        elapsed_ms: elapsed,
        model_used: format!("openai-whisper:{model}"),
        said: String::new(),
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn one_spoken_language_is_not_guessed() {
        let with = |language: &str, spoken: &[&str]| {
            let mut settings = crate::models::AppSettings::defaults();
            settings.language = language.into();
            settings.spoken_languages = spoken.iter().map(|code| code.to_string()).collect();
            settings
        };
        assert_eq!(super::language_to_hear(&with("auto", &["en"])), "en");
        assert_eq!(super::language_to_hear(&with("auto", &["en", "hi"])), "auto");
        assert_eq!(super::language_to_hear(&with("auto", &[])), "auto");
        assert_eq!(super::language_to_hear(&with("fr", &["en"])), "fr");
    }

    #[test]
    fn auto_detect_keeps_to_the_languages_spoken() {
        let stderr = "main: processing 'a.wav'\nwhisper_full_with_state: auto-detected language: ko (p = 0.420259)\n\
            main: processing 'b.wav'\nwhisper_full_with_state: auto-detected language: en (p = 0.969999)\n";
        assert_eq!(super::detections(stderr), vec![("ko".to_string(), 0.420259), ("en".to_string(), 0.969999)]);

        let spoken = vec!["en".to_string(), "hi".to_string()];
        let redo = |code: &str, p: f32| super::language_to_redo(&(code.to_string(), p), &spoken);
        // A language not spoken, however sure.
        assert_eq!(redo("ko", 0.42), Some("en"));
        assert_eq!(redo("ms", 0.95), Some("en"));
        // The main language always stands, even unsure.
        assert_eq!(redo("en", 0.17), None);
        // Another spoken language stands only when sure.
        assert_eq!(redo("hi", 0.26), Some("en"));
        assert_eq!(redo("hi", 0.8), None);
        // No list: Auto Detect as it was.
        assert_eq!(super::language_to_redo(&("ko".to_string(), 0.4), &[]), None);

        let args: Vec<String> = ["-m", "model", "-l", "auto", "-bs", "5"].map(String::from).to_vec();
        assert_eq!(super::with_language(&args, "en")[3], "en");
    }

    #[test]
    fn the_second_try_leaves_out_only_the_dictionary() {
        let args = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<String>>();
        let given = args(&["-l", "en", "--prompt", "Technical vocabulary: PoA.", "--carry-initial-prompt", "-ojf"]);
        assert_eq!(without_prompt(&given), Some(args(&["-l", "en", "-ojf"])));
        assert_eq!(without_prompt(&args(&["-l", "en"])), None);
    }

    #[test]
    fn whisper_tokens_are_joined_into_timed_words() {
        // Trimmed from whisper-cli -ojf output.
        let json = r#"{"transcription":[{"tokens":[
            {"text":"[_BEG_]","offsets":{"from":0,"to":0}},
            {"text":" \"","offsets":{"from":50,"to":70}},
            {"text":"Hello","offsets":{"from":70,"to":460}},
            {"text":" going","offsets":{"from":2000,"to":2320}},
            {"text":"?","offsets":{"from":2590,"to":2660}},
            {"text":" It","offsets":{"from":2660,"to":2820}},
            {"text":"[_TT_328]","offsets":{"from":6560,"to":6560}}
        ]}]}"#;
        let words = super::read_word_times(json, 1_000).unwrap();
        let summary: Vec<(u64, u64, &str)> =
            words.iter().map(|word| (word.start_ms, word.end_ms, word.text.as_str())).collect();
        assert_eq!(summary, vec![(1_050, 1_460, " \"Hello"), (3_000, 3_660, " going?"), (3_660, 3_820, " It")]);
        // A letter split across tokens cannot be timed reliably.
        let broken = r#"{"transcription":[{"tokens":[{"text":" �","offsets":{"from":0,"to":10}}]}]}"#;
        assert_eq!(super::read_word_times(broken, 0), None);
    }

    #[tokio::test]
    async fn only_files_the_engine_cannot_read_must_be_converted() {
        let work = std::env::temp_dir().join(format!("loudio-convert-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&work).unwrap();
        // None of these hold sound, so ffmpeg, where there is one, fails on them.
        let file = |name: &str| {
            let path = work.join(name);
            std::fs::write(&path, b"not sound").unwrap();
            path
        };
        for name in ["a.wav", "b.WAV", "c.mp3", "d.flac", "e.ogg"] {
            assert!(super::converted_for_engine(&file(name), &work).await.unwrap().is_none(), "{name}");
        }
        for name in ["f.m4a", "g.aac", "h"] {
            assert!(super::converted_for_engine(&file(name), &work).await.is_err(), "{name}");
        }
        // Nothing half-made is left behind.
        assert_eq!(std::fs::read_dir(&work).unwrap().count(), 8);
        std::fs::remove_dir_all(&work).unwrap();
    }

    /// Runs the real engine on files as phones record them; skipped unless asked for:
    /// `LOUDIO_TEST_MODEL=<ggml model> LOUDIO_TEST_CLIPS=<m4a,ogg,...> cargo test --lib -- --ignored phone`
    #[tokio::test]
    #[ignore = "needs ffmpeg, whisper-cli, a model and clips"]
    async fn phone_recordings_are_heard() {
        let model = std::env::var("LOUDIO_TEST_MODEL").expect("LOUDIO_TEST_MODEL");
        let clips = std::env::var("LOUDIO_TEST_CLIPS").expect("LOUDIO_TEST_CLIPS");
        let work = std::env::temp_dir().join(format!("loudio-phone-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&work).unwrap();
        for clip in clips.split(',') {
            let root = work.join("out");
            let wav = super::converted_for_engine(std::path::Path::new(clip), &work).await.unwrap();
            let audio = wav.as_ref().map_or(std::path::Path::new(clip), |wav| wav.0.as_path());
            let args: Vec<String> = vec![
                "-f".into(), audio.to_string_lossy().to_string(),
                "-of".into(), root.to_string_lossy().to_string(),
                "-m".into(), model.clone(), "-otxt".into(), "-l".into(), "en".into(),
            ];
            let heard = super::transcribe_whole("whisper-cli", &args, &root, &[]).await.unwrap();
            println!("{clip}: {}", heard.text.trim());
            assert!(!heard.text.trim().is_empty());
        }
        assert_eq!(std::fs::read_dir(&work).unwrap().count(), 0);
        std::fs::remove_dir_all(&work).unwrap();
    }

    /// Runs the real engine on short clips; skipped unless asked for:
    /// `LOUDIO_TEST_MODEL=<ggml model> LOUDIO_TEST_CLIPS=<wav,wav,...> cargo test --lib -- --ignored short`
    #[tokio::test]
    #[ignore = "needs whisper-cli, a model and clips"]
    async fn short_dictations_stay_in_the_languages_spoken() {
        let model = std::env::var("LOUDIO_TEST_MODEL").expect("LOUDIO_TEST_MODEL");
        let clips = std::env::var("LOUDIO_TEST_CLIPS").expect("LOUDIO_TEST_CLIPS");
        let work = std::env::temp_dir().join(format!("loudio-short-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&work).unwrap();
        let spoken = vec!["en".to_string(), "hi".to_string()];
        for clip in clips.split(',') {
            let root = work.join("out");
            let args: Vec<String> = vec![
                "-f".into(), clip.into(), "-of".into(), root.to_string_lossy().to_string(),
                "-m".into(), model.clone(), "-otxt".into(), "-l".into(), "auto".into(),
            ];
            let heard = super::transcribe_whole("whisper-cli", &args, &root, &spoken).await.unwrap();
            println!("{clip}: {:?} corrected {:?}: {}", heard.language, heard.corrected, heard.text.trim());
        }
    }

    /// Runs the real engine; skipped unless asked for:
    /// `LOUDIO_TEST_MODEL=<ggml model> LOUDIO_TEST_CLIP=<wav> cargo test --lib -- --ignored phrase`
    #[tokio::test]
    #[ignore = "needs whisper-cli, a model and a clip"]
    async fn phrase_by_phrase_transcription_runs_the_real_engine() {
        let model = std::env::var("LOUDIO_TEST_MODEL").expect("LOUDIO_TEST_MODEL");
        let clip = std::env::var("LOUDIO_TEST_CLIP").expect("LOUDIO_TEST_CLIP");
        let work = std::env::temp_dir().join(format!("loudio-phrases-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&work).unwrap();
        let mut args: Vec<String> =
            vec!["-m".into(), model, "-otxt".into(), "-l".into(), "auto".into()];
        // The vocabulary prompt, as Loudio passes it, when one is given.
        if let Ok(prompt) = std::env::var("LOUDIO_TEST_PROMPT") {
            args.extend(["--prompt".into(), prompt, "--carry-initial-prompt".into()]);
        }

        let started = std::time::Instant::now();
        let result = super::transcribe_per_phrase("whisper-cli", &args, std::path::Path::new(&clip), &work, &["en".to_string(), "hi".to_string()])
            .await
            .unwrap();
        match result {
            Some(super::Heard { text, .. }) => println!(
                "{:.2}s: {}",
                started.elapsed().as_secs_f32(),
                crate::vocabulary::join_segments(&text)
            ),
            // No pause long enough: the caller transcribes it in one pass.
            None => println!("not split"),
        }
        assert!(std::fs::read_dir(&work).unwrap().next().is_none(), "pieces are cleaned up");
        std::fs::remove_dir_all(&work).ok();
    }
    use super::{is_whole, parse_detected_language, without_prompt};

    #[test]
    fn a_complete_model_needs_no_internet() {
        let small = crate::model_info::whisper_download_bytes("small");
        assert!(is_whole(487_601_967, small));
        assert!(!is_whole(1_000_000, small), "cut off, so the server is asked");
        assert!(is_whole(1_000_000, crate::model_info::whisper_download_bytes("my-own")));
    }

    #[test]
    fn reads_the_code_from_whispers_auto_detect_line() {
        let output = "whisper_full_with_state: auto-detected language: hi (p = 0.962753)\n";
        assert_eq!(parse_detected_language(output), Some("hi".to_string()));
    }

    #[test]
    fn handles_hyphenated_codes() {
        let output = "auto-detected language: zh-tw (p = 0.51)";
        assert_eq!(parse_detected_language(output), Some("zh-tw".to_string()));
    }

    /// A missing or reworded line must not become a confident wrong answer.
    #[test]
    fn returns_none_when_the_line_is_absent() {
        assert_eq!(parse_detected_language(""), None);
        assert_eq!(parse_detected_language("loading model..."), None);
        assert_eq!(parse_detected_language("auto-detected language:  "), None);
    }
}
