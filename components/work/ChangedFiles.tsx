"use client";

import { useState } from "react";
import { FileText } from "lucide-react";

import { Counts } from "@/components/work/DiffView";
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
	const shown = showsAll ? files : files.slice(0, FIRST_SHOWN);
	const undo = () => {
		if (files.length > 1 && !isSure) return setIsSure(true);
		setIsSure(false);
		// The latest first: each file then is as the change before left it.
		onUndo(steps.map((step) => step.id).reverse());
	};

	return (
		<section className="changed" aria-label="Changed files">
			<header>
				<span>
					{files.every((file) => file.isNew) ? "Made" : "Changed"} {files.length === 1 ? "1 file" : `${files.length} files`}
				</span>
				{isSure ?
					<button type="button" onClick={() => setIsSure(false)}>
						Keep
					</button>
				:	null}
				<button type="button" disabled={isWorking} onClick={undo}>
					{isSure ? `Undo all ${files.length}?` : "Undo"}
				</button>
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
			</ul>
			{files.length > FIRST_SHOWN ?
				<button type="button" className="changed-more" onClick={() => setShowsAll(!showsAll)}>
					{showsAll ? "Show fewer" : `Show ${files.length - FIRST_SHOWN} more`}
				</button>
			:	null}
			{onViewChanges ?
				<button type="button" className="changed-all" onClick={onViewChanges}>
					View changes <Counts diffs={files.flatMap((file) => file.diffs)} />
				</button>
			:	null}
		</section>
	);
}
