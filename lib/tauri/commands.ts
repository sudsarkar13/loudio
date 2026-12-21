"use client";

import { open } from "@tauri-apps/plugin-dialog";
import { convertFileSrc } from "@tauri-apps/api/core";

import { DEFAULT_SETTINGS, RUNTIME_PROFILES } from "@/lib/defaults";
import type {
	CorrectionCandidate,
	AppSettings,
	Example,
	LearnedTerm,
	LearnedTermStatus,
	HistoryEntry,
	RecordingHistoryItem,
	RuntimeProfile,
	TranscriptionResponse,
} from "@/lib/types";
import { invokeCommand, isTauriRuntime } from "@/lib/tauri/runtime";
import { isLinuxDesktop } from "@/lib/tauri/window";
import type {
	BarExtensionStatus,
	CheckedShortcut,
	DictationStatus,
	InstallInfo,
	MicrophoneTranscriptionPayload,
	DeviceInfo,
	ModelDownload,
	ModelInfo,
	Note,
	NoteListing,
	NoteRecording,
	ReadinessCheck,
	ReadinessReport,
	RewriteStatus,
	VoiceStatus,
	ShortcutKey,
	LineFix,
	Microphone,
	NamesHelp,
	OwnField,
	NoteAudio,
	SpeakersStatus,
	StorageLocation,
	TonePreview,
} from "@/lib/tauri/types";

export async function getRuntimeProfiles(): Promise<RuntimeProfile[]> {
	if (!isTauriRuntime()) return RUNTIME_PROFILES;
	return invokeCommand<RuntimeProfile[]>("get_runtime_profiles");
}

export async function getPersistedSettings(): Promise<AppSettings | null> {
	if (!isTauriRuntime()) return DEFAULT_SETTINGS;
	return invokeCommand<AppSettings | null>("load_settings");
}

export async function savePersistedSettings(
	settings: AppSettings,
): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("save_settings", { settings });
}

export async function runRuntimeBootstrap(): Promise<string> {
	if (!isTauriRuntime()) {
		return "Web preview mode. Runtime bootstrap available in Tauri desktop app.";
	}

	return invokeCommand<string>("bootstrap_runtime");
}

export async function checkSystemReadiness(
	forceFull = false,
): Promise<ReadinessReport> {
	if (!isTauriRuntime()) {
		return {
			generatedAt: new Date().toISOString(),
			os: "web",
			arch: "unknown",
			items: [],
			drift: [],
			setup: null,
		};
	}
	return invokeCommand<ReadinessReport>("check_system_readiness", {
		forceFull,
	});
}

/**
 * Applies a stable update the user has explicitly confirmed.
 *
 * Separate from installReadinessItem so an update can never happen as a side
 * effect of a readiness scan or of installing something else.
 */
export async function updateReadinessItem(
	id: string,
): Promise<ReadinessCheck> {
	if (!isTauriRuntime()) {
		throw new Error(
			"System readiness updater is available in the Tauri desktop app.",
		);
	}
	return invokeCommand<ReadinessCheck>("update_readiness_item", { id });
}

export async function installReadinessItem(
	id: string,
): Promise<ReadinessCheck> {
	if (!isTauriRuntime()) {
		throw new Error(
			"System readiness installer is available in the Tauri desktop app.",
		);
	}
	return invokeCommand<ReadinessCheck>("install_readiness_item", { id });
}

export async function skipReadinessItem(id: string): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("skip_readiness_item", { id });
}

export async function resetReadinessSkips(): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("reset_readiness_skips");
}

export async function readFullLicense(): Promise<string> {
	if (!isTauriRuntime()) {
		return "License text is bundled with the Tauri desktop build.";
	}
	return invokeCommand<string>("read_full_license");
}

export async function readinessManualCommand(
	id: string,
	action: string,
): Promise<string> {
	if (!isTauriRuntime()) {
		return "";
	}
	return invokeCommand<string>("readiness_manual", { id, action });
}

export async function chooseAudioFile(): Promise<string | null> {
	if (!isTauriRuntime()) return null;

	const selected = await open({
		multiple: false,
		filters: [
			{
				name: "Audio",
				extensions: ["mp3", "wav", "m4a", "flac", "aac", "ogg"],
			},
		],
	});

	if (Array.isArray(selected)) return selected[0] ?? null;
	return selected;
}

