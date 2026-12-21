"use client";

import { useEffect, useState } from "react";
import { Pencil, Trash2 } from "lucide-react";

import { EmptyState, Select, SettingGroup, SettingRow, Switch } from "@/components/home/parts";
import {
	checkMemoryImport,
	deleteMemoryNote,
	exportMemory,
	importMemory,
	listMemory,
	saveMemoryNote,
} from "@/lib/tauri";
import { exportTextFile, importTextFile } from "@/lib/tauri/clipboard";
import type { MemoryImport, MemoryKind, MemoryNote } from "@/lib/tauri/types";

const MOST_NOTES = 200;
const MOST_CHARS = 160;
const FILE_TYPE = { name: "Loudio memory", extensions: ["json"] };

const KINDS: Array<{ value: MemoryKind; label: string }> = [
	{ value: "person", label: "About you" },
	{ value: "work", label: "Work" },
	{ value: "likes", label: "Likes" },
	{ value: "other", label: "Other" },
];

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

/** What Chat remembers about the person: the notes, and the file they are in. */
export function MemorySettings({ learn, onLearn }: MemorySettingsProps) {
	const [notes, setNotes] = useState<MemoryNote[] | null>(null);
	const [text, setText] = useState<string>("");
	const [kind, setKind] = useState<MemoryKind>("person");
	const [editing, setEditing] = useState<number | null>(null);
	const [problem, setProblem] = useState<string>("");
	const [said, setSaid] = useState<string>("");
	const [importing, setImporting] = useState<{ text: string; found: MemoryImport } | null>(null);

	useEffect(() => {
		listMemory()
			.then(setNotes)
			.catch((error: unknown) => {
				setNotes([]);
				setProblem(String(error));
			});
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

	function cancelEdit() {
		setEditing(null);
		setText("");
		setKind("person");
	}

	const save = () =>
		act(async () => {
			setNotes(await saveMemoryNote(editing, text, kind));
			cancelEdit();
		});

	function edit(note: MemoryNote) {
		setEditing(note.number);
		setText(note.text);
		setKind(note.kind);
	}

	const remove = (note: MemoryNote) =>
		act(async () => {
			setNotes(await deleteMemoryNote(note.number));
			if (editing === note.number) cancelEdit();
		});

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
			setNotes(await listMemory());
			setSaid([`Imported: ${inShort(found)}.`, refusedLine(found.rejected)].filter(Boolean).join(" "));
		});

	const exportFile = () =>
		act(async () => {
			if (await exportTextFile("memory.json", await exportMemory(), FILE_TYPE)) setSaid("Exported.");
		});

	const isFull = (notes?.length ?? 0) >= MOST_NOTES;
	const kindLabel = (value: MemoryKind) => KINDS.find((item) => item.value === value)?.label ?? value;

	return (
		<>
			<SettingGroup
				title="Memory"
				info="Short notes Chat keeps about you, in memory.json on this computer. Loudio gives each chat the notes most related to it, not all of them every time. Notes never go to a website, are never sent anywhere and are never used for training.">
				<SettingRow
					title="Learn from chats"
					hint="Chat remembers lasting facts you tell it about yourself, shows each one, and can undo it. It asks before it changes or forgets a note. Turning this off keeps the notes you have.">
					<Switch label="Learn from chats" checked={learn} onChange={onLearn} />
				</SettingRow>
				<SettingRow
					title="Memory file"
					hint="Export a copy to keep or to use on another computer. Import adds the notes of a file to these, after you see what it brings.">
					<button type="button" className="btn btn-ghost" onClick={chooseFile}>
						Import
					</button>
					<button type="button" className="btn btn-ghost" disabled={!notes?.length} onClick={exportFile}>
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

			<SettingGroup title={notes ? `Notes (${notes.length} of ${MOST_NOTES})` : "Notes"}>
				<form
					className="add-form memory-add"
					onSubmit={(event) => {
						event.preventDefault();
						void save();
					}}>
					<label className="add-field">
						<span className="label">{editing === null ? "Something to remember" : "The note"}</span>
						<input
							className="field"
							value={text}
							maxLength={MOST_CHARS}
							placeholder="Works as a nurse"
							onChange={(event) => setText(event.target.value)}
						/>
					</label>
					<Select label="Kind" value={kind} onChange={(value) => setKind(value as MemoryKind)}>
						{KINDS.map((item) => (
							<option key={item.value} value={item.value}>
								{item.label}
							</option>
						))}
					</Select>
					<button
						type="submit"
						className="btn btn-primary"
						disabled={!text.trim() || (editing === null && isFull)}>
						{editing === null ? "Add" : "Save"}
					</button>
					{editing !== null ?
						<button type="button" className="btn btn-ghost" onClick={cancelEdit}>
							Cancel
						</button>
					:	null}
				</form>
				{problem ?
					<p className="setting-problem" role="alert">
						{problem}
					</p>
				: said ?
					<p className="setting-note" role="status">
						{said}
					</p>
				: isFull ?
					<p className="setting-note">The memory is full. Delete notes you no longer need to make room.</p>
				:	null}
				{notes === null ?
					null
				: notes.length === 0 ?
					<EmptyState title="Nothing remembered yet">
						Notes you add here, and what Chat remembers from what you tell it, show up in this list.
					</EmptyState>
				:	<ul className="list memory-list">
						{[...notes].reverse().map((note) => (
							<li className="list-row" key={note.number}>
								<span className="list-row-main">
									{note.text}
									<span className="chip chip-quiet">{kindLabel(note.kind)}</span>
								</span>
								<button
									type="button"
									className="icon-btn"
									aria-label={`Edit “${note.text}”`}
									onClick={() => edit(note)}>
									<Pencil size={15} />
								</button>
								<button
									type="button"
									className="icon-btn"
									aria-label={`Delete “${note.text}”`}
									onClick={() => void remove(note)}>
									<Trash2 size={15} />
								</button>
							</li>
						))}
					</ul>
				}
			</SettingGroup>
		</>
	);
}
