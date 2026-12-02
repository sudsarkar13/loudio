//! whisper.cpp linked into the app, for Android, which cannot start separate
//! programs. Nothing here needs `whisper-cli`, `curl` or `ffmpeg`.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};

use anyhow::{anyhow, bail, Context, Result};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{
    models::{AppSettings, RuntimeProfile, TranscriptionRequest, TranscriptionResponse},
    paths::runtime_dir,
    process::emit_transcription_progress,
    transcription::model_name,
};

/// Phones slow down rather than speed up beyond their few fast cores.
const MAX_THREADS: usize = 4;

/// The model stays loaded between recordings; reading it again each time costs
/// more than transcribing a short clip.
static LOADED: Mutex<Option<(PathBuf, Arc<WhisperContext>)>> = Mutex::new(None);

pub async fn transcribe(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
    profile: &RuntimeProfile,
) -> Result<TranscriptionResponse> {
    let app = app.clone();
    let request = request.clone();
    let model = model_name(&request.settings, profile);

    tauri::async_runtime::spawn_blocking(move || run(&app, &request, &model))
        .await
        .map_err(|error| anyhow!("Transcription stopped unexpectedly: {error}"))?
}

fn run(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
    model: &str,
) -> Result<TranscriptionResponse> {
    let model_path = ensure_model(app, model)?;
    let samples = crate::wav::read_mono_16k(Path::new(&request.audio_path))?;
    if samples.is_empty() {
        bail!("The recording is empty.");
    }

    emit_transcription_progress(app, None, "Transcribing on this device…", false, false);
    let started = Instant::now();
    let (text, language_detected) = recognise(&model_path, &samples, &request.settings)?;

    Ok(TranscriptionResponse {
        text,
        language_detected,
        elapsed_ms: started.elapsed().as_millis(),
        model_used: format!("whisper.cpp:{model}"),
    })
}

/// Turns 16 kHz mono samples into text with an already downloaded model. Also
/// what the dictation service calls, which has no app window.
pub fn recognise(
    model_path: &Path,
    samples: &[f32],
    settings: &AppSettings,
) -> Result<(String, Option<String>)> {
    // The engine is built for processors with these instructions. Without them it
    // would stop with an illegal-instruction crash rather than an error.
    #[cfg(target_arch = "aarch64")]
    if !(std::arch::is_aarch64_feature_detected!("dotprod")
        && std::arch::is_aarch64_feature_detected!("fp16"))
    {
        bail!("This phone's processor is too old for on-device speech recognition.");
    }

    let context = load(model_path)?;
    let mut state = context.create_state()?;

    let threads = thread_count(model_path);

    // Greedy rather than beam search: a phone has no time to spare for it.
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some(&settings.language));
    params.set_translate(settings.task == "translate");
    params.set_temperature(settings.temperature);
    params.set_n_threads(threads as i32);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    if let Some(prompt) = crate::vocabulary::build_initial_prompt(
        &settings.custom_vocabulary,
        &settings.learned_terms,
    ) {
        params.set_initial_prompt(&prompt.replace('\0', ""));
    }

    state.full(params, samples)?;

    let mut text = String::new();
    for index in 0..state.full_n_segments() {
        if let Some(segment) = state.get_segment(index) {
            text.push_str(&segment.to_str_lossy()?);
        }
    }
    let text = crate::vocabulary::apply_learned_terms(text.trim(), &settings.learned_terms);

    let language_detected = if settings.language == "auto" {
        whisper_rs::get_lang_str(state.full_lang_id_from_state()).map(str::to_string)
    } else {
        Some(settings.language.clone())
    };

    Ok((text, language_detected))
}

/// Debug builds read `threads.txt` from the app's data folder, to tune the
/// number of threads on a real phone without rebuilding.
fn thread_count(model_path: &Path) -> usize {
    #[cfg(debug_assertions)]
    {
        let data_dir = model_path.ancestors().nth(3);
        let requested = data_dir
            .and_then(|dir| fs::read_to_string(dir.join("threads.txt")).ok())
            .and_then(|text| text.trim().parse::<usize>().ok());
        if let Some(count) = requested.filter(|count| (1..=16).contains(count)) {
            return count;
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = model_path;

    let available = std::thread::available_parallelism().map_or(1, usize::from);
    fast_cores().unwrap_or(MAX_THREADS).clamp(1, available.min(MAX_THREADS))
}

/// Phones pair a few fast cores with several slow ones. Work spread over the slow
/// ones finishes later, not sooner: on one phone, 2 threads took 7 s and 8 took 9 s.
/// Counts the cores within 15 % of the fastest, and never fewer than two.
fn fast_cores() -> Option<usize> {
    let speeds: Vec<u64> = (0..32)
        .filter_map(|cpu| {
            fs::read_to_string(format!(
                "/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq"
            ))
            .ok()?
            .trim()
            .parse()
            .ok()
        })
        .collect();
    let fastest = *speeds.iter().max()?;
    let fast = speeds.iter().filter(|&&speed| speed * 100 >= fastest * 85).count();
    Some(fast.max(2))
}

fn load(model_path: &Path) -> Result<Arc<WhisperContext>> {
    let mut loaded = LOADED
        .lock()
        .map_err(|_| anyhow!("The speech model is in a bad state; restart Loudio."))?;
    if let Some((path, context)) = loaded.as_ref() {
        if path == model_path {
            return Ok(context.clone());
        }
    }

    // Free the previous model before reading another; phones have little spare.
    *loaded = None;
    let path = model_path
        .to_str()
        .ok_or_else(|| anyhow!("The model path is not valid text"))?;
    let context = Arc::new(
        WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .context("Could not load the speech model")?,
    );
    *loaded = Some((model_path.to_path_buf(), context.clone()));
    Ok(context)
}

/// Downloads the model once. It is renamed into place only after its size
/// matches, so a file under the final name is always complete.
fn ensure_model(app: &tauri::AppHandle, model: &str) -> Result<PathBuf> {
    // The name goes into a path and a URL.
    if model.is_empty()
        || !model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        bail!("Unknown model name: {model}");
    }

    let path = runtime_dir(app)?
        .join("models")
        .join(format!("ggml-{model}.bin"));
    if path.exists() {
        return Ok(path);
    }

    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{model}.bin");
    let mut response = ureq::get(&url)
        .call()
        .with_context(|| format!("Could not download the {model} model"))?;
    let total = response
        .body()
        .content_length()
        .ok_or_else(|| anyhow!("The server did not say how large the model is"))?;
    crate::disk::ensure_room_for(&path, total, &format!("the {model} whisper model"))?;

    let part = path.with_extension("bin.part");
    let mut file = fs::File::create(&part)?;
    let mut body = response.body_mut().as_reader();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut received = 0_u64;
    let mut reported = u64::MAX;

    loop {
        let count = body.read(&mut buffer).context("The model download broke off")?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        received += count as u64;

        let percent = received * 100 / total.max(1);
        if percent != reported {
            reported = percent;
            emit_transcription_progress(
                app,
                None,
                format!("Downloading the {model} model (one time): {percent}%"),
                false,
                false,
            );
        }
    }

    if received != total {
        let _ = fs::remove_file(&part);
        bail!("The model download is incomplete ({received} of {total} bytes). Try again.");
    }
    fs::rename(&part, &path)?;
    Ok(path)
}
