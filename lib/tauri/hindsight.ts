"use client";

import { listen } from "@tauri-apps/api/event";

import { invokeCommand, isTauriRuntime } from "@/lib/tauri/runtime";
import type { HindsightIssueState, HindsightLook } from "@/lib/tauri/types";

/** What Loudio noticed about itself. All of it stays on this computer. */

export async function lookAtHindsight(): Promise<HindsightLook> {
	return invokeCommand("hindsight_look");
}

/** Keeps the person's own words and pictures: JPEG, as base64. */
export async function tellHindsight(isWish: boolean, words: string, pictures: string[]): Promise<void> {
	await invokeCommand("hindsight_tell", { isWish, words, pictures });
}

/** Keeps an issue as the person left it. `pictures` are those that stay, by name. */
export async function saveHindsightIssue(
	id: string,
	issue: { title: string; text: string; pictures: string[]; added: string[]; state: HindsightIssueState },
): Promise<void> {
	await invokeCommand("hindsight_issue", { id, issue });
}

/** Makes an issue of a note Loudio did not offer by itself, or that was dropped. */
export async function prepareHindsightIssue(id: string): Promise<void> {
	await invokeCommand("hindsight_prepare", { id });
}

/** Fires with the id of a failure that has no picture yet. */
export async function listenHindsightFailed(callback: (id: string) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<string>("hindsight://failed", (event) => callback(event.payload));
}

/** This window as a PNG, as base64. Nothing in it is covered yet. */
export async function shootWindow(): Promise<string> {
	return invokeCommand("hindsight_shoot");
}

/** Keeps a picture of the window with the failure it shows: JPEG, as base64. */
export async function keepHindsightShot(id: string, picture: string): Promise<void> {
	await invokeCommand("hindsight_shot", { id, picture });
}

export async function deleteHindsightNote(id: string): Promise<void> {
	await invokeCommand("hindsight_delete", { id });
}

/** A picture of a note, as an address the page can show. */
export async function getHindsightPicture(name: string): Promise<string> {
	return invokeCommand("hindsight_picture", { name });
}
