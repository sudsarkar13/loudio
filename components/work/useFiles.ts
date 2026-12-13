"use client";

import { useCallback, useEffect, useState } from "react";

import { listFiles } from "@/lib/tauri";
import type { FileEntry, FilePlace } from "@/lib/tauri/types";

const CHANGED = "loudio:files-changed";

/** Asks every list of files on screen to look again. */
export const tellFilesChanged = (): void => void window.dispatchEvent(new Event(CHANGED));

/** The files of a project or a chat. `changedAt` asks for them again. */
export function useFiles(place: FilePlace | null, changedAt: unknown) {
	const [files, setFiles] = useState<FileEntry[]>([]);
	const [error, setError] = useState<string>("");
	const key = place ? JSON.stringify(place) : "";

	const refresh = useCallback(async (): Promise<void> => {
		if (!key) {
			setFiles([]);
			return;
		}
		try {
			setFiles(await listFiles(JSON.parse(key) as FilePlace));
			setError("");
		} catch (failure) {
			setFiles([]);
			setError(String(failure));
		}
	}, [key]);

	useEffect(() => {
		void refresh();
		// Another app may have changed them meanwhile.
		const onFocus = () => void refresh();
		window.addEventListener("focus", onFocus);
		window.addEventListener(CHANGED, onFocus);
		return () => {
			window.removeEventListener("focus", onFocus);
			window.removeEventListener(CHANGED, onFocus);
		};
	}, [refresh, changedAt]);

	return { files, error, refresh };
}
