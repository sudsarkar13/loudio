"use client";

import { useEffect, useState } from "react";
import { MemoryPageRow } from "@/components/home/MemoryPageRow";
import { SettingGroup, SettingRow, Switch } from "@/components/home/parts";
import {
	checkMemoryImport,
	exportMemory,
	importMemory,
	memoryPages,
	saveMemoryPage,
	showMemoryFolder,
} from "@/lib/tauri";
import { exportTextFile, importTextFile } from "@/lib/tauri/clipboard";
import type { MemoryImport, MemoryPage } from "@/lib/tauri/types";

const MOST_LINES = 200;
const FILE_TYPE = { name: "Loudio memory", extensions: ["json"] };

const notesCount = (count: number) => (count === 1 ? "1 note" : `${count} notes`);

/** "3 new, 1 changed, 2 already here" */
function inShort(found: MemoryImport): string {
	const parts = [
		found.added.length > 0 && `${found.added.length} new`,
		found.changed.length > 0 && `${found.changed.length} changed`,
		found.same > 0 && `${found.same} already here`,
	].filter(Boolean);
	return parts.length > 0 ? parts.join(", ") : "nothing";
}

function refusedLine(count: number): string | null {
	if (count === 0) return null;
	return `${notesCount(count)} could not be read or may not be kept. They are in memory.rejected.json in Loudio's data folder.`;
}

interface MemorySettingsProps {
	learn: boolean;
	onLearn: (learn: boolean) => void;
}

/** What Chat remembers about the person: a file for each topic. */
export function MemorySettings({ learn, onLearn }: MemorySettingsProps) {
	const [pages, setPages] = useState<MemoryPage[]>([]);
	const [problem, setProblem] = useState<string>("");
	const [said, setSaid] = useState<string>("");
	const [importing, setImporting] = useState<{ text: string; found: MemoryImport } | null>(null);

	useEffect(() => {
		memoryPages()
			.then(setPages)
			.catch((error: unknown) => setProblem(String(error)));
	}, []);

	async function act(doing: () => Promise<void>) {
		setProblem("");
		setSaid("");
		try {
			await doing();
		} catch (error) {
			setProblem(String(error));
		}
	}

	async function openPage(kind: MemoryPage["kind"]) {
		let now: MemoryPage[] = [];
		await act(async () => {
			now = await memoryPages();
			setPages(now);
		});
		return now.find((page) => page.kind === kind);
	}

	const chooseFile = () =>
		act(async () => {
			const chosen = await importTextFile(FILE_TYPE);
			if (chosen === null) return;
			setImporting({ text: chosen, found: await checkMemoryImport(chosen) });
		});

	const confirmImport = () =>
		act(async () => {
			if (!importing) return;
			const found = await importMemory(importing.text);
			setImporting(null);
			setPages(await memoryPages());
			setSaid([`Imported: ${inShort(found)}.`, refusedLine(found.rejected)].filter(Boolean).join(" "));
		});

	const exportFile = () =>
		act(async () => {
			if (await exportTextFile("memory.json", await exportMemory(), FILE_TYPE)) setSaid("Exported.");
		});

	const lines = pages.reduce((sum, page) => sum + (page.text ? page.text.split("\n").length : 0), 0);

	return (
		<>
			<SettingGroup
				title="Memory"
				info="Text files on this computer, one for each topic, with one thing to a line. Loudio gives each chat the lines most related to it, not all of them every time. They never go to a website, are never sent anywhere and are never used for training.">
				<SettingRow
					title="Learn from chats"
					hint="Chat remembers lasting facts you tell it about yourself, shows each one, and can undo it. It asks before it changes or forgets one. Turning this off keeps what is there.">
					<Switch label="Learn from chats" checked={learn} onChange={onLearn} />
				</SettingRow>
				<SettingRow
					title="Another computer"
					hint="Export everything as one file to keep or to use there. Import adds what is in such a file, after you see what it brings.">
					<button type="button" className="btn btn-ghost" onClick={chooseFile}>
						Import
					</button>
					<button type="button" className="btn btn-ghost" disabled={lines === 0} onClick={exportFile}>
						Export
					</button>
				</SettingRow>
				{importing ?
					<div className="setting-row memory-import" role="group" aria-label="Import">
						<div className="setting-row-text">
							<div className="setting-row-title">Import: {inShort(importing.found)}</div>
							<ul className="memory-import-list">
								{importing.found.added.map((note) => (
									<li key={`added-${note.number}`}>{note.text}</li>
								))}
								{importing.found.changed.map((note) => (
									<li key={`changed-${note.number}`}>
										<span className="muted">Changed: </span>
										{note.text}
									</li>
								))}
							</ul>
							{refusedLine(importing.found.rejected) ?
								<div className="setting-row-hint">{refusedLine(importing.found.rejected)}</div>
							:	null}
						</div>
						<div className="setting-row-control">
							<button
								type="button"
								className="btn btn-primary"
								disabled={importing.found.added.length + importing.found.changed.length === 0}
								onClick={confirmImport}>
								Import them
							</button>
							<button type="button" className="btn btn-ghost" onClick={() => setImporting(null)}>
								Cancel
							</button>
						</div>
					</div>
				:	null}
			</SettingGroup>

			<SettingGroup title={`Files (${lines} of ${MOST_LINES} lines)`}>
				{pages.map((page) => (
					<MemoryPageRow
						key={page.kind}
						page={page}
						onOpen={() => openPage(page.kind)}
						onSave={async (was, text) => setPages(await saveMemoryPage(page.kind, was, text))}
					/>
				))}
				<SettingRow title="The files themselves" hint="Change them in any text editor. Chat reads them again for each message.">
					<button type="button" className="btn btn-ghost" onClick={() => void act(showMemoryFolder)}>
						Open folder
					</button>
				</SettingRow>
				{problem ?
					<p className="setting-problem" role="alert">
						{problem}
					</p>
				: said ?
					<p className="setting-note" role="status">
						{said}
					</p>
				:	null}
			</SettingGroup>
		</>
	);
}
