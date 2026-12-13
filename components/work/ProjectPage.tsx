"use client";

import { useMemo, useState } from "react";
import { ChevronRight, Plus } from "lucide-react";

import { FileEditor } from "@/components/work/FileEditor";
import { FileTree } from "@/components/work/FileTree";
import { PROJECT_TABS, type ProjectTab } from "@/components/work/places";
import { useFiles } from "@/components/work/useFiles";
import { createFile } from "@/lib/tauri";
import type { ChatListing, FilePlace, Project } from "@/lib/tauri/types";

const INSTRUCTIONS = "LOUDIO.md";
const STATE = { working: "Working now", waiting: "Needs you", idle: "" } as const;

/** Everything about one project: its tasks, files and instructions. */
export function ProjectPage({
	project,
	tasks,
	tab,
	onTab,
	onNewTask,
	onOpenTask,
}: {
	project: Project;
	tasks: ChatListing[];
	tab: ProjectTab;
	onTab: (tab: ProjectTab) => void;
	onNewTask: () => void;
	onOpenTask: (id: string) => void;
}) {
	const place = useMemo<FilePlace>(() => ({ project: project.id }), [project.id]);
	const { files, error, refresh } = useFiles(place, tab);
	const [openFile, setOpenFile] = useState<string | null>(null);
	const [problem, setProblem] = useState<string>("");
	const hasInstructions = files.some((file) => file.path === INSTRUCTIONS);

	return (
		<div className="work-page">
			<header className="work-head" data-tauri-drag-region />
			<div className="work-scroll">
				<div className="app-page app-page-wide">
					<header className="page-head">
						<div className="project-head">
							<h1>{project.name}</h1>
							<p className="muted">{project.path}</p>
						</div>
						<div className="page-head-actions">
							<button type="button" className="btn btn-primary" onClick={onNewTask}>
								<Plus size={15} aria-hidden="true" /> New task
							</button>
						</div>
					</header>
					<div className="work-tabs" role="tablist" aria-label={project.name}>
						{PROJECT_TABS.map((one) => (
							<button key={one} type="button" role="tab" aria-selected={tab === one} onClick={() => onTab(one)}>
								{one}
							</button>
						))}
					</div>
					{problem || error ?
						<p className="app-status app-status-error" role="alert">
							{problem || error}
						</p>
					:	null}
					{tab === "Tasks" ?
						tasks.length === 0 ?
							<p className="work-empty">No tasks yet. Press New task and say what to do.</p>
						:	<div className="list">
								{tasks.map((task) => (
									<button key={task.id} type="button" className="list-row task-row" onClick={() => onOpenTask(task.id)}>
										<span className={`state-dot state-${task.state}`} aria-hidden="true" />
										<span className="list-row-main">{task.title}</span>
										<span className="muted">{STATE[task.state] || new Date(task.updatedAtMs).toLocaleDateString()}</span>
										<ChevronRight size={15} aria-hidden="true" />
									</button>
								))}
							</div>

					: tab === "Files" ?
						<div className="setting-card files-split project-files">
							<div className="files-tree">
								<FileTree
									place={place}
									files={files}
									chosen={openFile}
									onOpen={setOpenFile}
									onChanged={refresh}
									onProblem={setProblem}
								/>
							</div>
							{openFile && files.some((file) => file.path === openFile) ?
								<FileEditor key={openFile} place={place} path={openFile} changedAt={files} />
							:	<p className="work-empty">Choose a file to open it.</p>}
						</div>
					:	<>
							<p className="muted">
								Loudio reads this before every task here. It is saved as {INSTRUCTIONS} in the folder.
							</p>
							{hasInstructions ?
								<div className="setting-card project-files">
									<FileEditor place={place} path={INSTRUCTIONS} changedAt={null} />
								</div>
							:	<div>
									<button
										type="button"
										className="btn"
										onClick={() =>
											void createFile(place, INSTRUCTIONS, false)
												.then(refresh)
												.catch((failure) => setProblem(String(failure)))
										}>
										Write instructions
									</button>
								</div>
							}
						</>
					}
				</div>
			</div>
		</div>
	);
}
