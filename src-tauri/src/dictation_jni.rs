//! The one call the Android dictation service makes into Rust.
//!
//! The service runs without the app window, so it reads the saved settings
//! itself. Nothing said is ever written to a log.

use std::path::Path;

use anyhow::{bail, Context, Result};
use jni::{
    objects::{JClass, JFloatArray, JString},
    sys::jstring,
    JNIEnv,
};

use crate::models::{runtime_profiles, AppSettings};

/// Returns the text, or a message starting with `error:`. `data_dir` is the
/// app's own data folder; `samples` are 16 kHz mono.
#[no_mangle]
pub extern "system" fn Java_io_github_sudsarkar13_loudio_DictationEngine_transcribe<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    samples: JFloatArray<'local>,
) -> jstring {
    // A panic must not unwind into Java, which would take the whole app down.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(&mut env, &data_dir, &samples)
    }));
    let reply = match outcome {
        Ok(Ok(text)) => text,
        Ok(Err(error)) => format!("error:{error:#}"),
        Err(_) => "error:Transcription stopped unexpectedly.".to_string(),
    };

    env.new_string(reply)
        .map_or(std::ptr::null_mut(), |value| value.into_raw())
}

fn run(env: &mut JNIEnv<'_>, data_dir: &JString<'_>, samples: &JFloatArray<'_>) -> Result<String> {
    let data_dir: String = env.get_string(data_dir)?.into();
    let mut audio = vec![0.0_f32; usize::try_from(env.get_array_length(samples)?)?];
    env.get_float_array_region(samples, 0, &mut audio)?;
    if audio.is_empty() {
        bail!("Nothing was recorded.");
    }

    let data_dir = Path::new(&data_dir);
    let settings = load_settings(data_dir)?;
    let profile_model = runtime_profiles()
        .into_iter()
        .next()
        .context("No speech model is configured")?
        .model;
    let model = settings
        .custom_model
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or(profile_model, str::to_string);
    let model_path = data_dir
        .join("runtime/models")
        .join(format!("ggml-{model}.bin"));
    // Downloading from the service would leave the user waiting with no sign why.
    if !model_path.exists() {
        bail!("Open Loudio and record once to download the speech model.");
    }

    let (text, _) = crate::embedded_engine::recognise(&model_path, &audio, &settings)?;
    Ok(text)
}

/// The saved settings, or the defaults before anything was saved.
fn load_settings(data_dir: &Path) -> Result<AppSettings> {
    let raw = match std::fs::read_to_string(data_dir.join("settings.json")) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            r#"{"profileId":"recommended-local","customModel":null,"language":"auto",
                "task":"transcribe","autoCopy":false,"temperature":0.0,"beamSize":5,
                "manualEnginePath":null}"#
                .to_string()
        }
        Err(error) => return Err(error.into()),
    };
    serde_json::from_str(&raw).context("The saved settings could not be read")
}
