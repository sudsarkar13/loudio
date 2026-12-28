use std::fs;

use uuid::Uuid;

use crate::{
    models::{
        runtime_profiles, AppSettings, Engine, MicrophoneTranscriptionRequest, RuntimeProfile,
        TranscriptionRequest, TranscriptionResponse,
    },
    paths::{runtime_dir, settings_path, work_dir},
    process::{emit_transcription_progress, mime_type_to_extension},
    transcription::{transcribe_with_python, transcribe_with_whisper_cpp},
};

#[tauri::command]
pub fn get_runtime_profiles() -> Vec<RuntimeProfile> {
    runtime_profiles()
}

#[tauri::command]
pub fn load_settings(app: tauri::AppHandle) -> Result<Option<AppSettings>, String> {
    let path = settings_path(&app).map_err(|e| e.to_string())?;

    if !path.exists() {
        return Ok(None);
    }

    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let parsed = serde_json::from_str::<AppSettings>(&raw).map_err(|e| e.to_string())?;
    Ok(Some(parsed))
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, settings: AppSettings) -> Result<(), String> {
    let path = settings_path(&app).map_err(|e| e.to_string())?;
    let content = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(path, content).map_err(|e| {
        crate::diagnostics::say(&app, "error", "settings", format!("The settings could not be saved: {e}"), serde_json::Value::Null);
        e.to_string()
    })?;
    // The dictation switch takes effect as soon as it is saved.
    crate::dictation::apply_settings(&app, &settings);
    crate::rewrite::apply_settings(&app, &settings);
    #[cfg(desktop)]
    crate::tray::apply_settings(&app, &settings);
    Ok(())
}

/// Every model Loudio uses, for the help page.
#[tauri::command]
pub async fn models_info(app: tauri::AppHandle) -> Vec<crate::model_info::ModelInfo> {
    crate::model_info::list(&app).await
}

/// The only pages the app opens in the browser: About's links. A fixed list,
/// so the page can never make Loudio open anything else.
const LINKS: [&str; 4] = [
    "https://github.com/sudsarkar13/loudio",
    "https://sudeeptasarkar.in",
    "https://github.com/sudsarkar13",
    "https://www.linkedin.com/in/sudeepta-sarkar",
];

/// Opens one of `LINKS`, or a model's page, in the default browser.
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    if !LINKS.contains(&url.as_str()) && !crate::model_info::is_model_page(&url) {
        return Err("That link is not one Loudio opens.".into());
    }
    open_outside(&url)
}

/// Opens an address in the person's own browser. Only for one that was checked.
pub fn open_outside(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let opened = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let opened = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let opened = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let opened: std::io::Result<std::process::Child> =
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no browser"));
    opened.map(|_| ()).map_err(|error| error.to_string())
}

/// Downloads a model from the Models page.
#[tauri::command]
pub async fn models_install(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let install = crate::model_info::install(&app, &id);
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let install = crate::download::pause::named(id.clone(), install);
    let result = install.await;
    #[cfg(desktop)]
    crate::hindsight::fetched(&app, "download", &id, &result);
    result.map_err(|e| format!("{e:#}"))
}

/// Pauses a download started from the app. What arrived is kept.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[tauri::command]
pub fn download_pause(id: String) {
    crate::download::pause::pause(&id);
}

