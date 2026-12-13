"use client";

import { listen } from "@tauri-apps/api/event";

import { invokeCommand, isTauriRuntime } from "@/lib/tauri/runtime";
import type { BrowserState } from "@/lib/tauri/types";

/** The browser in the window. It is not part of this page: the system shows
 *  it over the place given to `placeBrowser`. */

export async function getBrowserState(): Promise<BrowserState | null> {
	return isTauriRuntime() ? invokeCommand("browser_state") : null;
}

/** Goes to an address, or searches for the words; null opens it as it was. */
export async function openInBrowser(typed: string | null): Promise<BrowserState> {
	return invokeCommand("browser_open", { typed });
}

/** Where it goes, in the window's own measure; null hides it. */
export async function placeBrowser(bounds: { x: number; y: number; width: number; height: number } | null): Promise<void> {
	if (isTauriRuntime()) await invokeCommand("browser_place", { bounds });
}

export async function stepBrowser(step: "back" | "forward" | "reload" | "stop"): Promise<void> {
	await invokeCommand("browser_go", { step });
}

/** With `forget`, its cookies and cache are deleted too. */
export async function closeBrowser(forget: boolean): Promise<void> {
	await invokeCommand("browser_close", { forget });
}

/** The page that is open, in the person's own browser. */
export async function openPageOutside(): Promise<void> {
	await invokeCommand("browser_open_outside");
}

export async function listenBrowserState(callback: (state: BrowserState) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<BrowserState>("browser://state", ({ payload }) => callback(payload));
}

/** The model opened a page. */
export async function listenBrowserShow(callback: () => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen("browser://show", callback);
}

export async function zoomBrowser(scale: number): Promise<void> {
	await invokeCommand("browser_zoom", { scale });
}

/** Shows or hides the bar to draw and write on pages with. */
export async function showPageTools(isShown: boolean): Promise<void> {
	await invokeCommand("browser_tools", { isShown });
}

/** The notes made on the page, once the person pressed Add. */
export async function takePageNotes(): Promise<string | null> {
	return invokeCommand("browser_notes");
}