/** Picks a meeting's recording, audio or video, to make a note from. */
export async function chooseRecording(): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const selected = await open({
		multiple: false,
		filters: [
			{
				name: "Audio or video",
				extensions: [
					"mp3", "wav", "m4a", "flac", "aac", "ogg", "opus", "wma", "aiff", "aif", "caf", "amr",
					"mp4", "mov", "m4v", "mkv", "webm", "avi", "3gp",
				],
			},
		],
	});
	return Array.isArray(selected) ? (selected[0] ?? null) : selected;
}

export async function startTranscription(
	audioPath: string,
	settings: AppSettings,
): Promise<TranscriptionResponse> {
	return invokeCommand<TranscriptionResponse>("transcribe_audio", {
		request: { audioPath, settings },
	});
}

async function blobToBase64(blob: Blob): Promise<string> {
	const buffer = await blob.arrayBuffer();
	const bytes = new Uint8Array(buffer);
	let binary = "";

	for (let index = 0; index < bytes.length; index += 1) {
		binary += String.fromCharCode(bytes[index]);
	}

	return btoa(binary);
}

export async function startMicrophoneTranscription(
	blob: Blob,
	settings: AppSettings,
): Promise<TranscriptionResponse> {
	if (!isTauriRuntime()) {
		throw new Error(
			"Microphone transcription is available in the Tauri desktop app.",
		);
	}

	const payload: MicrophoneTranscriptionPayload = {
		audioBase64: await blobToBase64(blob),
		mimeType: blob.type || undefined,
		settings,
	};

	return invokeCommand<TranscriptionResponse>("transcribe_microphone_audio", {
		request: payload,
	});
}

export async function listMicrophoneRecordingHistory(): Promise<
	RecordingHistoryItem[]
> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<RecordingHistoryItem[]>("list_microphone_recordings");
}

export async function getRecordingsDiskUsage(): Promise<number> {
	if (!isTauriRuntime()) return 0;
	return invokeCommand<number>("recordings_disk_usage");
}

export interface LegacyRecordingDir {
	bundleId: string;
	absolutePath: string;
	fileCount: number;
	sizeBytes: number;
}

export interface LegacyMigrationResult {
	migratedFiles: number;
	migratedBytes: number;
	skippedFiles: number;
	sources: string[];
	errors: string[];
}

export async function listLegacyRecordingDirs(): Promise<LegacyRecordingDir[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<LegacyRecordingDir[]>("list_legacy_recording_dirs");
}

export async function migrateLegacyRecordings(): Promise<LegacyMigrationResult> {
	const empty: LegacyMigrationResult = {
		migratedFiles: 0,
		migratedBytes: 0,
		skippedFiles: 0,
		sources: [],
		errors: [],
	};
	if (!isTauriRuntime()) return empty;
	return invokeCommand<LegacyMigrationResult>("migrate_legacy_recordings");
}

export async function getCurrentRecordingsOutputDir(): Promise<string> {
	if (!isTauriRuntime()) return "";
	return invokeCommand<string>("current_recordings_output_dir");
}

export async function revealRecordingsOutputDir(): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("reveal_recordings_output_dir");
}

export async function deleteMicrophoneRecording(
	absolutePath: string,
): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("delete_microphone_recording", { absolutePath });
}

/**
 * An address the webview can play a file from. The Linux webview cannot play
 * `asset:` addresses, so there the file is read into memory: release the
 * address with `URL.revokeObjectURL` when it is no longer played.
 */
export async function getAudioUrl(path: string): Promise<string> {
	const url = convertFileSrc(path);
	if (!isLinuxDesktop()) return url;
	const response = await fetch(url);
	if (!response.ok) {
		throw new Error(`The recording could not be read (${response.status}).`);
	}
	return URL.createObjectURL(await response.blob());
}

/**
 * Resolves a recording to an address the webview can actually play.
 *
 * A capture is stored in whatever container MediaRecorder produced, and a
 * WebM/Opus one will not play back reliably in an `<audio>` element — it also
 * carries no duration, so the scrubber has nothing to work with. The backend
 * hands back the wav sibling, converting the capture once if that wav is
 * missing.
 */
export async function getMicrophoneRecordingPlaybackUrl(
	absolutePath: string,
): Promise<string> {
	if (!isTauriRuntime()) {
		return absolutePath;
	}

	let playablePath: string = absolutePath;
	try {
		playablePath = await invokeCommand<string>("ensure_playback_audio", {
			absolutePath,
		});
	} catch {
		// Conversion is a repair step, not a precondition: fall back to the
		// original file so a format the webview *can* handle still plays.
	}

	return getAudioUrl(playablePath);
}