/// Stops a download and removes what it had received, or removes what a paused
/// one kept.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[tauri::command]
pub async fn download_cancel(app: tauri::AppHandle, id: String) -> Result<(), String> {
    crate::download::pause::pause(&id);
    // Nothing may still be writing when the files go.
    let mut stopped = false;
    for _ in 0..50 {
        if !crate::download::pause::running().iter().any(|(running, ..)| *running == id) {
            stopped = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    if !stopped {
        return Err("The download did not stop. Try again.".into());
    }
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    crate::model_info::discard_partial(&app, &id);
    Ok(())
}

/// Model downloads running now, and ones stopped partway.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[tauri::command]
pub fn download_status(app: tauri::AppHandle) -> Vec<crate::model_info::Download> {
    crate::model_info::downloads(&app)
}

/// This computer's memory and free disk, for the Models page.
#[tauri::command]
pub fn models_device(app: tauri::AppHandle) -> crate::model_info::Device {
    crate::model_info::device(&app)
}

/// Makes a model the one used for its kind, from the Models page.
#[tauri::command]
pub fn models_use(app: tauri::AppHandle, id: String) -> Result<(), String> {
    crate::model_info::choose(&app, &id).map_err(|e| format!("{e:#}"))
}

/// How long Chat lets a model that can think do so.
#[tauri::command]
pub fn models_thinking(app: tauri::AppHandle, level: String) -> Result<(), String> {
    crate::model_info::choose_thinking(&app, &level).map_err(|e| format!("{e:#}"))
}

/// Deletes a model from the Models page, to free space.
#[tauri::command]
pub async fn models_delete(app: tauri::AppHandle, id: String) -> Result<(), String> {
    crate::model_info::delete(&app, &id).await.map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn rewrite_status(app: tauri::AppHandle) -> crate::rewrite::RewriteStatus {
    crate::rewrite::status(&app).await
}

#[tauri::command]
pub async fn rewrite_install_engine(app: tauri::AppHandle) -> Result<(), String> {
    let result = crate::rewrite::install_engine(&app).await;
    #[cfg(desktop)]
    crate::hindsight::fetched(&app, "download", "llama.cpp", &result);
    result.map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub async fn rewrite_download_model(app: tauri::AppHandle) -> Result<(), String> {
    let download = crate::rewrite::download_model(&app);
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let download = crate::download::pause::named(
        format!("rewrite:{}", crate::rewrite::chosen_model(&app).id),
        download,
    );
    let result = download.await;
    #[cfg(desktop)]
    crate::hindsight::fetched(&app, "download", crate::rewrite::chosen_model(&app).id, &result);
    result.map_err(|e| format!("{e:#}"))?;
    // A rewriting tone may already be chosen: load the model now.
    if let Ok(settings) = settings_path(&app).and_then(|path| AppSettings::load_or_default(&path)) {
        crate::rewrite::apply_settings(&app, &settings);
    }
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TonePreview {
    exact: String,
    light: String,
    clearer: crate::rewrite::Attempt,
    shorter: crate::rewrite::Attempt,
}

/// Every tone applied to the same words, by the same code dictation uses.
#[tauri::command]
pub async fn preview_tones(app: tauri::AppHandle, text: String) -> Result<TonePreview, String> {
    let mut settings = settings_path(&app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .map_err(|e| format!("{e:#}"))?;
    let snippets = settings.snippets.clone();
    settings.cleanup_level = "exact".into();
    let exact = crate::vocabulary::finish_text(&text, &settings);
    settings.cleanup_level = "light".into();
    let base = crate::vocabulary::prepare_text(&text, &settings);
    let light = crate::vocabulary::apply_snippets(&base, &snippets);

    let mut clearer = crate::rewrite::preview(&app, &base, crate::rewrite::Style::Clearer).await;
    let mut shorter = crate::rewrite::preview(&app, &base, crate::rewrite::Style::Shorter).await;
    // As dictated: Exact and Light are punctuated by the model too. The
    // previews above loaded it.
    let (mut exact, mut light) = (exact, light);
    if settings.smart_punctuation {
        settings.cleanup_level = "exact".into();
        let exact_base = crate::vocabulary::prepare_text(&text, &settings);
        if let Some(punctuated) = punctuate_tone(&exact_base, "exact").await {
            exact = crate::vocabulary::apply_snippets(&punctuated, &snippets);
        }
        if let Some(punctuated) = punctuate_tone(&base, "light").await {
            light = crate::vocabulary::apply_snippets(&punctuated, &snippets);
        }
    }
    for attempt in [&mut clearer, &mut shorter] {
        if let Some(text) = attempt.text.as_mut() {
            // As dictated: the marks-only pass runs after the rewrite too.
            if settings.smart_punctuation {
                if let Some(punctuated) = crate::rewrite::punctuate(text).await {
                    *text = crate::vocabulary::finish_sentences(&punctuated);
                }
            }
            *text = crate::vocabulary::apply_snippets(text, &snippets);
        }
    }

    // The preview loaded the model; if no rewriting tone is chosen, free its
    // memory after a few idle minutes unless one is chosen meanwhile.
    let app_for_idle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(300)).await;
        let wanted = settings_path(&app_for_idle)
            .and_then(|path| AppSettings::load_or_default(&path))
            .is_ok_and(|saved| crate::rewrite::wanted(&app_for_idle, &saved));
        if !wanted {
            crate::rewrite::stop().await;
        }
    });
    Ok(TonePreview { exact, light, clearer, shorter })
}

/// The model's punctuation for a tone that keeps the words. Exact keeps
/// fillers the model drops, so its Light version is punctuated and the marks
/// are carried back onto the Exact words.
async fn punctuate_tone(text: &str, level: &str) -> Option<String> {
    if level == "exact" {
        let light = text.split('\n').map(crate::vocabulary::tidy_light).collect::<Vec<_>>().join("\n");
        let punctuated = crate::rewrite::punctuate(&light).await?;
        crate::vocabulary::transfer_punctuation(text, &punctuated)
    } else {
        crate::rewrite::punctuate(text).await
    }
}

/// The last steps for every desktop transcription: the rewrite the tone asks
/// for, when it can be trusted, then snippets.
async fn finish_response(
    app: &tauri::AppHandle,
    mut response: TranscriptionResponse,
    settings: &AppSettings,
    context_before: Option<&str>,
) -> TranscriptionResponse {
    // Every tone ends up punctuated: Clearer and Shorter by their rewrite, and
    // Exact, Light or a refused rewrite by a pass that may change only marks
    // and capitals. Without the model, the rules' punctuation stands.
    // A dictation that says a snippet's trigger is not reworded: the model
    // could change the trigger ("my work email address" to "my work email")
    // and the snippet would never be typed. It is still punctuated.
    let tone_started = std::time::Instant::now();
    response.text = crate::speech::without_sounds(&response.text);
    let says_snippet = crate::vocabulary::has_snippet_trigger(&response.text, &settings.snippets);
    if !says_snippet {
        response.said = response.text.clone();
    }
    let rewritten = match crate::rewrite::Style::from_level(&settings.cleanup_level) {
        Some(style) if !says_snippet => crate::rewrite::rewrite(app, &response.text, style, context_before).await,
        _ => None,
    };
    let rewrote = rewritten.is_some();
    let mut marks_pass = false;
    match rewritten {
        // The rewrite punctuates, but leaves out quotation and exclamation
        // marks; the marks-only pass adds them, without touching words. It is
        // a second model call, so only when the words suggest it.
        // A long dictation has been waited for once already.
        Some(text)
            if settings.smart_punctuation
                && crate::vocabulary::may_need_marks(&text)
                && !crate::rewrite::is_long(&text) =>
        {
            marks_pass = true;
            let punctuated = crate::rewrite::punctuate(&text).await.unwrap_or(text);
            response.text = crate::vocabulary::finish_sentences(&punctuated);
        }
        Some(text) if settings.smart_punctuation => {
            response.text = crate::vocabulary::finish_sentences(&text);
        }
        Some(text) => response.text = text,
        None if settings.smart_punctuation => {
            if let Some(punctuated) = punctuate_tone(&response.text, &settings.cleanup_level).await {
                response.text = punctuated;
            }
        }
        None => {}
    }
    response.text = crate::vocabulary::apply_snippets(&response.text, &settings.snippets);
    // Where a dictation's time goes, to tell a slow model from a slow app.
    crate::diagnostics::record(
        app,
        &crate::diagnostics::DiagnosticEvent {
            level: "info".into(),
            scope: "timing".into(),
            message: "Transcribed".into(),
            fields: serde_json::json!({
                "speechMs": response.elapsed_ms as u64,
                "toneMs": tone_started.elapsed().as_millis() as u64,
                "rewrote": rewrote,
                "marksPass": marks_pass,
                "words": response.text.split_whitespace().count(),
            }),
        },
    );
    response
}

#[tauri::command]
pub fn dictation_status(app: tauri::AppHandle) -> crate::dictation::Status {
    crate::dictation::status(&app)
}

#[tauri::command]
pub fn dictation_request_access(app: tauri::AppHandle) -> crate::dictation::Status {
    crate::dictation::request_access(&app)
}

/// Linux: the desktop asks again which key to hold.
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn dictation_change_key(app: tauri::AppHandle, second: bool, setting: String) {
    crate::dictation::change_key(&app, second, &setting);
}

/// Linux: back to one key to hold.
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn dictation_remove_second_key(app: tauri::AppHandle) {
    crate::dictation::remove_second_key(&app);
}

/// Linux: whether the GNOME extension that draws the Bar is installed and showing it.
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn bar_extension_status() -> crate::dictation::BarExtensionStatus {
    crate::dictation::bar_extension_status()
}

/// Linux: copies the Bar's GNOME extension in and turns it on.
#[cfg(target_os = "linux")]
#[tauri::command]
pub fn install_bar_extension() -> Result<crate::dictation::BarExtensionStatus, String> {
    crate::dictation::install_bar_extension()
}

/// Linux: whether Print Screen does nothing while fn is held to dictate.
#[cfg(target_os = "linux")]
#[tauri::command(async)]
pub fn screenshot_key_is_lost() -> bool {
    crate::dictation::screenshot_key_is_lost()
}

/// Linux: has it open the desktop's screenshot panel.
#[cfg(target_os = "linux")]
#[tauri::command(async)]
pub fn fix_screenshot_key() -> Result<(), String> {
    crate::dictation::fix_screenshot_key()
}

#[tauri::command]
pub fn open_privacy_settings(app: tauri::AppHandle) {
    crate::dictation::open_privacy_settings(&app);
}

/// A warning when Loudio runs from the mounted disk image, or from the copy
/// macOS moves a quarantined app to. Updates cannot replace it there, and
/// permissions granted to it belong to a copy that goes away.
#[tauri::command]
pub fn install_location_warning() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    location_warning(&exe.to_string_lossy()).map(str::to_string)
}

fn location_warning(executable: &str) -> Option<&'static str> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    (executable.starts_with("/Volumes/") || executable.contains("/AppTranslocation/")).then_some(
        "Loudio is running from the disk image. Quit it, drag Loudio into Applications, and open it from there, so it can update itself and keep the access you give it.",
    )
}

