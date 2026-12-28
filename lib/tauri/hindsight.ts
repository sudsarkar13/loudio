"use client";

import { invokeCommand } from "@/lib/tauri/runtime";
import type { HindsightLook } from "@/lib/tauri/types";

/** What Loudio noticed about itself. All of it stays on this computer. */

export async function lookAtHindsight(): Promise<HindsightLook> {
	return invokeCommand("hindsight_look");
}

/** Keeps the person's own words and pictures: JPEG, as base64. */
export async function tellHindsight(isWish: boolean, words: string, pictures: string[]): Promise<void> {
	await invokeCommand("hindsight_tell", { isWish, words, pictures });
}

export async function deleteHindsightNote(id: string): Promise<void> {
	await invokeCommand("hindsight_delete", { id });
}

/** A picture of a note, as an address the page can show. */
export async function getHindsightPicture(name: string): Promise<string> {
	return invokeCommand("hindsight_picture", { name });
}
