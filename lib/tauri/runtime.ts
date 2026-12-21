"use client";

"use client";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type {
	ReadinessProgressEvent,
	RuntimeBootstrapProgressEvent,
	TranscriptionProgressEvent,
	RewriteProgress,
	VoiceProgress,
	SpeakersProgress,
} from "@/lib/tauri/types";
import type { AppSettings, LearnedTerm } from "@/lib/types";

export function isTauriRuntime(): boolean {
	if (typeof window === "undefined") return false;

	const runtimeWindow = window as Window & {
		__TAURI_INTERNALS__?: { invoke?: unknown };
		__TAURI__?: { core?: unknown };
		isTauri?: boolean;
	};

	return Boolean(
		runtimeWindow.isTauri ||
		runtimeWindow.__TAURI_INTERNALS__?.invoke ||
		runtimeWindow.__TAURI__?.core,
	);
}

/**
 * The Android app. It has one window, no menu bar, and its speech engine built
 * in, so the desktop-only controls are left out.
 */
export function isAndroidRuntime(): boolean {
	return isTauriRuntime() && /android/i.test(navigator.userAgent);
}

export async function invokeCommand<T>(
	command: string,
	payload?: Record<string, unknown>,
): Promise<T> {
	if (!isTauriRuntime()) {
		throw new Error(
			"Tauri runtime not detected. Launch with `yarn tauri:dev`.",
		);
	}

	return invoke<T>(command, payload);
}

export async function listenRuntimeBootstrapProgress(
	callback: (payload: RuntimeBootstrapProgressEvent) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<RuntimeBootstrapProgressEvent>(
		"runtime-bootstrap-progress",
		(event) => {
			callback(event.payload);
		},
	);
}

export async function listenTranscriptionProgress(
	callback: (payload: TranscriptionProgressEvent) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<TranscriptionProgressEvent>(
		"transcription-progress",
		(event) => {
			callback(event.payload);
		},
	);
}

/** A note was created, changed or deleted. */
export async function listenNotesChanged(callback: (id: string) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<string>("notes://changed", (event) => callback(event.payload));
}

/** Note-taking started or stopped. */
export async function listenNotesRecording(
	callback: (recording: { noteId: string; startedMs: number } | null) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<{ noteId: string; startedMs: number } | null>("notes://recording", (event) =>
		callback(event.payload),
	);
}

/** Why notes could not start, when they were started from the tray menu. */
export async function listenNotesProblem(callback: (message: string) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<string>("notes://problem", (event) => callback(event.payload));
}

/** Progress of the speaker-labels download. */
export async function listenSpeakersProgress(
	callback: (progress: SpeakersProgress) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<SpeakersProgress>("notes://speakers-download", (event) => callback(event.payload));
}

/** The menu-bar menu asks the window to show a page, or "settings". */
export async function listenAppNavigate(callback: (page: string) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<string>("app://navigate", (event) => callback(event.payload));
}

/** A word the person fixed right after dictating, already saved to the dictionary. */
export interface LearnedCorrection {
	heard: string;
	intended: string;
	/** The dictionary as saved, with this fix in it. */
	learnedTerms: LearnedTerm[];
}

export async function listenLearnedCorrection(
	callback: (payload: LearnedCorrection) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<LearnedCorrection>("dictation://learned", (event) => {
		callback(event.payload);
	});
}

/** The models in use and the thinking level, after one was chosen and saved. */
export async function listenModelChosen(
	callback: (chosen: Pick<AppSettings, "customModel" | "rewriteModel" | "chatThinking">) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<Pick<AppSettings, "customModel" | "rewriteModel" | "chatThinking">>("models://chosen", (event) =>
		callback(event.payload),
	);
}

/** The dictation shortcut going down (`true`) or coming up (`false`), where the system reports it. */
export async function listenDictationKey(callback: (down: boolean) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<boolean>("dictation://key", (event) => callback(event.payload));
}

/** A key pressed or let go while a shortcut is being chosen, where the page is not told itself. */
export async function listenCapturedKey(
	callback: (code: string, isDown: boolean) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<[string, boolean]>("dictation://captured", (event) => callback(...event.payload));
}

/** Progress of downloading Loudio's voice. */
export async function listenVoiceProgress(
	callback: (payload: VoiceProgress) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<VoiceProgress>("voice://download", (event) => {
		callback(event.payload);
	});
}

/** Progress of installing the rewrite engine or downloading its model. */
export async function listenRewriteProgress(
	callback: (payload: RewriteProgress) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<RewriteProgress>("rewrite://download", (event) => {
		callback(event.payload);
	});
}

/** Fires whenever History gains or loses an entry, from any window. */
export async function listenHistoryChanged(
	callback: () => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen("history://changed", () => {
		callback();
	});
}

/** Fires whenever the training examples change. */
export async function listenExamplesChanged(
	callback: () => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen("examples://changed", () => {
		callback();
	});
}

export async function listenReadinessProgress(
	callback: (payload: ReadinessProgressEvent) => void,
): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<ReadinessProgressEvent>("readiness-progress", (event) => {
		callback(event.payload);
	});
}