#[cfg(all(test, target_os = "macos"))]
mod location_tests {
    use super::location_warning;

    #[test]
    fn running_from_the_disk_image_or_a_moved_copy_is_flagged() {
        assert!(location_warning("/Volumes/Loudio/Loudio.app/Contents/MacOS/loudio").is_some());
        assert!(location_warning(
            "/private/var/folders/x/AppTranslocation/1234/d/Loudio.app/Contents/MacOS/loudio"
        )
        .is_some());
        assert!(location_warning("/Applications/Loudio.app/Contents/MacOS/loudio").is_none());
        assert!(location_warning("/Users/me/Applications/Loudio.app/Contents/MacOS/loudio").is_none());
    }
}

#[tauri::command]
pub fn open_keyboard_settings() {
    crate::dictation::open_keyboard_settings();
}

/// The close button on a tip above the Bar.
#[tauri::command]
pub fn dismiss_tip(app: tauri::AppHandle) {
    crate::dictation::dismiss_tip(&app);
}

/// Whether each saved correction is used, still being learned, or ignored as
/// a rewording; for the Dictionary.
#[tauri::command]
pub fn learned_term_statuses(
    terms: Vec<crate::models::LearnedTerm>,
) -> Vec<crate::vocabulary::TermStatus> {
    terms.iter().map(crate::vocabulary::term_status).collect()
}

