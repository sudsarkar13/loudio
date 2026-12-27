"use client";

import { getCurrentWindow } from "@tauri-apps/api/window";
import { exit } from "@tauri-apps/plugin-process";

import { invokeCommand, isAndroidRuntime, isTauriRuntime } from "@/lib/tauri/runtime";

export function isLinuxDesktop(): boolean {
	if (typeof navigator === "undefined") return false;
	return isTauriRuntime() && /linux/i.test(navigator.userAgent);
}

export function isWindowsDesktop(): boolean {
	if (typeof navigator === "undefined") return false;
	return isTauriRuntime() && /windows/i.test(navigator.userAgent);
}

/**
 * Whether the page draws the window's own buttons and menu: on Linux and
 * Windows the window has no frame, and only macOS has a menu bar.
 */
export function hasOwnWindowFrame(): boolean {
	return isLinuxDesktop() || isWindowsDesktop();
}

/**
 * Shows or hides the in-window menu bar. Only Linux has one to hide; macOS
 * keeps it in the system bar, and Windows has the menu button alone.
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

/** Closes the window; with "keep running" on, Loudio stays in the tray. */
export async function closeDesktopAppWindow(): Promise<void> {
	if (!isTauriRuntime()) return;
	await getCurrentWindow().close();
}

/** Tells whether the window fills the screen, now and after each change. */
export function watchWindowFull(callback: (isFull: boolean) => void): () => void {
	if (!isTauriRuntime()) return () => {};
	const shown = getCurrentWindow();
	const tell = () =>
		void Promise.all([shown.isMaximized(), shown.isFullscreen()])
			.then((full) => callback(full.includes(true)))
			.catch(() => undefined);
	tell();
	let stop: (() => void) | null = null;
	let disposed = false;
	void shown.onResized(tell).then((dispose) => {
		if (disposed) dispose();
		else stop = dispose;
	});
	return () => {
		disposed = true;
		stop?.();
	};
}

/** Fills the screen with the window, unless it does already. Not full screen. */
export async function fillDesktopAppWindow(): Promise<void> {
	if (!isTauriRuntime() || isAndroidRuntime()) return;
	const shown = getCurrentWindow();
	if ((await shown.isFullscreen()) || (await shown.isMaximized())) return;
	await shown.maximize();
}

/** Fills the screen with the window, or puts it back. */
export async function expandDesktopAppWindow(): Promise<void> {
	if (!isTauriRuntime()) return;
	const shown = getCurrentWindow();
	if (await shown.isFullscreen()) await shown.setFullscreen(false);
	else await shown.toggleMaximize();
}

/** Covers the whole screen, top bar and all, or goes back. */
export async function toggleDesktopAppFullscreen(): Promise<void> {
	if (!isTauriRuntime()) return;
	const shown = getCurrentWindow();
	await shown.setFullscreen(!(await shown.isFullscreen()));
}

/** Linux and Windows: does what the key would do, in the text box in use. */
export async function editText(command: "Undo" | "Redo" | "Cut" | "Copy" | "Paste" | "SelectAll"): Promise<void> {
	await invokeCommand<void>("edit_text", { command });
}

/** Follows the mouse with one side or corner of the window until it is let go. */
export async function resizeDesktopAppWindow(
	side: Parameters<ReturnType<typeof getCurrentWindow>["startResizeDragging"]>[0],
): Promise<void> {
	if (!isTauriRuntime()) return;
	await getCurrentWindow().startResizeDragging(side);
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
