use tauri::AppHandle;

use crate::{
    binaries::{detect_ffmpeg_bin, detect_whisper_cli},
    models::{runtime_profiles, AppSettings, Engine},
    paths::{runtime_dir, settings_path},
    process::emit_runtime_bootstrap_progress,
    transcription::model_name,
};

/// The whisper.cpp model the saved settings ask for, if whisper.cpp is the
/// engine in use.
pub fn selected_ggml_model(app: &AppHandle) -> Option<String> {
    let settings = settings_path(app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .ok()?;
    let profile = runtime_profiles()
        .into_iter()
        .find(|profile| profile.id == settings.profile_id)?;
    matches!(profile.engine, Engine::WhisperCpp).then(|| model_name(&settings, &profile))
}

#[tauri::command]
pub async fn bootstrap_runtime(app: AppHandle) -> Result<String, String> {
    emit_runtime_bootstrap_progress(&app, 5, "Preparing runtime directories…", false);
    runtime_dir(&app).map_err(|e| e.to_string())?;

    // The engine is part of the Android app: there is nothing to install.
    if cfg!(target_os = "android") {
        emit_runtime_bootstrap_progress(&app, 100, "Ready.", true);
        return Ok("The speech engine is built in.".into());
    }

    // Nothing is downloaded unasked: the setup page offers it.
    emit_runtime_bootstrap_progress(&app, 0, "Looking for what Loudio needs…", false);
    let model = selected_ggml_model(&app);
    let ready = detect_ffmpeg_bin().await.is_some()
        && detect_whisper_cli(None).await.is_some()
        && model.is_none_or(|model| crate::transcription::has_ggml_model(&app, &model));
    let message = if ready {
        "Everything Loudio needs is here."
    } else {
        "Something Loudio needs is missing. Open Help > System Readiness to set it up."
    };
    emit_runtime_bootstrap_progress(&app, 100, message, true);
    Ok(message.into())
}