/// The Bar's microphone button.
#[tauri::command]
///
/// Async, so waiting for the other app to come back to the front happens off
/// the main thread, which macOS needs free to switch apps.
pub async fn dictation_toggle(app: tauri::AppHandle, window: tauri::Window) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        crate::dictation::give_back_focus(&window);
        crate::dictation::toggle(&app);
    })
    .await;
}

#[tauri::command]
pub async fn paste_last_dictation(
    app: tauri::AppHandle,
    window: tauri::Window,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::dictation::give_back_focus(&window);
        crate::dictation::paste_last(&app)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn list_history(app: tauri::AppHandle) -> Result<Vec<crate::history::HistoryEntry>, String> {
    crate::history::list(&app).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn delete_history_entry(app: tauri::AppHandle, id: String) -> Result<(), String> {
    crate::history::delete(&app, &id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn clear_history(app: tauri::AppHandle) -> Result<(), String> {
    crate::history::clear(&app).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn list_examples(app: tauri::AppHandle) -> Result<Vec<crate::examples::Example>, String> {
    crate::examples::list(&app).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn approve_example(app: tauri::AppHandle, id: String, written: String) -> Result<(), String> {
    crate::examples::approve(&app, &id, &written).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn delete_example(app: tauri::AppHandle, id: String) -> Result<(), String> {
    crate::examples::delete(&app, &id).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn clear_examples(app: tauri::AppHandle) -> Result<(), String> {
    crate::examples::clear(&app).map_err(|e| format!("{e:#}"))
}

/// Transcribes an audio file with the saved settings and keeps the text in
/// History.
#[tauri::command]
pub async fn transcribe_file_to_history(
    app: tauri::AppHandle,
    audio_path: String,
) -> Result<crate::history::HistoryEntry, String> {
    let result = file_to_history(app.clone(), audio_path).await;
    match &result {
        Ok(_) => crate::diagnostics::say(&app, "info", "files", "Transcribed a file", serde_json::Value::Null),
        Err(error) => {
            crate::diagnostics::say(&app, "error", "files", "A file could not be transcribed", serde_json::json!({ "detail": error }));
        }
    }
    result
}

async fn file_to_history(app: tauri::AppHandle, audio_path: String) -> Result<crate::history::HistoryEntry, String> {
    let settings = settings_path(&app)
        .and_then(|path| AppSettings::load_or_default(&path))
        .map_err(|e| format!("{e:#}"))?;
    let path = std::path::PathBuf::from(&audio_path);

    let response = transcribe_audio(
        app.clone(),
        TranscriptionRequest {
            audio_path: audio_path.clone(),
            settings,
            context_before: None,
        },
    )
    .await?;
    if response.text.trim().is_empty() {
        return Err("Nothing was recognised in that file.".into());
    }

    // One of Loudio's own recordings: remember which, so deleting it later
    // takes this text with it.
    let recording_stem = crate::paths::recordings_output_dir(&app)
        .ok()
        .and_then(|dir| fs::canonicalize(dir).ok())
        .zip(fs::canonicalize(&path).ok())
        .filter(|(dir, file)| file.starts_with(dir) && crate::paths::is_mic_recording_file(file))
        .and_then(|(_, file)| file.file_stem().map(|stem| stem.to_string_lossy().to_string()));

    crate::history::add(&app, "file", &response.text, Some(&path), recording_stem)
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
#[cfg_attr(target_os = "android", allow(unreachable_code, unused_mut))]
pub async fn transcribe_audio(
    app: tauri::AppHandle,
    mut request: TranscriptionRequest,
) -> Result<TranscriptionResponse, String> {
    emit_transcription_progress(&app, None, "Transcription started…", false, false);

    // Android has one engine, inside the app, and none of the fallbacks below.
    #[cfg(target_os = "android")]
    return transcribe_on_device(&app, &request).await;

    // Whisper's translate task only ever outputs English. For any other target
    // the engine therefore runs as a *transcriber* — capturing the spoken
    // language faithfully — and NLLB changes the language afterwards. Running
    // Whisper's own translation first and then translating again would put two
    // lossy hops in series.
    let translate_target = request.settings.translate_target_language.clone();
    let needs_neural_translation = crate::translation::needs_neural_translation(
        &request.settings.task,
        &translate_target,
    );
    if needs_neural_translation {
        request.settings.task = "transcribe".to_string();
    }

    let profile = runtime_profiles()
        .into_iter()
        .find(|profile| profile.id == request.settings.profile_id)
        .ok_or_else(|| "Selected runtime profile does not exist".to_string())?;

    let preferred = match profile.engine {
        Engine::WhisperCpp => transcribe_with_whisper_cpp(&app, &request, &profile).await,
        Engine::OpenaiWhisper => transcribe_with_python(&app, &request, &profile).await,
    };

    match preferred {
        Ok(value) => {
            let value = if needs_neural_translation {
                apply_neural_translation(&app, value, &request, &translate_target).await
            } else {
                value
            };
            let value = finish_response(&app, value, &request.settings, request.context_before.as_deref()).await;

            emit_transcription_progress(
                &app,
                Some(value.text.clone()),
                "Transcription complete.",
                true,
                false,
            );
            Ok(value)
        }
        Err(primary_err) => {
            let reason = serde_json::json!({ "detail": primary_err.to_string() });
            crate::diagnostics::say(&app, "warn", "transcribe", "The speech engine failed", reason);
            emit_transcription_progress(
                &app,
                None,
                "Primary engine failed. Trying Python fallback…",
                false,
                false,
            );

            let fallback = transcribe_with_python(&app, &request, &profile).await;
            match fallback {
                Ok(value) => {
                    let value = finish_response(&app, value, &request.settings, request.context_before.as_deref()).await;
                    emit_transcription_progress(
                        &app,
                        Some(value.text.clone()),
                        "Transcription complete (fallback engine).",
                        true,
                        false,
                    );
                    Ok(value)
                }
                Err(fallback_err) => {
                    let message = format!(
                        "Primary transcription failed: {}\nFallback failed: {}",
                        primary_err, fallback_err
                    );
                    emit_transcription_progress(&app, None, message.clone(), true, true);
                    Err(message)
                }
            }
        }
    }
}

#[cfg(target_os = "android")]
async fn transcribe_on_device(
    app: &tauri::AppHandle,
    request: &TranscriptionRequest,
) -> Result<TranscriptionResponse, String> {
    let result = async {
        if crate::translation::needs_neural_translation(
            &request.settings.task,
            &request.settings.translate_target_language,
        ) {
            anyhow::bail!("Translation into languages other than English is not on Android yet.");
        }
        let profile = runtime_profiles()
            .into_iter()
            .find(|profile| profile.id == request.settings.profile_id)
            .ok_or_else(|| anyhow::anyhow!("Selected runtime profile does not exist"))?;
        crate::embedded_engine::transcribe(app, request, &profile).await
    }
    .await;

    match result {
        Ok(value) => {
            emit_transcription_progress(
                app,
                Some(value.text.clone()),
                "Transcription complete.",
                true,
                false,
            );
            Ok(value)
        }
        Err(error) => {
            let message = format!("Transcription failed: {error:#}");
            emit_transcription_progress(app, None, message.clone(), true, true);
            Err(message)
        }
    }
}

/// Runs the NLLB step over a finished transcript.
///
/// Returns the transcript **unchanged** if translation fails, rather than
/// failing the whole request: the speech has already been captured, and losing a
/// long dictation because a translation model could not load would be a worse
/// outcome than delivering it untranslated. The failure is not swallowed — it is
/// emitted as an error-level progress event and written to the diagnostic log,
/// so it never looks like translation silently did nothing.
async fn apply_neural_translation(
    app: &tauri::AppHandle,
    value: TranscriptionResponse,
    request: &TranscriptionRequest,
    target: &str,
) -> TranscriptionResponse {
    // An explicit language setting is authoritative; otherwise use whatever the
    // engine detected. NLLB has to be told the source language — it does not
    // detect one — so with neither we cannot proceed.
    let source = if request.settings.language != "auto" {
        Some(request.settings.language.clone())
    } else {
        value.language_detected.clone()
    };

    let Some(source) = source else {
        let message = "Could not determine the spoken language, so the transcript was not \
                       translated. Select the spoken language instead of Auto Detect and \
                       try again.";
        emit_transcription_progress(app, None, message, false, true);
        crate::diagnostics::record(
            app,
            &crate::diagnostics::DiagnosticEvent {
                level: "error".into(),
                scope: "translate".into(),
                message: "No source language available for translation".into(),
                fields: serde_json::json!({ "target": target }),
            },
        );
        return value;
    };

    match crate::translation::translate_text(
        app,
        &value.text,
        &source,
        target,
        &request.settings.translation_model_size,
    )
    .await
    {
        Ok(translated) => {
            crate::diagnostics::record(
                app,
                &crate::diagnostics::DiagnosticEvent {
                    level: "info".into(),
                    scope: "translate".into(),
                    message: "Translated transcript".into(),
                    fields: serde_json::json!({
                        "source": source,
                        "target": target,
                        "inputChars": value.text.len(),
                        "outputChars": translated.len(),
                    }),
                },
            );
            TranscriptionResponse {
                text: translated,
                model_used: format!("{} + nllb-200:{source}->{target}", value.model_used),
                said: String::new(),
                ..value
            }
        }
        Err(error) => {
            let message = format!("Transcript kept, but translation failed: {error:#}");
            emit_transcription_progress(app, None, message.clone(), false, true);
            crate::diagnostics::record(
                app,
                &crate::diagnostics::DiagnosticEvent {
                    level: "error".into(),
                    scope: "translate".into(),
                    message: "Translation failed".into(),
                    fields: serde_json::json!({
                        "source": source,
                        "target": target,
                        "detail": format!("{error:#}"),
                    }),
                },
            );
            value
        }
    }
}

#[tauri::command]
pub async fn transcribe_microphone_audio(
    app: tauri::AppHandle,
    request: MicrophoneTranscriptionRequest,
) -> Result<TranscriptionResponse, String> {
    use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
    use base64::Engine as Base64Engine;

    let bytes = BASE64_STANDARD
        .decode(request.audio_base64.as_bytes())
        .map_err(|e| format!("Invalid microphone payload: {e}"))?;

    let extension = mime_type_to_extension(request.mime_type.as_deref());
    let input_path = runtime_dir(&app)
        .map_err(|e| e.to_string())?
        .join("output")
        .join(format!("mic-{}.{}", Uuid::new_v4(), extension));

    // Continues the timeline the webview started: pairing the blob size the
    // frontend logged with the file that reached disk is what tells a capture
    // that produced nothing apart from one that failed to save.
    crate::diagnostics::record(
        &app,
        &crate::diagnostics::DiagnosticEvent {
            level: "info".into(),
            scope: "transcribe".into(),
            message: "Microphone payload received".into(),
            fields: serde_json::json!({
                "bytes": bytes.len(),
                "mimeType": request.mime_type,
                "extension": extension,
                "file": input_path.file_name().map(|n| n.to_string_lossy().to_string()),
            }),
        },
    );

    fs::write(&input_path, bytes).map_err(|e| format!("Failed to save microphone audio: {e}"))?;

    // No ffmpeg on Android: the engine reads the wav itself and resamples.
    if cfg!(target_os = "android") {
        let request = TranscriptionRequest {
            audio_path: input_path.to_string_lossy().to_string(),
            settings: request.settings,
            context_before: None,
        };
        return transcribe_audio(app, request).await;
    }

    emit_transcription_progress(
        &app,
        None,
        "Converting microphone audio to 16 kHz wav for transcription…",
        false,
        false,
    );

    // Normalise unconditionally, including when the capture is already a wav.
    // The Linux capture path uses the AudioContext fallback (WebKitGTK has no
    // usable MediaRecorder), so it yields a wav at the device's native rate —
    // typically 44.1 kHz — where whisper wants 16 kHz mono. Previously that
    // branch skipped ffmpeg entirely and handed the raw capture to the engine.
    let is_wav_capture = extension == "wav";
    let prepared_path = if is_wav_capture {
        // The original already occupies `mic-<uuid>.wav`, so the normalised copy
        // has to live elsewhere or ffmpeg would read and write the same file.
        // `work/` keeps it out of the history view, which groups by file stem.
        work_dir(&app)
            .map_err(|e| e.to_string())?
            .join(format!("mic-{}-16k.wav", Uuid::new_v4()))
    } else {
        // Keep the converted wav beside the original capture. Recording history
        // groups by stem and prefers the wav, which is the only form every
        // platform's webview can actually play back.
        input_path.with_extension("wav")
    };

    if let Err(error) = crate::binaries::convert_audio_to_wav_16k(&input_path, &prepared_path).await
    {
        let message = format!("Failed to convert microphone audio before transcription: {error:#}");
        crate::diagnostics::record(
            &app,
            &crate::diagnostics::DiagnosticEvent {
                level: "error".into(),
                scope: "transcribe".into(),
                message: "ffmpeg conversion failed".into(),
                fields: serde_json::json!({ "detail": format!("{error:#}") }),
            },
        );
        emit_transcription_progress(&app, None, message.clone(), true, true);
        return Err(message);
    }

    let transcribe_request = TranscriptionRequest {
        audio_path: prepared_path.to_string_lossy().to_string(),
        settings: request.settings,
        context_before: None,
    };

    let result = transcribe_audio(app.clone(), transcribe_request).await;

    crate::diagnostics::record(
        &app,
        &crate::diagnostics::DiagnosticEvent {
            level: if result.is_ok() { "info".into() } else { "error".into() },
            scope: "transcribe".into(),
            message: "Microphone transcription finished".into(),
            fields: match &result {
                Ok(response) => serde_json::json!({
                    "ok": true,
                    "elapsedMs": response.elapsed_ms as u64,
                    "modelUsed": response.model_used,
                    "textChars": response.text.len(),
                }),
                Err(error) => serde_json::json!({ "ok": false, "detail": error }),
            },
        },
    );

    // Only the scratch copy is disposable. The wav written next to a non-wav
    // capture is what recording history plays back, so it has to stay.
    if is_wav_capture {
        let _ = fs::remove_file(&prepared_path);
    }

    result
}

#[tauri::command]
pub fn list_microphone_recordings(
    app: tauri::AppHandle,
) -> Result<Vec<crate::models::RecordingHistoryItem>, String> {
    crate::recordings::list_microphone_recordings(app)
}

/// Returns a path for `absolute_path` that the webview can play, converting the
/// capture to wav first when its own container is not playable.
#[tauri::command]
pub async fn ensure_playback_audio(
    app: tauri::AppHandle,
    absolute_path: String,
) -> Result<String, String> {
    crate::recordings::ensure_playback_audio(app, absolute_path).await
}

#[tauri::command]
pub fn recordings_disk_usage(app: tauri::AppHandle) -> Result<u64, String> {
    crate::recordings::recordings_disk_usage(&app)
}

#[tauri::command]
pub fn delete_microphone_recording(
    app: tauri::AppHandle,
    absolute_path: String,
) -> Result<(), String> {
    crate::recordings::delete_microphone_recording(app, absolute_path)
}

#[tauri::command]
pub fn list_legacy_recording_dirs(
    app: tauri::AppHandle,
) -> Result<Vec<crate::models::LegacyRecordingDir>, String> {
    crate::recordings::list_legacy_recording_dirs(&app)
}

#[tauri::command]
pub fn migrate_legacy_recordings(
    app: tauri::AppHandle,
) -> Result<crate::models::LegacyMigrationResult, String> {
    crate::recordings::migrate_legacy_recordings(&app)
}

#[tauri::command]
pub fn current_recordings_output_dir(app: tauri::AppHandle) -> Result<String, String> {
    crate::recordings::current_recordings_output_dir(&app)
}

#[tauri::command]
pub fn reveal_recordings_output_dir(app: tauri::AppHandle) -> Result<(), String> {
    crate::recordings::reveal_recordings_output_dir(&app)
}

/// Shows or hides the in-window menu bar.
///
/// Only meaningful on Linux and Windows, where Tauri packs the menu into the
/// window itself. macOS keeps the menu app-wide in the system bar, so the
/// frontend never calls this there.
#[tauri::command]
pub fn set_window_menu_visible(window: tauri::WebviewWindow, visible: bool) -> Result<(), String> {
    // Mobile has no menu bar to show or hide.
    #[cfg(mobile)]
    {
        let _ = (window, visible);
        return Ok(());
    }

    #[cfg(desktop)]
    let result = if visible {
        window.show_menu()
    } else {
        window.hide_menu()
    };

    #[cfg(desktop)]
    result.map_err(|error| error.to_string())
}

/// Undo, Redo, Cut, Copy, Paste or SelectAll in the text box in use, for the
/// menu on Linux and Windows. The menu bar on a Mac does it itself.
#[tauri::command]
pub fn edit_text(window: tauri::WebviewWindow, command: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return window
        .with_webview(move |page| webkit2gtk::WebViewExt::execute_editing_command(&page.inner(), &command))
        .map_err(|error| error.to_string());

    // A page may not paste by itself on Windows, so the key is pressed.
    #[cfg(windows)]
    {
        let key = match command.as_str() {
            "Undo" => 'Z',
            "Redo" => 'Y',
            "Cut" => 'X',
            "Copy" => 'C',
            "Paste" => 'V',
            "SelectAll" => 'A',
            _ => return Err(format!("There is no editing command called {command}.")),
        };
        if !window.is_focused().unwrap_or(false) {
            return Ok(());
        }
        crate::dictation::system::press_shortcut(key).map_err(|error| error.to_string())
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (window, command);
        Ok(())
    }
}

/// Receives the webview's state snapshot for the agent bridge to serve.
///
/// The bridge cannot read UI state itself, so the frontend pushes it here
/// whenever something meaningful changes. Development builds only.
#[cfg(debug_assertions)]
#[tauri::command]
pub fn agent_bridge_publish_state(
    state: tauri::State<'_, std::sync::Arc<crate::agent_bridge::BridgeState>>,
    snapshot: serde_json::Value,
) {
    state.publish(snapshot);
}

/// Suggests `heard -> intended` corrections from an edited transcript.
///
/// Suggestions only. Nothing is learned until the user confirms, so a typo or
/// a rephrasing cannot quietly become vocabulary.
#[tauri::command]
pub fn suggest_corrections(
    original: String,
    edited: String,
) -> Vec<crate::vocabulary::CorrectionCandidate> {
    crate::vocabulary::correction_candidates(&original, &edited)
}
