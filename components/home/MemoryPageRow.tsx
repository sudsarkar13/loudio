"use client";

import { useState } from "react";

import { SettingRow } from "@/components/home/parts";
import type { MemoryPage } from "@/lib/tauri/types";

interface MemoryPageRowProps {
	page: MemoryPage;
	/** Reads the files again, so the page opens as it is now. */
	onOpen: () => Promise<MemoryPage | undefined>;
	/** `was` is what the page said when it was opened. */
	onSave: (was: string, text: string) => Promise<void>;
}

/** One topic's file: a line about what is in it, then the whole page to change. */
export function MemoryPageRow({ page, onOpen, onSave }: MemoryPageRowProps) {
	const [opened, setOpened] = useState<string | null>(null);
	const [text, setText] = useState<string>("");
	const [problem, setProblem] = useState<string>("");

	// A line Chat is not given may be a password, so it shows only on the open page.
	const lines = page.text.split("\n").filter((line) => line && !page.left.includes(line));

	async function open() {
		const now = (await onOpen())?.text;
		if (now === undefined) return;
		setProblem("");
		setText(now);
		setOpened(now);
	}

	async function save() {
		if (opened === null) return;
		try {
			await onSave(opened, text);
			setOpened(null);
		} catch (error) {
			setProblem(String(error));
		}
	}

	if (opened === null) {
		return (
			<SettingRow
				title={page.title}
				hint={lines.length > 0 ? <span className="memory-page-lines">{lines.join(" · ")}</span> : "Nothing yet"}>
				<button type="button" className="btn btn-ghost" aria-label={`Open ${page.title}`} onClick={() => void open()}>
					Open
				</button>
			</SettingRow>
		);
	}

	return (
		<div className="memory-page">
			<label className="add-field">
				<span className="setting-row-title">{page.title}</span>
				<textarea
					className="textarea"
					autoFocus
					rows={Math.min(Math.max(text.split("\n").length + 1, 5), 14)}
					value={text}
					placeholder="One thing to a line"
					onChange={(event) => setText(event.target.value)}
				/>
			</label>
			{page.left.length > 0 ?
				<p className="setting-row-hint">
					Chat is not given: {page.left.map((line) => `“${line}”`).join(", ")}. Passwords, PINs and lines over 300 characters
					are never used.
				</p>
			:	null}
			{problem ?
				<p className="setting-problem" role="alert">
					{problem}
				</p>
			:	null}
			<div className="setting-row-control">
				<button type="button" className="btn btn-primary" disabled={text === opened} onClick={() => void save()}>
					Save
				</button>
				<button type="button" className="btn btn-ghost" onClick={() => setOpened(null)}>
					Cancel
				</button>
			</div>
		</div>
	);
}
