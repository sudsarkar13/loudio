"use client";

import { useState } from "react";
import { FolderOpen } from "lucide-react";

import { ChatView } from "@/components/work/ChatView";
import { DocumentsPage } from "@/components/work/DocumentsPage";
import { ProjectPage } from "@/components/work/ProjectPage";
import type { WorkPlace } from "@/components/work/places";
import { useLocalModel } from "@/components/work/useModel";
import type { UseWorkResult } from "@/components/work/useWork";

const AUTO_FILES_KEY = "loudio:auto-files";

interface WorkAreaProps {
	place: WorkPlace;
	work: UseWorkResult;
	canDictate: boolean;
	problem: string;
	onGo: (place: WorkPlace) => void;
	/** Takes the place of the one shown: a new chat once it has an id. */
	onReplace: (place: WorkPlace) => void;
	onOpenModels: () => void;
}

/** The Chat and Code side of the window. */
export function WorkArea({ place, work, canDictate, problem, onGo, onReplace, onOpenModels }: WorkAreaProps) {
	const model = useLocalModel();
	const [autoFiles, setAutoFiles] = useState<boolean>(
		() => typeof window === "undefined" || window.localStorage.getItem(AUTO_FILES_KEY) !== "false",
	);
	const projectOf = (id: string | null | undefined) => work.projects.find((project) => project.id === id) ?? null;

	const notice =
		problem ?
			<p className="app-status app-status-error work-notice" role="alert">
				{problem}
			</p>
		:	null;

	if (place.area === "chat" && place.view === "documents") {
		return <DocumentsPage changedAt={work.chats} onOpen={(id) => onGo({ area: "chat", view: "chat", id })} />;
	}
	if (place.area === "code" && place.view === "project") {
		const project = projectOf(place.project);
		if (project) {
			return (
				<>
					{notice}
					<ProjectPage
						key={project.id}
						project={project}
						tasks={work.chats.filter((chat) => chat.project === project.id)}
						tab={place.tab ?? "Tasks"}
						onTab={(tab) => onReplace({ ...place, tab })}
						onNewTask={() => onGo({ area: "code", view: "new", project: project.id })}
						onOpenTask={(id) => onGo({ area: "code", view: "chat", id })}
					/>
				</>
			);
		}
	}

	const id = place.view === "chat" ? place.id : null;
	const project =
		id ? projectOf(work.chats.find((chat) => chat.id === id)?.project)
		: place.area === "code" && place.view === "new" ? projectOf(place.project)
		: null;
	if (place.area === "code" && !id && !project) {
		return (
			<div className="work-page">
				<header className="work-head" data-tauri-drag-region />
				{notice}
				<div className="work-hello">
					<h1>Open a project to start</h1>
					<p className="muted">
						<FolderOpen size={15} aria-hidden="true" /> Use the folder button beside Projects. Loudio reads and changes
						files only inside the folders you open, and asks before each change.
					</p>
				</div>
			</div>
		);
	}

	return (
		<>
			{notice}
			<ChatView
				key={place.area}
				area={place.area}
				id={id}
				project={project}
				model={model}
				canDictate={canDictate}
				autoFiles={autoFiles}
				onAutoFiles={(on) => {
					window.localStorage.setItem(AUTO_FILES_KEY, on ? "true" : "false");
					setAutoFiles(on);
				}}
				onStarted={(started) => {
					void work.refresh();
					onReplace({ area: place.area, view: "chat", id: started });
				}}
				onNew={() =>
					onGo(
						place.area === "chat" ?
							{ area: "chat", view: "new" }
						:	{ area: "code", view: "new", project: project?.id ?? null },
					)
				}
				onOpenModels={onOpenModels}
				onOpenProject={(one) => onGo({ area: "code", view: "project", project: one })}
			/>
		</>
	);
}
