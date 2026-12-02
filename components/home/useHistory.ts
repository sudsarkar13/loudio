"use client";

import { useCallback, useEffect, useState } from "react";

import {
	chooseAudioFile,
	clearHistory,
	copyToClipboard,
	deleteHistoryEntry,
	isAndroidRuntime,
	listHistory,
	listenHistoryChanged,
	listenTranscriptionProgress,
	transcribeFileToHistory,
} from "@/lib/tauri";
import type { HistoryEntry } from "@/lib/types";

export interface UseHistoryResult {
	entries: HistoryEntry[];
	isLoading: boolean;
	/** The last outcome worth telling the user, or "". */
	message: string;
	isTranscribing: boolean;
	canTranscribeFiles: boolean;
	transcribeFile: (path?: string) => Promise<void>;
	remove: (id: string) => Promise<void>;
	clearAll: () => Promise<void>;
	copy: (entry: HistoryEntry) => Promise<void>;
}

/**
 * Dictations and transcribed files, kept as text.
 *
 * The list is re-read whenever the app reports a change, so a dictation made
 * in another app shows up here without a refresh.
 */
export function useHistory(enabled: boolean, autoCopy: boolean): UseHistoryResult {
	const [entries, setEntries] = useState<HistoryEntry[]>([]);
	const [isLoading, setIsLoading] = useState<boolean>(true);
	const [message, setMessage] = useState<string>("");
	const [isTranscribing, setIsTranscribing] = useState<boolean>(false);
	// The file picker hands back a content address the engine cannot open there.
	const [canTranscribeFiles, setCanTranscribeFiles] = useState<boolean>(false);

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setEntries(await listHistory());
		} catch (error) {
			setMessage(`Could not read History: ${String(error)}`);
		} finally {
			setIsLoading(false);
		}
	}, []);

	useEffect(() => {
		setCanTranscribeFiles(!isAndroidRuntime());
	}, []);

	useEffect(() => {
		if (!enabled) return;
		let disposed = false;
		let unlisten: (() => void) | null = null;

		void refresh();
		void listenHistoryChanged(() => void refresh()).then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		});

		return () => {
			disposed = true;
			unlisten?.();
		};
	}, [enabled, refresh]);

	// Engine progress is only shown while this page asked for a transcription;
	// dictation runs through the same engine and must not leak into it.
	useEffect(() => {
		if (!isTranscribing) return;
		let disposed = false;
		let unlisten: (() => void) | null = null;

		void listenTranscriptionProgress((event) => {
			if (event.status) setMessage(event.status);
		}).then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		});

		return () => {
			disposed = true;
			unlisten?.();
		};
	}, [isTranscribing]);

	const transcribeFile = useCallback(
		async (path?: string): Promise<void> => {
			if (isTranscribing) return;
			const chosen = path ?? (await chooseAudioFile());
			if (!chosen) return;

			setIsTranscribing(true);
			setMessage("Transcribing…");
			try {
				const entry = await transcribeFileToHistory(chosen);
				if (autoCopy) await copyToClipboard(entry.text);
				setMessage(
					autoCopy ?
						`Transcribed ${entry.fileName ?? "the file"} and copied the text.`
					:	`Transcribed ${entry.fileName ?? "the file"}.`,
				);
			} catch (error) {
				setMessage(String(error));
			} finally {
				setIsTranscribing(false);
			}
		},
		[autoCopy, isTranscribing],
	);

	const remove = useCallback(async (id: string): Promise<void> => {
		try {
			await deleteHistoryEntry(id);
			setEntries((prev) => prev.filter((entry) => entry.id !== id));
		} catch (error) {
			setMessage(`Could not delete it: ${String(error)}`);
		}
	}, []);

	const clearAll = useCallback(async (): Promise<void> => {
		try {
			await clearHistory();
			setEntries([]);
			setMessage("History cleared.");
		} catch (error) {
			setMessage(`Could not clear History: ${String(error)}`);
		}
	}, []);

	const copy = useCallback(async (entry: HistoryEntry): Promise<void> => {
		try {
			await copyToClipboard(entry.text);
			setMessage("Copied.");
		} catch (error) {
			setMessage(`Could not copy: ${String(error)}`);
		}
	}, []);

	return {
		entries,
		isLoading,
		message,
		isTranscribing,
		canTranscribeFiles,
		transcribeFile,
		remove,
		clearAll,
		copy,
	};
}
