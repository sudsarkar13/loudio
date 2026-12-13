"use client";

import { useState } from "react";
import {
	AtSign,
	ChevronRight,
	Copy,
	Ellipsis,
	FileCode,
	FilePlus,
	FileText,
	FolderClosed,
	FolderOpen,
	FolderPlus,
	Pencil,
	RefreshCw,
	Trash2,
	Upload,
} from "lucide-react";

import { MenuButton } from "@/components/work/Menu";
import { addFiles, binFile, copyFile, createFile, renameFile } from "@/lib/tauri";
import type { FileEntry, FilePlace } from "@/lib/tauri/types";

interface FileTreeProps {
	place: FilePlace;
	files: FileEntry[];
	chosen: string | null;
	onOpen: (path: string) => void;
	onChanged: () => Promise<void>;
	onProblem: (text: string) => void;
	/** Adds it to the message being written. */
	onMention?: (path: string) => void;
}

/** A name being typed: for something new in `folder`, or instead of `from`. */
type Naming = { folder: string; isFolder: boolean; from?: string };

const parentOf = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf("/")));
const nameOf = (path: string): string => path.slice(path.lastIndexOf("/") + 1);
const join = (folder: string, name: string): string => (folder ? `${folder}/${name}` : name);

function NameField({ initial, label, onDone }: { initial: string; label: string; onDone: (name: string | null) => void }) {
	const [name, setName] = useState<string>(initial);
	return (
		<input
			autoFocus
			className="tree-name"
			aria-label={label}
			placeholder={label}
			value={name}
			spellCheck={false}
			onChange={(event) => setName(event.target.value)}
			onFocus={(event) => {
				const dot = initial.lastIndexOf(".");
				event.target.setSelectionRange(0, dot > 0 ? dot : initial.length);
			}}
			onBlur={() => onDone(name.trim() || null)}
			onKeyDown={(event) => {
				if (event.key === "Enter") event.currentTarget.blur();
				if (event.key === "Escape") {
					event.stopPropagation();
					onDone(null);
				}
			}}
		/>
	);
}

/** The files of a folder, and everything that can be done with them. */
export function FileTree({ place, files, chosen, onOpen, onChanged, onProblem, onMention }: FileTreeProps) {
	const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
	const [naming, setNaming] = useState<Naming | null>(null);

	const run = async (doing: () => Promise<unknown>) => {
		try {
			await doing();
			onProblem("");
		} catch (failure) {
			onProblem(String(failure));
		}
		await onChanged();
	};
	const bring = (folder: string) => void run(() => addFiles(place, folder));
	const finish = (name: string | null) => {
		const now = naming;
		setNaming(null);
		if (!now || !name) return;
		const path = join(now.folder, name);
		if (now.from) {
			if (path === now.from) return;
			const from = now.from;
			void run(async () => {
				await renameFile(place, from, path);
				if (chosen === from) onOpen(path);
			});
		} else {
			void run(async () => {
				await createFile(place, path, now.isFolder);
				if (!now.isFolder) onOpen(path);
			});
		}
	};
	const toggle = (path: string) =>
		setClosed((now) => {
			const next = new Set(now);
			if (!next.delete(path)) next.add(path);
			return next;
		});

	const isShown = (path: string): boolean => {
		for (let folder = parentOf(path); folder; folder = parentOf(folder)) if (closed.has(folder)) return false;
		return true;
	};
	const depth = (path: string): number => path.split("/").length - 1;

	return (
		<div className="tree">
			<div className="tree-bar">
				<button
					type="button"
					className="work-icon"
					data-tip="New file"
					aria-label="New file"
					onClick={() => setNaming({ folder: "", isFolder: false })}>
					<FilePlus size={15} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip="New folder"
					aria-label="New folder"
					onClick={() => setNaming({ folder: "", isFolder: true })}>
					<FolderPlus size={15} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip="Add files from this computer"
					aria-label="Add files from this computer"
					onClick={() => bring("")}>
					<Upload size={15} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip="Read the folder again"
					aria-label="Read the folder again"
					onClick={() => void onChanged()}>
					<RefreshCw size={15} aria-hidden="true" />
				</button>
			</div>
			<div className="tree-list">
				{naming && !naming.from && !naming.folder ?
					<NameField initial="" label={naming.isFolder ? "Folder name" : "File name"} onDone={finish} />
				:	null}
				{files.length === 0 && !naming ?
					<p className="work-empty">No files yet. Make one, or add some from this computer.</p>
				:	null}
				{files
					.filter((entry) => isShown(entry.path))
					.map((entry) => {
						const name = nameOf(entry.path);
						const isOpen = !closed.has(entry.path);
						const Icon =
							entry.isFolder ?
								isOpen ? FolderOpen
								:	FolderClosed
							: /\.(md|txt|csv)$/i.test(name) ? FileText
							: FileCode;
						if (naming?.from === entry.path) {
							return <NameField key={entry.path} initial={name} label="New name" onDone={finish} />;
						}
						return (
							<div key={entry.path}>
								<div
									className={chosen === entry.path ? "tree-row tree-row-on" : "tree-row"}
									style={{ paddingLeft: `${depth(entry.path) * 14}px` }}>
									<button
										type="button"
										className="tree-open"
										aria-expanded={entry.isFolder ? isOpen : undefined}
										onClick={() => (entry.isFolder ? toggle(entry.path) : onOpen(entry.path))}>
										{entry.isFolder ?
											<ChevronRight size={12} className={isOpen ? "tree-arrow tree-arrow-open" : "tree-arrow"} aria-hidden="true" />
										:	<span className="tree-arrow" />}
										<Icon size={14} aria-hidden="true" />
										<span>{name}</span>
									</button>
									<MenuButton
										label={`Actions for ${name}`}
										className="work-icon tree-more"
										items={[
											...(entry.isFolder ?
												[
													{
														label: "New file here",
														icon: FilePlus,
														onPick: () => setNaming({ folder: entry.path, isFolder: false }),
													},
													{
														label: "New folder here",
														icon: FolderPlus,
														onPick: () => setNaming({ folder: entry.path, isFolder: true }),
													},
													{ label: "Add files here", icon: Upload, onPick: () => bring(entry.path) },
													"line" as const,
												]
											:	[
													...(onMention ?
														[{ label: "Add to the message", icon: AtSign, onPick: () => onMention(entry.path) }]
													:	[]),
													{ label: "Make a copy", icon: Copy, onPick: () => void run(() => copyFile(place, entry.path)) },
												]),
											{
												label: "Rename",
												icon: Pencil,
												onPick: () =>
													setNaming({ folder: parentOf(entry.path), isFolder: entry.isFolder, from: entry.path }),
											},
											{ label: "Move to the Bin", icon: Trash2, onPick: () => void run(() => binFile(place, entry.path)) },
										]}>
										<Ellipsis size={14} aria-hidden="true" />
									</MenuButton>
								</div>
								{naming && !naming.from && naming.folder === entry.path && entry.isFolder ?
									<NameField initial="" label={naming.isFolder ? "Folder name" : "File name"} onDone={finish} />
								:	null}
							</div>
						);
					})}
			</div>
		</div>
	);
}
