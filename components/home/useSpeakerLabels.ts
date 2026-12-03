"use client";

import { useCallback, useEffect, useState } from "react";

import { getSpeakersStatus, installSpeakers, listenSpeakersProgress } from "@/lib/tauri";
import type { SpeakersProgress, SpeakersStatus } from "@/lib/tauri/types";

export interface UseSpeakerLabelsResult {
	status: SpeakersStatus | null;
	progress: SpeakersProgress | null;
	isInstalling: boolean;
	install: () => Promise<void>;
}

/** Whether speaker labels are downloaded, and downloading them. */
export function useSpeakerLabels(): UseSpeakerLabelsResult {
	const [status, setStatus] = useState<SpeakersStatus | null>(null);
	const [progress, setProgress] = useState<SpeakersProgress | null>(null);
	const [isInstalling, setIsInstalling] = useState<boolean>(false);

	useEffect(() => {
		void getSpeakersStatus()
			.then(setStatus)
			.catch(() => setStatus(null));
		let disposed = false;
		let stop: (() => void) | null = null;
		void listenSpeakersProgress(setProgress).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, []);

	const install = useCallback(async () => {
		setIsInstalling(true);
		try {
			await installSpeakers();
		} catch {
			// The progress event carries the reason.
		} finally {
			setIsInstalling(false);
			setStatus(await getSpeakersStatus().catch(() => null));
		}
	}, []);

	return { status, progress, isInstalling, install };
}
