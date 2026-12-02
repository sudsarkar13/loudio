#[cfg(target_os = "linux")]
use tauri::Manager;

mod agent_bridge;
mod binaries;
mod bootstrap;
mod commands;
mod disk;
mod download;
#[cfg(target_os = "android")]
mod embedded_engine;
mod diagnostics;
mod history;
mod install_progress;
mod dictation;
#[cfg(target_os = "android")]
mod dictation_jni;
mod install_flavor;
mod legacy_migration;
mod models;
mod paths;
mod process;
mod recordings;
mod system_readiness;
mod transcription;
mod translation;
mod versions;
mod vocabulary;
#[cfg(any(target_os = "android", target_os = "macos", test))]
mod wav;

#[cfg(target_os = "linux")]
fn allow_linux_microphone_requests(webview_window: &tauri::WebviewWindow) -> tauri::Result<()> {
    webview_window.with_webview(|webview| {
        use webkit2gtk::{
            glib::{object::ObjectExt, prelude::*, value::ToValue},
            PermissionRequest, PermissionRequestExt, UserMediaPermissionRequest,
            UserMediaPermissionRequestExt, WebViewExt,
        };

        let app_origin = "http://localhost:3000";
        let webview = webview.inner();
        webview.connect_local("permission-request", false, move |values| {
            let request = values
                .get(1)
                .and_then(|value| value.get::<PermissionRequest>().ok());
            let Some(request) = request else {
                return Some(false.to_value());
            };

            if let Ok(media_request) = request.clone().downcast::<UserMediaPermissionRequest>() {
                let uri = values
                    .first()
                    .and_then(|value| value.get::<webkit2gtk::WebView>().ok())
                    .and_then(|webview| webview.uri())
                    .unwrap_or_default();
                let is_app_page = uri.starts_with("tauri://localhost")
                    || uri.starts_with("https://tauri.localhost")
                    || uri.starts_with(app_origin);

                if is_app_page
                    && media_request.is_for_audio_device()
                    && !media_request.is_for_video_device()
                {
                    request.allow();
                    return Some(true.to_value());
                }
            }

            Some(false.to_value())
        });
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init());

    // Updates, and the relaunch that has to follow one. Registered on every
    // desktop; whether an update is *offered* is decided at runtime from the
    // install flavour, since a Snap or Flatpak cannot replace its own read-only
    // mount. Tauri's updater has no mobile support.
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());

    builder
        .setup(|app| {
            // Runs before the webview exists, which is the point. The frontend
            // persists its default settings as soon as it mounts, so anything
            // that migrates settings has to be finished before that first save
            // lands — otherwise the defaults are already on disk and a renamed
            // install looks like a first run.
            if let Some(source) = crate::legacy_migration::adopt_legacy_settings(app.handle()) {
                eprintln!(
                    "Adopted settings from a previous install: {}",
                    source.display()
                );
            }

            // Before anything calls runtime_dir(), which would create the empty
            // scaffolding this looks for the absence of.
            if let Some(source) = crate::legacy_migration::adopt_legacy_runtime(app.handle()) {
                eprintln!(
                    "Moved the runtime directory from a previous install: {}",
                    source.display()
                );
            }

            // After the settings are in place: dictation starts from them.
            let saved = crate::paths::settings_path(app.handle())
                .and_then(|path| models::AppSettings::load_or_default(&path))
                .unwrap_or_else(|_| models::AppSettings::defaults());
            dictation::init(app.handle(), &saved);

            #[cfg(target_os = "linux")]
            if let Some(webview_window) = app.get_webview_window("main") {
                allow_linux_microphone_requests(&webview_window)?;
            }

            // Development builds only — the module itself is compiled out of
            // release, so this block cannot run in a shipped app.
            #[cfg(debug_assertions)]
            {
                use tauri::Manager;

                app.manage(std::sync::Arc::new(
                    crate::agent_bridge::BridgeState::default(),
                ));

                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    match crate::agent_bridge::start(handle).await {
                        Ok(handshake) => eprintln!(
                            "Agent bridge listening on 127.0.0.1:{} (token in agent-bridge.json)",
                            handshake.port
                        ),
                        Err(error) => {
                            eprintln!("Agent bridge failed to start: {error:#}")
                        }
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_runtime_profiles,
            install_flavor::get_install_info,
            commands::load_settings,
            commands::save_settings,
            commands::dictation_status,
            commands::dictation_request_access,
            commands::open_privacy_settings,
            commands::paste_last_dictation,
            commands::list_history,
            commands::delete_history_entry,
            commands::clear_history,
            commands::transcribe_file_to_history,
            bootstrap::bootstrap_runtime,
            system_readiness::check_system_readiness,
            system_readiness::install_readiness_item,
            system_readiness::update_readiness_item,
            system_readiness::skip_readiness_item,
            system_readiness::reset_readiness_skips,
            system_readiness::read_full_license,
            system_readiness::readiness_manual,
            commands::transcribe_audio,
            commands::transcribe_microphone_audio,
            commands::list_microphone_recordings,
            commands::recordings_disk_usage,
            commands::ensure_playback_audio,
            commands::delete_microphone_recording,
            commands::list_legacy_recording_dirs,
            commands::migrate_legacy_recordings,
            commands::current_recordings_output_dir,
            commands::reveal_recordings_output_dir,
            commands::set_window_menu_visible,
            commands::suggest_corrections,
            diagnostics::log_diagnostic_event,
            diagnostics::read_diagnostics_log,
            diagnostics::reveal_diagnostics_logs,
            #[cfg(debug_assertions)]
            commands::agent_bridge_publish_state,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app_handle, _event| {
            // Delete the bridge handshake on the way out. A stale file naming a
            // dead port is worse than no file: an agent reads it, connects to
            // nothing, and reports the app as broken rather than as not running.
            if matches!(_event, tauri::RunEvent::Exit) {
                // A download left running would keep writing the file that the
                // next start resumes into.
                crate::download::stop_all();
                #[cfg(debug_assertions)]
                crate::agent_bridge::remove_handshake(_app_handle);
            }
        });
}
