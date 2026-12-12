"use client";

import { useState, type Dispatch, type SetStateAction } from "react";

import { exportTextFile, importTextFile } from "@/lib/tauri";
import type { AppSettings } from "@/lib/types";
import { mergeWordFile, readWordFile, writeWordFile, type Merged, type WordFileKind } from "@/lib/word-files";

const FILE_TYPE = { name: "Loudio file", extensions: ["json"] };

function describe({ added, updated, same }: Merged): string {
	if (added + updated + same === 0) return "That file has no entries.";
	if (added + updated === 0) return "Everything in that file is already here.";
	const parts = [
		added > 0 ? `${added} added` : "",
		updated > 0 ? `${updated} updated` : "",
		same > 0 ? `${same} already here` : "",
	];
	return `Imported: ${parts.filter(Boolean).join(", ")}.`;
}

/** Import and Export for the Dictionary or the Snippets, and what came of it. */
export function WordFileButtons({
	kind,
	isEmpty,
	settings,
	setSettings,
}: {
	kind: WordFileKind;
	isEmpty: boolean;
	settings: AppSettings;
	setSettings: Dispatch<SetStateAction<AppSettings>>;
}) {
	const [result, setResult] = useState<{ text: string; failed: boolean } | null>(null);

	async function run(work: () => Promise<string | null>): Promise<void> {
		setResult(null);
		try {
			const text = await work();
			if (text) setResult({ text, failed: false });
		} catch (error) {
			setResult({ text: error instanceof Error ? error.message : String(error), failed: true });
		}
	}

	const importFile = () =>
		run(async () => {
			const text = await importTextFile(FILE_TYPE);
			if (text === null) return null;
			const file = readWordFile(kind, text);
			setSettings((prev) => mergeWordFile(prev, file).settings);
			return describe(mergeWordFile(settings, file));
		});

	const exportFile = () =>
		run(async () => {
			const saved = await exportTextFile(`loudio-${kind}.json`, writeWordFile(kind, settings), FILE_TYPE);
			return saved ? "Exported." : null;
		});

	return (
		<>
			{result ?
				<span className={result.failed ? "word-file-result model-error" : "word-file-result"} role="status">
					{result.text}
				</span>
			:	null}
			<button type="button" className="btn btn-ghost" onClick={() => void importFile()}>
				Import
			</button>
			<button type="button" className="btn btn-ghost" disabled={isEmpty} onClick={() => void exportFile()}>
				Export
			</button>
		</>
	);
}
