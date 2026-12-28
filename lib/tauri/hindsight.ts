"use client";

import { listen } from "@tauri-apps/api/event";

import { invokeCommand, isTauriRuntime } from "@/lib/tauri/runtime";
import type { HindsightGitHub, HindsightIssueState, HindsightLook, HindsightPosted, HindsightWay } from "@/lib/tauri/types";

/** What Loudio noticed about itself. It stays on this computer, but for the issues
 *  the person posts. */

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

/** The person's own words, tidied by the rewriting model. Nothing is kept yet. */
export async function writeHindsightIssue(id: string): Promise<{ title: string; text: string }> {
	return invokeCommand("hindsight_write", { id });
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

/** The picture that was just pasted, as a PNG in base64, where the web view did not
 *  give it to the page. */
export async function getPastedPicture(): Promise<string | null> {
	return invokeCommand("hindsight_pasted");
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

// --- On GitHub ---

export async function getHindsightGitHub(): Promise<HindsightGitHub> {
	return invokeCommand("hindsight_github");
}

export async function chooseHindsightWay(way: HindsightWay): Promise<void> {
	await invokeCommand("hindsight_way", { way });
}

/** Asks GitHub for a code, which the person types in on its page. */
export async function signInToGitHub(): Promise<{ code: string; turn: number }> {
	return invokeCommand("hindsight_sign_in");
}

/** Ends once the code was typed in, or the sign-in was stopped. */
export async function waitForGitHubSignIn(turn: number): Promise<void> {
	await invokeCommand("hindsight_signed_in", { turn });
}

export async function stopSigningInToGitHub(): Promise<void> {
	await invokeCommand("hindsight_stop_signing_in");
}

export async function signOutOfGitHub(): Promise<void> {
	await invokeCommand("hindsight_sign_out");
}

/** Posts an approved issue. `agreed` is what looks private and may go all the same. */
export async function postHindsightIssue(id: string, agreed: string[]): Promise<HindsightPosted> {
	return invokeCommand("hindsight_post", { id, agreed });
}

/** Opens GitHub's own page for an approved issue, filled in. */
export async function browseHindsightIssue(id: string, agreed: string[]): Promise<HindsightPosted> {
	return invokeCommand("hindsight_browse", { id, agreed });
}

/** The person posted it in the browser, where Loudio does not see it. */
export async function markHindsightIssuePosted(id: string): Promise<void> {
	await invokeCommand("hindsight_posted_there", { id });
}

/** Deletes what was posted. The issue is then as it was before it was approved. */
export async function takeBackHindsightIssue(id: string): Promise<void> {
	await invokeCommand("hindsight_take_back", { id });
}

/** Shows an issue's pictures in a folder, to be dragged into GitHub's page. */
export async function showHindsightPictures(id: string): Promise<void> {
	await invokeCommand("hindsight_show_pictures", { id });
}

/** Opens an issue on GitHub, or without one the page for the code. */
export async function openHindsightGitHub(issue?: number): Promise<void> {
	await invokeCommand("hindsight_open_github", { issue: issue ?? null });
}
