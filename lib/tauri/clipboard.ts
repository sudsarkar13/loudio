"use client";

import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { open, save } from "@tauri-apps/plugin-dialog";
import { readTextFile, writeTextFile } from "@tauri-apps/plugin-fs";

import { isTauriRuntime } from "@/lib/tauri/runtime";

export async function copyToClipboard(text: string): Promise<void> {
	if (!text.trim()) return;

	if (isTauriRuntime()) {
		await writeText(text);
		return;
	}

	if (typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
		await navigator.clipboard.writeText(text);
	}
}

interface FileType {
	name: string;
	extensions: string[];
}

/** The text of a file the person picks; null when they pick none. */
export async function importTextFile(type: FileType): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const path = await open({ multiple: false, filters: [type] });
	return typeof path === "string" ? readTextFile(path) : null;
}

export async function exportTextFile(
	defaultName: string,
	content: string,
	type: FileType = { name: "Text", extensions: ["txt"] },
): Promise<boolean> {
	if (!content.trim()) return false;

	if (isTauriRuntime()) {
		const path = await save({
			defaultPath: defaultName,
			filters: [type],
		});

		if (!path) return false;
		await writeTextFile(path, content);
		return true;
	}

	const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
	const url = URL.createObjectURL(blob);
	const anchor = document.createElement("a");
	anchor.href = url;
	anchor.download = defaultName;
	anchor.click();
	URL.revokeObjectURL(url);
	return true;
}
