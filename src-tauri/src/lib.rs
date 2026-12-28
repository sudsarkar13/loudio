#[cfg(any(target_os = "macos", target_os = "linux"))]
use tauri::Manager;

#[cfg(target_os = "macos")]
mod admin_helper;
mod agent_bridge;
mod binaries;
mod bootstrap;
#[cfg(desktop)]
mod browser;
mod commands;
mod disk;
mod download;
#[cfg(target_os = "android")]
mod embedded_engine;
mod diagnostics;
mod examples;
#[cfg(desktop)]
mod hindsight;
mod history;
mod install_progress;
mod dictation;
#[cfg(target_os = "android")]
mod dictation_jni;
mod install_flavor;
mod legacy_migration;
mod locations;
#[cfg(target_os = "macos")]
mod mac_window;
mod model_info;
mod models;
#[cfg(desktop)]
mod learned;
#[cfg(desktop)]
mod notes;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod own_tools;
mod paths;
mod phrases;
mod process;
mod recordings;
mod rewrite;
mod speech;
mod spelling;
mod system_readiness;
mod transcription;
#[cfg(desktop)]
mod tray;
mod translation;
mod versions;
mod vocabulary;
mod wav;
#[cfg(windows)]
mod windows_tools;
#[cfg(desktop)]
mod work;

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

/// Where beta, release-candidate and alpha installs look for updates.
///
/// Every release, beta or stable, refreshes this file, so a beta install is
/// offered the next beta and, once it ships, the stable release. Stable
/// installs keep the `releases/latest` feed in `tauri.conf.json`, which betas
/// never appear in.
const BETA_UPDATE_FEED: &str =
    "https://github.com/sudsarkar13/loudio/releases/download/update-feed/beta.json";

