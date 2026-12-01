"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

import { getInstallInfo, isAndroidRuntime, isTauriRuntime } from "@/lib/tauri";
import { describeError, logDiagnostic } from "@/lib/diagnostics";
import {
	AUTO_UPDATE_STORAGE_KEY,
	UPDATE_INSTALLED_EVENT,
} from "@/components/transcription-studio/constants";

const CHECK_EVERY_MS = 24 * 60 * 60 * 1000;
// A short tick rather than one day-long timer: timers stall while the machine
// sleeps, and a failed check should be retried well before tomorrow.
const TICK_MS = 60 * 60 * 1000;
// Without these a stalled connection would block every later check.
const CHECK_TIMEOUT_MS = 30 * 1000;
const DOWNLOAD_TIMEOUT_MS = 10 * 60 * 1000;

export type AutoUpdateStage =
	| "idle"
	| "ready"
	| "installing"
	/** On disk already; only a restart is left. */
	| "installed"
	| "failed";

export interface UseAutoUpdateResult {
	/** False for Snap, Flatpak, web preview and development builds. */
	isSupported: boolean;
	isEnabled: boolean;
	setEnabled: (enabled: boolean) => void;
	stage: AutoUpdateStage;
	version: string;
	/**
	 * `canRestart` is asked again after installing, because work may have
	 * started in the meantime.
	 */
	installAndRestart: (canRestart: () => boolean) => Promise<void>;
}

/**
 * Checks on launch and daily, downloads in the background, and installs only
 * when asked.
 */
export function useAutoUpdate(): UseAutoUpdateResult {
	const [isSupported, setIsSupported] = useState<boolean>(false);
	const [isEnabled, setIsEnabled] = useState<boolean>(true);
	const [stage, setStage] = useState<AutoUpdateStage>("idle");
	const [version, setVersion] = useState<string>("");

	const updateRef = useRef<Update | null>(null);
	const isCheckingRef = useRef<boolean>(false);
	const lastCheckedRef = useRef<number>(0);
	const isInstalledRef = useRef<boolean>(false);

	useEffect(() => {
		setIsEnabled(
			window.localStorage.getItem(AUTO_UPDATE_STORAGE_KEY) !== "false",
		);
		// Tauri's updater has no Android support.
		if (!isTauriRuntime() || isAndroidRuntime()) return;
		if (process.env.NODE_ENV === "development") return;
		void getInstallInfo()
			.then((info) => setIsSupported(info.flavor === "native"))
			.catch(() => setIsSupported(false));
	}, []);

	const setEnabled = useCallback((enabled: boolean): void => {
		setIsEnabled(enabled);
		window.localStorage.setItem(AUTO_UPDATE_STORAGE_KEY, String(enabled));
	}, []);

	// The readiness window can install on its own. What was downloaded here is
	// then stale, and installing it could move the app backwards.
	useEffect(() => {
		if (!isTauriRuntime()) return;
		const unlisten = listen<string>(UPDATE_INSTALLED_EVENT, (event) => {
			updateRef.current = null;
			isInstalledRef.current = true;
			setVersion(event.payload);
			setStage("installed");
		});
		return () => {
			void unlisten.then((stop) => stop());
		};
	}, []);

	const checkAndDownload = useCallback(async (): Promise<void> => {
		// An update is already waiting for the user.
		if (isCheckingRef.current || updateRef.current || isInstalledRef.current) {
			return;
		}
		isCheckingRef.current = true;
		try {
			const update = await check({ timeout: CHECK_TIMEOUT_MS });
			if (update) {
				await update.download(undefined, { timeout: DOWNLOAD_TIMEOUT_MS });
				if (isInstalledRef.current) return;
				updateRef.current = update;
				setVersion(update.version);
				setStage("ready");
				logDiagnostic("info", "update", "Update downloaded", {
					version: update.version,
				});
			}
			lastCheckedRef.current = Date.now();
		} catch (error) {
			// Offline is normal for this app, so a failure is only logged.
			logDiagnostic("warn", "update", "Automatic update failed", {
				...describeError(error),
			});
		} finally {
			isCheckingRef.current = false;
		}
	}, []);

	useEffect(() => {
		if (!isSupported || !isEnabled) return;
		void checkAndDownload();
		const timer = window.setInterval(() => {
			if (Date.now() - lastCheckedRef.current >= CHECK_EVERY_MS) {
				void checkAndDownload();
			}
		}, TICK_MS);
		return () => window.clearInterval(timer);
	}, [checkAndDownload, isEnabled, isSupported]);

	const installAndRestart = useCallback(
		async (canRestart: () => boolean): Promise<void> => {
			try {
				if (!isInstalledRef.current) {
					const update = updateRef.current;
					if (!update) return;
					setStage("installing");
					// On Windows the installer closes the app here and reopens it,
					// so nothing below runs there.
					await update.install();
					isInstalledRef.current = true;
				}
				if (!canRestart()) {
					setStage("installed");
					return;
				}
				await relaunch();
			} catch (error) {
				// If only the restart failed, the update is still in place.
				setStage(isInstalledRef.current ? "installed" : "failed");
				logDiagnostic("error", "update", "Update install failed", {
					...describeError(error),
				});
			}
		},
		[],
	);

	return {
		isSupported,
		isEnabled,
		setEnabled,
		stage,
		version,
		installAndRestart,
	};
}