/**
 * Candidate `heard -> intended` corrections from an edited transcript.
 * Suggestions only — the user confirms before anything is learned.
 */
export async function suggestCorrections(
	original: string,
	edited: string,
): Promise<CorrectionCandidate[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<CorrectionCandidate[]>("suggest_corrections", {
		original,
		edited,
	});
}

/**
 * How Loudio was installed.
 *
 * Drives whether an in-app update may be offered at all: a Snap or Flatpak
 * lives on a read-only mount its own process cannot replace, and those stores
 * update it themselves.
 */
export async function getInstallInfo(): Promise<InstallInfo> {
	if (!isTauriRuntime()) {
		return { flavor: "native", label: "Web preview", enginesAreBundled: false };
	}
	return invokeCommand<InstallInfo>("get_install_info");
}

const NO_DICTATION: DictationStatus = {
	supported: false,
	running: false,
	key: "",
	secondKey: "",
	inputMonitoring: false,
	accessibility: false,
	microphone: false,
	problem: null,
	fnKeyConflict: false,
};

export async function getDictationStatus(): Promise<DictationStatus> {
	if (!isTauriRuntime()) return NO_DICTATION;
	return invokeCommand<DictationStatus>("dictation_status");
}

/** Shows the system prompts for whatever access is still missing. */
export async function requestDictationAccess(): Promise<DictationStatus> {
	if (!isTauriRuntime()) return NO_DICTATION;
	return invokeCommand<DictationStatus>("dictation_request_access");
}

/** Linux: the desktop asks which key to hold to dictate, or for a second one,
 *  and suggests `setting`. */
export async function changeDictationKey(second: boolean, setting: string): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("dictation_change_key", { second, setting });
}

/** Dictation waits, and the keys go only to the window for choosing a shortcut. */
export async function captureKeys(isOpen: boolean): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("dictation_capture", { isOpen });
}

/** Whether these keys can be a shortcut beside the `other` one. */
export async function checkShortcut(codes: string[], other: string): Promise<CheckedShortcut> {
	return invokeCommand<CheckedShortcut>("dictation_check_shortcut", { codes, other });
}

/** The keys of a saved shortcut, as they are printed; none for "none". */
export async function getShortcutKeys(setting: string): Promise<ShortcutKey[]> {
	return isTauriRuntime() ? invokeCommand<ShortcutKey[]>("dictation_shortcut_keys", { setting }) : [];
}

/** Linux: back to one key to hold. */
export async function removeSecondDictationKey(): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("dictation_remove_second_key");
}

/** Linux: whether the GNOME extension that draws the Bar is installed and showing it. */
export async function getBarExtensionStatus(): Promise<BarExtensionStatus> {
	if (!isTauriRuntime()) return { installed: false, current: false, enabled: false, attached: false };
	return invokeCommand<BarExtensionStatus>("bar_extension_status");
}

/** Linux: copies the Bar's GNOME extension in and turns it on, for the next login. */
export async function installBarExtension(): Promise<BarExtensionStatus> {
	return invokeCommand<BarExtensionStatus>("install_bar_extension");
}

/** Linux: whether Print Screen does nothing while fn is held to dictate. */
export async function isScreenshotKeyLost(): Promise<boolean> {
	return isTauriRuntime() ? invokeCommand<boolean>("screenshot_key_is_lost") : false;
}

/** Linux: has it open the desktop's screenshot panel. */
export async function fixScreenshotKey(): Promise<void> {
	await invokeCommand<void>("fix_screenshot_key");
}

/** Set when Loudio runs from its disk image rather than Applications. */
export async function getInstallLocationWarning(): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	return invokeCommand<string | null>("install_location_warning");
}

/** Opens Keyboard settings, where macOS's own use of Fn is set. */
export async function openKeyboardSettings(): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("open_keyboard_settings");
}

export async function openPrivacySettings(): Promise<void> {
	if (!isTauriRuntime()) return;
	await invokeCommand<void>("open_privacy_settings");
}

export async function listHistory(): Promise<HistoryEntry[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<HistoryEntry[]>("list_history");
}

export async function deleteHistoryEntry(id: string): Promise<void> {
	await invokeCommand<void>("delete_history_entry", { id });
}