/// The update feed for a build with this version, when it differs from the
/// stable one in the configuration.
fn update_feed_override(version: &str) -> Option<&'static str> {
    version.contains('-').then_some(BETA_UPDATE_FEED)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // A copy of Loudio that is asked what macOS allows it.
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some(dictation::ACCESS_ARGUMENT) {
        return dictation::say_access();
    }
    #[cfg(target_os = "linux")]
    tray::note_login_start();
    tracing_subscriber::fmt::init();

    let mut context = tauri::generate_context!();
    let version = context.package_info().version.to_string();
    if let Some(feed) = update_feed_override(&version) {
        if let Some(updater) = context.config_mut().plugins.0.get_mut("updater") {
            updater["endpoints"] = serde_json::json!([feed]);
        }
    }

    // Before macOS 26 the window's buttons are smaller and sit lower in their
    // place. The configuration has them level with the page's own top row on
    // macOS 26 and later; this does the same for the ones before.
    #[cfg(target_os = "macos")]
    if !objc2::available!(macos = 26.0) {
        for window in &mut context.config_mut().app.windows {
            if let Some(position) = &mut window.traffic_light_position {
                (position.x, position.y) = (16.0, 21.0);
            }
        }
    }

    let builder = tauri::Builder::default();

    // Has to be the first plugin: a second start hands over to the running copy
    // before anything else is set up.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        tray::show_main(app);
    }));

    let builder = builder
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
            // The window library reads the keyboard itself while one of our windows
            // is in front, and Windows then keeps the keys from the dictation key's
            // listener: it worked in every app but Loudio.
            #[cfg(windows)]
            app.handle().set_device_event_filter(tauri::DeviceEventFilter::Always);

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

            // Before the parts that can fail.
            #[cfg(desktop)]
            hindsight::start(app.handle());

            // Before anything looks for a tool.
            #[cfg(windows)]
            windows_tools::refresh_path(app.handle());
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            own_tools::add_to_path(app.handle());

            // After the settings are in place: dictation starts from them.
            let saved = crate::paths::settings_path(app.handle())
                .and_then(|path| models::AppSettings::load_or_default(&path))
                .unwrap_or_else(|_| models::AppSettings::defaults());
            dictation::init(app.handle(), &saved);
            #[cfg(desktop)]
            rewrite::apply_settings(app.handle(), &saved);
            #[cfg(desktop)]
            notes::recover(app.handle());
            #[cfg(desktop)]
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || work::empty_put_back(&handle));
                work::watch_computer(app.handle());
            }
            #[cfg(desktop)]
            notes::meetings::watch(app.handle());
            #[cfg(desktop)]
            tray::init(app.handle(), &saved)?;
            #[cfg(desktop)]
            tray::show_at_start(app.handle());

            #[cfg(target_os = "macos")]
            if let Some(window) = app.get_webview_window("main") {
                mac_window::expand_with_green_button(&window);
            }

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
            #[cfg(target_os = "linux")]
            commands::dictation_change_key,
            #[cfg(target_os = "linux")]
            commands::dictation_remove_second_key,
            dictation::shortcut::dictation_capture,
            dictation::shortcut::dictation_check_shortcut,
            dictation::shortcut::dictation_shortcut_keys,
            #[cfg(target_os = "linux")]
            commands::bar_extension_status,
            #[cfg(target_os = "linux")]
            commands::install_bar_extension,
            #[cfg(target_os = "linux")]
            commands::screenshot_key_is_lost,
            #[cfg(target_os = "linux")]
            commands::fix_screenshot_key,
            commands::open_privacy_settings,
            commands::paste_last_dictation,
            commands::open_keyboard_settings,
            commands::dictation_toggle,
            commands::learned_term_statuses,
            commands::dismiss_tip,
            commands::install_location_warning,
            commands::rewrite_status,
            commands::rewrite_install_engine,
            commands::rewrite_download_model,
            commands::preview_tones,
            commands::models_info,
            commands::models_install,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            commands::download_pause,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            commands::download_cancel,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            commands::download_status,
            commands::models_use,
            commands::models_thinking,
            commands::models_device,
            commands::open_link,
            dictation::bar_snapshot,
            dictation::own_field::dictation_own_field,
            dictation::bar_fix_learned,
            dictation::dismiss_learned,
            dictation::bar_box,
            commands::models_delete,
            #[cfg(desktop)]
            hindsight::page::hindsight_look,
            #[cfg(desktop)]
            hindsight::page::hindsight_tell,
            #[cfg(desktop)]
            hindsight::page::hindsight_delete,
            #[cfg(desktop)]
            hindsight::page::hindsight_picture,
            #[cfg(desktop)]
            hindsight::page::hindsight_issue,
            #[cfg(desktop)]
            hindsight::page::hindsight_prepare,
            #[cfg(desktop)]
            hindsight::page::hindsight_write,
            #[cfg(desktop)]
            hindsight::page::hindsight_shoot,
            #[cfg(desktop)]
            hindsight::page::hindsight_pasted,
            #[cfg(desktop)]
            hindsight::page::hindsight_shot,
            #[cfg(desktop)]
            hindsight::page::hindsight_github,
            #[cfg(desktop)]
            hindsight::account::hindsight_way,
            #[cfg(desktop)]
            hindsight::account::hindsight_sign_in,
            #[cfg(desktop)]
            hindsight::account::hindsight_signed_in,
            #[cfg(desktop)]
            hindsight::account::hindsight_stop_signing_in,
            #[cfg(desktop)]
            hindsight::account::hindsight_sign_out,
            #[cfg(desktop)]
            hindsight::account::hindsight_post,
            #[cfg(desktop)]
            hindsight::account::hindsight_take_back,
            #[cfg(desktop)]
            hindsight::account::hindsight_browse,
            #[cfg(desktop)]
            hindsight::account::hindsight_posted_there,
            #[cfg(desktop)]
            hindsight::account::hindsight_show_pictures,
            #[cfg(desktop)]
            hindsight::account::hindsight_open_github,
            #[cfg(desktop)]
            notes::notes_start,
            #[cfg(desktop)]
            notes::notes_stop,
            #[cfg(desktop)]
            notes::notes_toggle,
            #[cfg(desktop)]
            notes::notes_current,
            #[cfg(desktop)]
            notes::notes_microphones,
            #[cfg(desktop)]
            notes::notes_import,
            #[cfg(desktop)]
            notes::notes_meet_extension,
            #[cfg(desktop)]
            notes::notes_names_help,
            #[cfg(desktop)]
            notes::notes_relabel,
            #[cfg(desktop)]
            notes::notes_edit_line,
            #[cfg(desktop)]
            notes::notes_change_word,
            #[cfg(desktop)]
            notes::notes_recording,
            #[cfg(desktop)]
            notes::notes_delete_recording,
            #[cfg(desktop)]
            notes::notes_save_recording,
            #[cfg(desktop)]
            notes::notes_list,
            #[cfg(desktop)]
            notes::notes_get,
            #[cfg(desktop)]
            notes::notes_rename,
            #[cfg(desktop)]
            notes::notes_delete,
            #[cfg(desktop)]
            notes::notes_resummarize,
            #[cfg(desktop)]
            notes::notes_speakers_status,
            #[cfg(desktop)]
            notes::notes_speakers_install,
            #[cfg(desktop)]
            notes::notes_rename_speaker,
            #[cfg(desktop)]
            tray::show_main_window,
            #[cfg(desktop)]
            browser::browser_state,
            #[cfg(desktop)]
            browser::browser_open,
            #[cfg(desktop)]
            browser::browser_place,
            #[cfg(desktop)]
            browser::browser_go,
            #[cfg(desktop)]
            browser::browser_close,
            #[cfg(desktop)]
            browser::browser_open_outside,
            #[cfg(desktop)]
            browser::browser_zoom,
            #[cfg(desktop)]
            browser::browser_tools,
            #[cfg(desktop)]
            browser::browser_notes,
            #[cfg(desktop)]
            work::servers_list,
            #[cfg(desktop)]
            work::servers_start,
            #[cfg(desktop)]
            work::servers_stop,
            #[cfg(desktop)]
            work::chats_list,
            #[cfg(desktop)]
            work::chats_get,
            #[cfg(desktop)]
            work::chats_send,
            #[cfg(desktop)]
            work::chats_stop,
            #[cfg(desktop)]
            work::chats_answer,
            #[cfg(desktop)]
            work::chats_undo,
            #[cfg(desktop)]
            work::chats_shorten,
            #[cfg(desktop)]
            work::chats_set_mode,
            #[cfg(desktop)]
            work::chats_rename,
            #[cfg(desktop)]
            work::chats_pin,
            #[cfg(desktop)]
            work::read_aloud,
            #[cfg(desktop)]
            work::stop_reading,
            #[cfg(desktop)]
            work::voice_preview,
            #[cfg(desktop)]
            work::voice_status,
            #[cfg(desktop)]
            work::voice_install,
            #[cfg(desktop)]
            work::computer_warnings,
            #[cfg(desktop)]
            work::computer_full_access,
            #[cfg(desktop)]
            work::computer_show_full_access,
            work::admin_mode,
            work::admin_mode_turn,
            work::admin_mode_show_log,
            #[cfg(desktop)]
            work::free_model,
            #[cfg(desktop)]
            work::memory_pages,
            #[cfg(desktop)]
            work::memory_save_page,
            #[cfg(desktop)]
            work::memory_show_folder,
            #[cfg(desktop)]
            work::memory_export,
            #[cfg(desktop)]
            work::memory_import_check,
            #[cfg(desktop)]
            work::memory_import,
            #[cfg(desktop)]
            work::chats_delete,
            #[cfg(desktop)]
            work::chats_delete_all,
            #[cfg(desktop)]
            work::projects_list,
            #[cfg(desktop)]
            work::projects_add,
            #[cfg(desktop)]
            work::projects_create,
            #[cfg(desktop)]
            work::projects_rename,
            #[cfg(desktop)]
            work::projects_remove,
            #[cfg(desktop)]
            work::files_list,
            #[cfg(desktop)]
            work::documents_list,
            #[cfg(desktop)]
            work::files_read,
            #[cfg(desktop)]
            work::files_write,
            #[cfg(desktop)]
            work::files_create,
            #[cfg(desktop)]
            work::files_rename,
            #[cfg(desktop)]
            work::files_copy,
            #[cfg(desktop)]
            work::files_bin,
            #[cfg(desktop)]
            work::files_bring_in,
            #[cfg(desktop)]
            notes::meetings::notes_take_offered,
            #[cfg(desktop)]
            tray::open_at_login_enabled,
            #[cfg(desktop)]
            tray::set_open_at_login,
            commands::list_history,
            commands::delete_history_entry,
            commands::clear_history,
            commands::list_examples,
            commands::approve_example,
            commands::delete_example,
            commands::clear_examples,
            commands::transcribe_file_to_history,
            bootstrap::bootstrap_runtime,
            system_readiness::check_system_readiness,
            locations::storage_locations,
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
            commands::edit_text,
            commands::suggest_corrections,
            diagnostics::log_diagnostic_event,
            diagnostics::read_diagnostics_log,
            diagnostics::reveal_diagnostics_logs,
            #[cfg(debug_assertions)]
            commands::agent_bridge_publish_state,
        ])
        .build(context)
        .expect("error while building tauri application")
        .run(|_app_handle, _event| {
            // Clicking the Dock icon brings the window back after it was closed.
            #[cfg(target_os = "macos")]
            if matches!(_event, tauri::RunEvent::Reopen { .. }) {
                crate::tray::show_main(_app_handle);
            }
            // Delete the bridge handshake on the way out. A stale file naming a
            // dead port is worse than no file: an agent reads it, connects to
            // nothing, and reports the app as broken rather than as not running.
            if matches!(_event, tauri::RunEvent::Exit) {
                // A download left running would keep writing the file that the
                // next start resumes into.
                crate::download::stop_all();
                crate::rewrite::stop_now();
                #[cfg(desktop)]
                crate::hindsight::quit(_app_handle);
                #[cfg(desktop)]
                crate::work::servers::stop_all();
                // The voice would go on reading after Loudio is gone.
                #[cfg(desktop)]
                crate::work::stop_reading();
                #[cfg(debug_assertions)]
                crate::agent_bridge::remove_handshake(_app_handle);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::{update_feed_override, BETA_UPDATE_FEED};

    #[test]
    fn prereleases_follow_the_beta_feed_and_releases_keep_the_stable_one() {
        assert_eq!(update_feed_override("1.1.0-beta.1"), Some(BETA_UPDATE_FEED));
        assert_eq!(update_feed_override("1.2.0-rc.2"), Some(BETA_UPDATE_FEED));
        assert_eq!(update_feed_override("1.1.0"), None);
    }
}
