"use client";

import { getCurrentWindow } from "@tauri-apps/api/window";
import { exit } from "@tauri-apps/plugin-process";

import { invokeCommand, isTauriRuntime } from "@/lib/tauri/runtime";

export function isLinuxDesktop(): boolean {
	if (typeof navigator === "undefined") return false;
	return isTauriRuntime() && /linux/i.test(navigator.userAgent);
}

/**
 * Shows or hides the in-window menu bar.
 *
 * Linux and Windows draw the menu inside the window; macOS keeps it app-wide in
 * the system bar, where hiding it would strip the menu with nothing to replace
 * it. So this is a no-op off Linux.
 */
export async function setDesktopMenuBarVisible(
	visible: boolean,
): Promise<void> {
	if (!isLinuxDesktop()) return;

	try {
		await invokeCommand<void>("set_window_menu_visible", { visible });
	} catch {
		// Menu visibility is cosmetic; never block the UI on it.
	}
}

export async function minimizeDesktopAppWindow(): Promise<void> {
	if (!isTauriRuntime()) return;
	await getCurrentWindow().minimize();
}

/**
 * Quits Loudio. Closing the window is not enough: with "keep running" on, a
 * close only hides it in the tray.
 */
export async function closeDesktopApp(): Promise<void> {
	if (!isTauriRuntime()) return;
	await exit(0);
}