export async function clearHistory(): Promise<void> {
	await invokeCommand<void>("clear_history");
}

export async function listExamples(): Promise<Example[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<Example[]>("list_examples");
}

/** Approves an example, with the text it should become. */
export async function approveExample(id: string, written: string): Promise<void> {
	await invokeCommand<void>("approve_example", { id, written });
}

export async function deleteExample(id: string): Promise<void> {
	await invokeCommand<void>("delete_example", { id });
}

export async function clearExamples(): Promise<void> {
	await invokeCommand<void>("clear_examples");
}

/** Transcribes a file with the saved settings and keeps the text in History. */
export async function transcribeFileToHistory(
	audioPath: string,
): Promise<HistoryEntry> {
	return invokeCommand<HistoryEntry>("transcribe_file_to_history", {
		audioPath,
	});
}

export async function getVoiceStatus(): Promise<VoiceStatus | null> {
	if (!isTauriRuntime()) return null;
	return invokeCommand<VoiceStatus>("voice_status");
}

/** Downloads Loudio's voice; progress arrives as voice events. */
export async function installVoice(): Promise<void> {
	await invokeCommand<void>("voice_install");
}

/** Reads a short sentence in `voice`, until it ends or is stopped. */
export async function previewVoice(voice: string): Promise<void> {
	await invokeCommand<void>("voice_preview", { voice });
}

export async function getRewriteStatus(): Promise<RewriteStatus | null> {
	if (!isTauriRuntime()) return null;
	return invokeCommand<RewriteStatus>("rewrite_status");
}

/** Installs or repairs llama.cpp; progress arrives as rewrite events. */
export async function installRewriteEngine(): Promise<void> {
	await invokeCommand<void>("rewrite_install_engine");
}

/** Downloads the rewrite model; progress arrives as rewrite events. */
export async function downloadRewriteModel(): Promise<void> {
	await invokeCommand<void>("rewrite_download_model");
}

/** Every tone applied to `text` by the same code dictation uses. */
export async function previewTones(text: string): Promise<TonePreview | null> {
	if (!isTauriRuntime()) return null;
	return invokeCommand<TonePreview>("preview_tones", { text });
}

/** Every model Loudio uses, as found on disk. */
export async function getModelsInfo(): Promise<ModelInfo[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<ModelInfo[]>("models_info");
}

/** Where Loudio keeps its files and finds its tools. */
export async function getStorageLocations(): Promise<StorageLocation[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<StorageLocation[]>("storage_locations");
}

/** Model downloads running or stopped partway. Linux and Windows only. */
export async function getModelDownloads(): Promise<ModelDownload[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<ModelDownload[]>("download_status");
}

/** Pauses a running download; what arrived is kept. Linux and Windows only. */
export async function pauseModelDownload(id: string): Promise<void> {
	await invokeCommand<void>("download_pause", { id });
}

/** Stops a download, or one paused, and removes what had arrived. Linux and Windows only. */
export async function cancelModelDownload(id: string): Promise<void> {
	await invokeCommand<void>("download_cancel", { id });
}

/** Downloads a model, the first time or again. */
export async function installModel(id: string): Promise<void> {
	await invokeCommand<void>("models_install", { id });
}

/** This computer's memory and free disk. */
export async function getDeviceInfo(): Promise<DeviceInfo | null> {
	if (!isTauriRuntime()) return null;
	return invokeCommand<DeviceInfo>("models_device");
}

/** Makes a model the one used for its kind (speech or rewriting). */
export async function useModel(id: string): Promise<void> {
	await invokeCommand<void>("models_use", { id });
}

/** How long Chat lets a model that can think do so: "off", "low", "medium" or "high". */
export async function chooseThinking(level: string): Promise<void> {
	await invokeCommand<void>("models_thinking", { level });
}

/** Deletes a model from this computer to free space. */
export async function deleteModel(id: string): Promise<void> {
	await invokeCommand<void>("models_delete", { id });
}

/** Makes a note from a recording file. Resolves once the file could be read. */
export async function importNote(path: string): Promise<Note> {
	return invokeCommand<Note>("notes_import", { path });
}

/** Saves a corrected line, and learns from the fixes in it. `was` is the text
 *  it had; empty `text` takes the line out. */
