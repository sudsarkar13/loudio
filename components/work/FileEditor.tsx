"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Code, Download, Eye } from "lucide-react";

import { RichText } from "@/components/work/RichText";
import { exportTextFile, readFile, writeFile } from "@/lib/tauri";
import type { FilePlace } from "@/lib/tauri/types";

const SAVE_AFTER_MS = 800;

/**
 * One file: read, corrected and saved by itself; pages and notes also as they
 * look. `changedAt` says the file may be different now.
 */
export function FileEditor({ place, path, changedAt }: { place: FilePlace; path: string; changedAt: unknown }) {
	const isPage = /\.html?$/i.test(path);
	const isNote = /\.(md|txt)$/i.test(path);
	const [text, setText] = useState<string | null>(null);
	const [problem, setProblem] = useState<string>("");
	const [looks, setLooks] = useState<boolean>(isPage || isNote);
	// What is on disk, as far as is known here.
	const saved = useRef<string>("");
	const draft = useRef<string | null>(null);
	const at = JSON.stringify(place);

	const load = useCallback(async () => {
		try {
			const now = await readFile(JSON.parse(at) as FilePlace, path);
			saved.current = now;
			draft.current = now;
			setText(now);
			setProblem("");
		} catch (failure) {
			setText(null);
			setProblem(String(failure));
		}
	}, [at, path]);

	const save = useCallback(async () => {
		const now = draft.current;
		if (now === null || now === saved.current) return;
		try {
			await writeFile(JSON.parse(at) as FilePlace, path, saved.current, now);
			saved.current = now;
			setProblem("");
		} catch (failure) {
			setProblem(String(failure));
		}
	}, [at, path]);

	useEffect(() => {
		// Typed here and not saved yet: that is kept, and saving says if the
		// file changed.
		if (draft.current !== null && draft.current !== saved.current) return;
		void load();
	}, [load, changedAt]);

	useEffect(() => {
		if (text === null) return;
		const timer = window.setTimeout(() => void save(), SAVE_AFTER_MS);
		return () => window.clearTimeout(timer);
	}, [text, save]);

	// Going to another file saves this one.
	useEffect(
		() => () => {
			void save();
			draft.current = null;
		},
		[save],
	);

	const extension = path.slice(path.lastIndexOf(".") + 1);
	return (
		<div className="file-view">
			<div className="file-bar">
				<span className="file-path">{path}</span>
				<span className="work-space" />
				{isPage || isNote ?
					<button
						type="button"
						className="work-icon"
						data-tip={looks ? "Edit the text" : "See how it looks"}
						aria-label={looks ? "Edit the text" : "See how it looks"}
						onClick={() => setLooks(!looks)}>
						{looks ?
							<Code size={15} aria-hidden="true" />
						:	<Eye size={15} aria-hidden="true" />}
					</button>
				:	null}
				<button
					type="button"
					className="work-icon"
					data-tip="Save a copy…"
					aria-label="Save a copy"
					disabled={text === null}
					onClick={() =>
						void exportTextFile(path.slice(path.lastIndexOf("/") + 1), text ?? "", {
							name: extension.toUpperCase(),
							extensions: [extension],
						}).catch((failure) => setProblem(String(failure)))
					}>
					<Download size={15} aria-hidden="true" />
				</button>
			</div>
			{problem ?
				<p className="app-status app-status-error" role="alert">
					{problem}{" "}
					{text !== null ?
						<button type="button" className="link-btn" onClick={() => void load()}>
							Open it as it is now
						</button>
					:	null}
				</p>
			:	null}
			{text === null ?
				null
			: looks && isPage ?
				// Nothing in the page can run or reach out: it has no permissions at all.
				<iframe className="page-view" title={path} sandbox="" srcDoc={text} />
			: looks ?
				<div className="paper">
					<RichText text={text} />
				</div>
			:	<textarea
					className="file-text"
					aria-label={path}
					spellCheck={false}
					value={text}
					onChange={(event) => {
						draft.current = event.target.value;
						setText(event.target.value);
					}}
					onBlur={() => void save()}
				/>
			}
		</div>
	);
}
