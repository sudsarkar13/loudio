use tauri::AppHandle;

use crate::{
    binaries::{
        detect_ffmpeg_bin, detect_whisper_cli, ensure_homebrew_available, installed_python_whisper,
    },
    download::DownloadEvent,
    install_progress::{summarize_line, InstallProgress},
    models::{runtime_profiles, AppSettings, Engine},
    paths::{runtime_dir, settings_path},
    process::{
        command_available, emit_runtime_bootstrap_measured, emit_runtime_bootstrap_progress,
        run_command, run_command_streaming,
    },
    system_readiness::manual_command_for,
    transcription::{ensure_ggml_model, model_name},
};

/// Runs an install, showing each line it prints; a percentage appears only
/// once the package manager says how many packages it will install.
async fn install_with_progress(app: &AppHandle, bin: &str, args: &[String]) -> anyhow::Result<()> {
    let mut progress = InstallProgress::default();
    let mut last_sent: Option<std::time::Instant> = None;
    run_command_streaming(bin, args, |line| {
        let percent = progress.observe(line);
        if last_sent.is_none_or(|at| at.elapsed() >= std::time::Duration::from_millis(120)) {
            last_sent = Some(std::time::Instant::now());
            match percent {
                Some(percent) => emit_runtime_bootstrap_measured(app, percent, summarize_line(line)),
                None => emit_runtime_bootstrap_progress(app, 0, summarize_line(line), false),
            }
        }
    })
    .await
    .map(|_| ())
}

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

/// Installs `packages` with apt, preferring passwordless sudo and falling back
/// to a direct call for the (rare) case where Loudio already runs as root.
async fn apt_install(packages: &[&str]) -> anyhow::Result<()> {
    let mut args: Vec<String> = vec!["install".into(), "-y".into()];
    args.extend(packages.iter().map(|p| p.to_string()));

    if command_available("sudo", &["-n", "true"]).await {
        let mut sudo_args: Vec<String> = vec!["-n".into(), "apt-get".into()];
        sudo_args.extend(args.iter().cloned());
        run_command("sudo", &sudo_args).await?;
        return Ok(());
    }

    run_command("apt-get", &args).await?;
    Ok(())
}