export async function editNoteLine(
	id: string,
	line: number,
	was: string,
	text: string,
): Promise<{ note: Note; fixes: LineFix[] }> {
	return invokeCommand("notes_edit_line", { id, line, was, text });
}

/** Makes a fix wherever else the note has the same mistake. */
export async function changeNoteWord(id: string, heard: string, intended: string): Promise<Note> {
	return invokeCommand<Note>("notes_change_word", { id, heard, intended });
}

/** Tells a finished note's speakers apart again, as `count` people. */
export async function relabelNote(id: string, count: number): Promise<Note> {
	return invokeCommand<Note>("notes_relabel", { id, count });
}

/** What to do when the call being noted has no names; null when all is well. */
export async function getNamesHelp(): Promise<NamesHelp | null> {
	return invokeCommand<NamesHelp | null>("notes_names_help");
}

/** Puts the Google Meet extension in a folder and shows it. Resolves to its path. */
export async function showMeetExtension(): Promise<string> {
	return invokeCommand<string>("notes_meet_extension");
}

/** The note's kept recording, or null when it has none. */
export async function getNoteAudio(id: string): Promise<NoteAudio | null> {
	return invokeCommand<NoteAudio | null>("notes_recording", { id });
}

/** Saves a copy of a note's recording in Downloads; returns where. Split keeps
 *  your voice on the left and the call on the right. */
export async function saveNoteAudio(id: string, split = false): Promise<string> {
	return invokeCommand<string>("notes_save_recording", { id, split });
}

/** Deletes a note's recording; its text stays. */
export async function deleteNoteAudio(id: string): Promise<void> {
	await invokeCommand<void>("notes_delete_recording", { id });
}

/** The microphones notes can record from. */
export async function listMicrophones(): Promise<Microphone[]> {
	return invokeCommand<Microphone[]>("notes_microphones");
}

/** Whether speaker labels can run here, and whether they are downloaded. */
export async function getSpeakersStatus(): Promise<SpeakersStatus> {
	return invokeCommand<SpeakersStatus>("notes_speakers_status");
}

/** Downloads the speaker engine and models; progress comes as events. */
export async function installSpeakers(): Promise<void> {
	await invokeCommand<void>("notes_speakers_install");
}

/** Names one speaker in a note; an empty name goes back to "Speaker N". */
export async function renameSpeaker(id: string, speaker: number, name: string): Promise<void> {
	await invokeCommand<void>("notes_rename_speaker", { id, speaker, name });
}

export async function startNotes(): Promise<Note> {
	return invokeCommand<Note>("notes_start");
}

export async function stopNotes(): Promise<void> {
	await invokeCommand<string | null>("notes_stop");
}

export async function getNotesRecording(): Promise<NoteRecording | null> {
	if (!isTauriRuntime()) return null;
	return invokeCommand<NoteRecording | null>("notes_current");
}

export async function listNotes(): Promise<NoteListing[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand<NoteListing[]>("notes_list");
}

export async function getNote(id: string): Promise<Note> {
	return invokeCommand<Note>("notes_get", { id });
}

export async function renameNote(id: string, title: string): Promise<void> {
	await invokeCommand<void>("notes_rename", { id, title });
}

export async function deleteNote(id: string): Promise<void> {
	await invokeCommand<void>("notes_delete", { id });
}

export async function resummarizeNote(id: string): Promise<Note> {
	return invokeCommand<Note>("notes_resummarize", { id });
}

/** How each saved correction is treated; see LearnedTermStatus. */
export async function getLearnedTermStatuses(terms: LearnedTerm[]): Promise<LearnedTermStatus[]> {
	return invokeCommand<LearnedTermStatus[]>("learned_term_statuses", { terms });
}

/** Brings the main window forward, e.g. when setup is needed after a hidden start. */
export async function showMainWindow(): Promise<void> {
	await invokeCommand<void>("show_main_window");
}

/** Whether Loudio opens when you log in, as macOS's Login Items has it. */
export async function getOpenAtLogin(): Promise<boolean> {
	return invokeCommand<boolean>("open_at_login_enabled");
}

export async function setOpenAtLogin(enabled: boolean): Promise<void> {
	await invokeCommand<void>("set_open_at_login", { enabled });
}

/** Tells dictation about it; null when none is in use. */
export function reportOwnField(field: OwnField | null): void {
	if (!isTauriRuntime()) return;
	void invokeCommand("dictation_own_field", { field }).catch(() => undefined);
}
