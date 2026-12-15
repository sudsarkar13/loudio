"use client";

import { useCallback, useEffect, useState } from "react";

import {
	changeDictationKey,
	getDictationStatus,
	openKeyboardSettings,
	openPrivacySettings,
	removeSecondDictationKey,
	requestDictationAccess,
} from "@/lib/tauri";
import type { DictationStatus } from "@/lib/tauri/types";

/**
 * Whether dictating into other apps can work here, and what it still needs.
 *
 * Re-read when the switch or the `keys` change and when the window comes back to the front,
 * because the person grants access in another window.
 */
export function useDictationStatus(enabled: boolean, keys: string) {
	const [status, setStatus] = useState<DictationStatus | null>(null);

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setStatus(await getDictationStatus());
		} catch {
			setStatus(null);
		}
	}, []);

	useEffect(() => {
		// The setting is saved a moment after it changes; look after that.
		const timer = window.setTimeout(() => void refresh(), 700);
		return () => window.clearTimeout(timer);
	}, [enabled, keys, refresh]);

	// Access is granted in System Settings, often without coming back to this
	// window; checking keeps dictation from waiting for a click to start.
	const isWaitingForAccess =
		enabled &&
		status !== null &&
		status.supported &&
		(!status.running || !status.microphone || !status.accessibility);
	useEffect(() => {
		if (!isWaitingForAccess) return;
		const timer = window.setInterval(() => void refresh(), 2000);
		return () => window.clearInterval(timer);
	}, [isWaitingForAccess, refresh]);

	useEffect(() => {
		const onFocus = () => void refresh();
		window.addEventListener("focus", onFocus);
		return () => window.removeEventListener("focus", onFocus);
	}, [refresh]);

	const requestAccess = useCallback((): void => {
		void requestDictationAccess()
			.then(setStatus)
			.catch(() => undefined);
	}, []);

	const openSettings = useCallback((): void => {
		void openPrivacySettings().catch(() => undefined);
	}, []);

	const changeKey = useCallback(
		(second: boolean, setting: string): void => {
			void changeDictationKey(second, setting)
				.then(() => refresh())
				.catch(() => undefined);
		},
		[refresh],
	);

	const removeSecondKey = useCallback((): void => {
		void removeSecondDictationKey()
			.then(() => refresh())
			.catch(() => undefined);
	}, [refresh]);

	const openKeyboard = useCallback((): void => {
		void openKeyboardSettings().catch(() => undefined);
	}, []);

	return {
		status,
		refresh,
		requestAccess,
		openPrivacySettings: openSettings,
		openKeyboardSettings: openKeyboard,
		changeKey,
		removeSecondKey,
	};
}