#[tauri::command]
pub async fn bootstrap_runtime(app: AppHandle) -> Result<String, String> {
    let mut messages: Vec<String> = Vec::new();

    emit_runtime_bootstrap_progress(&app, 5, "Preparing runtime directories…", false);
    runtime_dir(&app).map_err(|e| e.to_string())?;

    // The engine is part of the Android app: there is nothing to install.
    if cfg!(target_os = "android") {
        emit_runtime_bootstrap_progress(&app, 100, "Ready.", true);
        return Ok("The speech engine is built in.".into());
    }

    // Nothing is downloaded there unasked: the setup page offers it all at once.
    if cfg!(target_os = "windows") {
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
        return Ok(message.into());
    }

    emit_runtime_bootstrap_progress(&app, 20, "Checking FFmpeg availability…", false);
    if let Some(ffmpeg_bin) = detect_ffmpeg_bin().await {
        messages.push(format!("FFmpeg detected at {ffmpeg_bin}."));
        emit_runtime_bootstrap_progress(&app, 35, "FFmpeg detected.", false);
    } else {
        messages.push("FFmpeg missing. Preparing package manager...".into());
        emit_runtime_bootstrap_progress(
            &app,
            35,
            "FFmpeg missing. Preparing package manager…",
            false,
        );

        let installed = if cfg!(target_os = "linux") {
            apt_install(&["ffmpeg"]).await.map_err(|e| e.to_string())
        } else {
            match ensure_homebrew_available().await {
                Ok(brew_bin) => {
                    messages.push(format!("Homebrew ready at {brew_bin}."));
                    install_with_progress(&app, &brew_bin, &["install".into(), "ffmpeg".into()])
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
                Err(error) => Err(error.to_string()),
            }
        };

        match installed {
            Ok(()) => {
                if let Some(ffmpeg_bin) = detect_ffmpeg_bin().await {
                    messages.push(format!("FFmpeg installed at {ffmpeg_bin}."));
                    emit_runtime_bootstrap_progress(&app, 45, "FFmpeg installed.", false);
                } else {
                    messages.push("FFmpeg install completed but binary is still not discoverable from Loudio runtime.".into());
                    emit_runtime_bootstrap_progress(
                        &app,
                        45,
                        "FFmpeg installed but not discoverable. Configure LOUDIO_FFMPEG_PATH.",
                        false,
                    );
                }
            }
            Err(error) => {
                messages.push(format!(
                    "Could not auto-install FFmpeg: {error}. Install it manually with `{}` and rerun Runtime Bootstrap.",
                    manual_command_for("ffmpeg", "install")
                ));
                emit_runtime_bootstrap_progress(
                    &app,
                    45,
                    "FFmpeg install failed. Manual install required.",
                    false,
                );
            }
        }
    }

    emit_runtime_bootstrap_progress(&app, 55, "Checking whisper.cpp availability…", false);
    let has_whisper_cpp = detect_whisper_cli(None).await.is_some();
    if has_whisper_cpp {
        messages.push("whisper.cpp CLI detected.".into());
        emit_runtime_bootstrap_progress(&app, 65, "whisper.cpp detected.", false);
    } else {
        messages.push("whisper.cpp missing. Preparing package manager...".into());
        emit_runtime_bootstrap_progress(
            &app,
            65,
            "whisper.cpp missing. Preparing package manager…",
            false,
        );

        let installed = if cfg!(target_os = "linux") {
            install_whisper_cpp_linux().await.map_err(|e| e.to_string())
        } else {
            match ensure_homebrew_available().await {
                Ok(brew_bin) => {
                    messages.push(format!("Homebrew ready at {brew_bin}."));
                    install_with_progress(&app, &brew_bin, &["install".into(), "whisper-cpp".into()])
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
                Err(error) => Err(error.to_string()),
            }
        };

        match installed {
            Ok(()) if detect_whisper_cli(None).await.is_some() => {
                messages.push("whisper.cpp installed.".into());
                emit_runtime_bootstrap_progress(&app, 75, "whisper.cpp installed.", false);
            }
            Ok(()) => {
                messages.push(
                    "whisper.cpp install finished but whisper-cli is still not discoverable."
                        .into(),
                );
                emit_runtime_bootstrap_progress(
                    &app,
                    75,
                    "whisper.cpp installed but not discoverable.",
                    false,
                );
            }
            Err(error) => {
                messages.push(format!(
                    "Could not auto-install whisper.cpp: {error}. Install it manually with `{}`. The Python Whisper profile still works in the meantime.",
                    manual_command_for("whisper-cpp", "install")
                ));
                emit_runtime_bootstrap_progress(
                    &app,
                    75,
                    "whisper.cpp install failed. Python profile can still work.",
                    false,
                );
            }
        }
    }

    // Downloaded here rather than at the first dictation, which would otherwise
    // sit on "working" for minutes while hundreds of megabytes arrive.
    if let Some(model) = selected_ggml_model(&app) {
        emit_runtime_bootstrap_progress(&app, 78, format!("Checking the {model} speech model…"), false);
        let mut reported: Option<u64> = None;
        let result = ensure_ggml_model(&app, &model, |event| match event {
            DownloadEvent::Progress { received, total } => {
                let Some(total) = total.filter(|&total| total > 0) else {
                    return;
                };
                let percent = received * 100 / total;
                if reported != Some(percent) {
                    reported = Some(percent);
                    emit_runtime_bootstrap_measured(
                        &app,
                        percent as u8,
                        format!(
                            "Downloading the {model} speech model (one time): {} of {} MB",
                            received / 1_000_000,
                            total / 1_000_000
                        ),
                    );
                }
            }
            DownloadEvent::Retrying { wait_secs } => {
                // The measured share stays where it was; only the message
                // changes, and the next progress event restores the number.
                reported = None;
                emit_runtime_bootstrap_progress(
                    &app,
                    0,
                    format!("Connection lost. Resuming the {model} model download in {wait_secs} s…"),
                    false,
                );
            }
        })
        .await;
        match result {
            Ok(_) => messages.push(format!("The {model} speech model is ready.")),
            Err(error) => messages.push(format!(
                "The {model} speech model could not be downloaded yet: {error:#}"
            )),
        }
    }

    // Detected only. Python Whisper is an optional second engine of about a
    // gigabyte; installing it uninvited on every start is not this routine's
    // job. Setup offers it, and choosing that engine installs it.
    emit_runtime_bootstrap_progress(&app, 92, "Checking Python Whisper availability…", false);
    if installed_python_whisper(&app).await.is_some() {
        messages.push("OpenAI Whisper (Python) detected.".into());
    } else {
        messages.push("OpenAI Whisper (Python) is not installed; it is optional.".into());
    }

    emit_runtime_bootstrap_progress(&app, 100, "Runtime check complete.", true);
    Ok(messages.join(" "))
}

/// Ubuntu/Debian path for whisper.cpp: the `whisper-cpp` snap, aliased so the
/// binary is discoverable under the `whisper-cli` name the engine looks for.
async fn install_whisper_cpp_linux() -> anyhow::Result<()> {
    let sudo = command_available("sudo", &["-n", "true"]).await;

    let run = |bin: &'static str, args: Vec<String>| async move {
        if sudo {
            let mut sudo_args: Vec<String> = vec!["-n".into(), bin.into()];
            sudo_args.extend(args);
            run_command("sudo", &sudo_args).await.map(|_| ())
        } else {
            run_command(bin, &args).await.map(|_| ())
        }
    };

    if !command_available("snap", &["version"]).await {
        apt_install(&["snapd"]).await?;
    }

    run("snap", vec!["install".into(), "whisper-cpp".into()]).await?;

    // Best-effort: the engine also probes the un-aliased `whisper-cpp.cli`.
    let _ = run(
        "snap",
        vec![
            "alias".into(),
            "whisper-cpp.cli".into(),
            "whisper-cli".into(),
        ],
    )
    .await;

    Ok(())
}
