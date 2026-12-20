"use client";

import { useState } from "react";
import { Brain, BrushCleaning, FileText, OctagonX } from "lucide-react";

import { Counts } from "@/components/work/DiffView";
import { canUndo, isClean, isSystemChange, STOP } from "@/components/work/Steps";
import type { ChatStep } from "@/lib/tauri/types";

const FIRST_SHOWN = 3;

interface FileSum {
	path: string;
	isNew: boolean;
	diffs: Array<{ added: number; removed: number }>;
}

/** One row a file, however often it was changed. */
function byFile(steps: ChatStep[]): FileSum[] {
	const files = new Map<string, FileSum>();
	for (const { change } of steps) {
		if (!change) continue;
		const file = files.get(change.path) ?? { path: change.path, isNew: change.isNew, diffs: [] };
		file.diffs.push(change.diff);
		files.set(change.path, file);
	}
	return [...files.values()];
}

const plural = (count: number, one: string) => (count === 1 ? `1 ${one}` : `${count} ${one}s`);

/** "Changed 2 files, 1 note, cleaned Loudio's files, closed a program" */
function heading(files: FileSum[], others: ChatStep[]): string {
	const notes = others.filter((step) => !isSystemChange(step.tool)).length;
	const parts = [
		files.length > 0 && `${files.every((file) => file.isNew) ? "made" : "changed"} ${plural(files.length, "file")}`,
		notes > 0 && `${files.length > 0 ? "" : "changed "}${plural(notes, "note")}`,
		others.some((step) => step.tool === "clean_loudio_files") && "cleaned Loudio's files",
		others.some((step) => step.tool === "clean_computer") && "cleaned the computer",
		others.some((step) => step.tool === STOP) && "closed a program",
	].filter(Boolean);
	const text = parts.join(", ");
	return text.charAt(0).toUpperCase() + text.slice(1);
}

/** What an answer changed, in one card, with Undo for all of it. */
export function ChangedFiles({
	steps,
	isWorking,
	onOpenFile,
	onUndo,
	onViewChanges,
}: {
	steps: ChatStep[];
	isWorking: boolean;
	onOpenFile: (path: string) => void;
	onUndo: (steps: string[]) => void;
	/** None where there is no list of changes. */
	onViewChanges?: () => void;
}) {
	const [showsAll, setShowsAll] = useState<boolean>(false);
	// Several files at once take a second press.
	const [isSure, setIsSure] = useState<boolean>(false);
	const files = byFile(steps);
	const others = steps.filter((step) => !step.change);
	const undoable = steps.filter(canUndo);
	const count = files.length + others.filter(canUndo).length;
	const rows = files.length + others.length;
	const shown = showsAll ? files : files.slice(0, FIRST_SHOWN);
	const shownOthers = showsAll ? others : others.slice(0, Math.max(0, FIRST_SHOWN - shown.length));
	const undo = () => {
		if (count > 1 && !isSure) return setIsSure(true);
		setIsSure(false);
		// The latest first: each file then is as the change before left it.
		onUndo(undoable.map((step) => step.id).reverse());
	};

	return (
		<section className="changed" aria-label="Changes">
			<header>
				<span>{heading(files, others)}</span>
				{isSure ?
					<button type="button" onClick={() => setIsSure(false)}>
						Keep
					</button>
				:	null}
				{count > 0 ?
					<button type="button" disabled={isWorking} onClick={undo}>
						{isSure ? `Undo all ${count}?` : "Undo"}
					</button>
				:	null}
			</header>
			<ul>
				{shown.map((file) => {
					const name = file.path.split("/").at(-1);
					const folder = file.path.slice(0, -(name?.length ?? 0) - 1);
					return (
						<li key={file.path}>
							<button type="button" title={file.path} onClick={() => onOpenFile(file.path)}>
								<FileText size={14} aria-hidden="true" />
								<span className="changed-name">{name}</span>
								<span className="changed-folder">{folder}</span>
								{file.isNew ?
									<em>New</em>
								:	null}
								<Counts diffs={file.diffs} />
							</button>
						</li>
					);
				})}
				{shownOthers.map((step) => (
					<li key={step.id}>
						<div className="changed-row" title={step.label}>
							{isClean(step.tool) ?
								<BrushCleaning size={14} aria-hidden="true" />
							: step.tool === STOP ?
								<OctagonX size={14} aria-hidden="true" />
							:	<Brain size={14} aria-hidden="true" />}
							<span className="changed-what">{step.label}</span>
							{canUndo(step) ?
								null
							:	<em>Can&rsquo;t be undone</em>}
						</div>
					</li>
				))}
			</ul>
			{rows > FIRST_SHOWN ?
				<button type="button" className="changed-more" onClick={() => setShowsAll(!showsAll)}>
					{showsAll ? "Show fewer" : `Show ${rows - FIRST_SHOWN} more`}
				</button>
			:	null}
			{onViewChanges && files.length > 0 ?
				<button type="button" className="changed-all" onClick={onViewChanges}>
					View changes <Counts diffs={files.flatMap((file) => file.diffs)} />
				</button>
			:	null}
		</section>
	);
}
