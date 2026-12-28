"use client";

import { useState } from "react";
import {
	BookOpen,
	Ellipsis,
	FilePlus,
	Files,
	FolderClosed,
	FolderMinus,
	FolderOpen,
	FolderPlus,
	Pencil,
	Plus,
	SquarePen,
	Trash2,
	Upload,
} from "lucide-react";

import { clearChats } from "@/components/work/clearChats";
import { DeleteAllDialog, DeleteChatDialog, NameDialog } from "@/components/work/Dialog";
import { MenuButton } from "@/components/work/Menu";
import type { SidebarPlace, WorkPlace } from "@/components/work/places";
import { useDeleteKey } from "@/components/work/useDeleteKey";
import { tellFilesChanged } from "@/components/work/useFiles";
import type { UseWorkResult } from "@/components/work/useWork";
import {
	addFiles,
	addProject,
	chooseFolder,
	createFile,
	createProject,
	deleteChat,
	removeProject,
	renameChat,
	renameProject,
} from "@/lib/tauri";
import type { ChatListing, Project, WorkArea } from "@/lib/tauri/types";

const STATE = { working: "Working", waiting: "Needs you", idle: "" } as const;
const DAY = 24 * 60 * 60 * 1000;

function ChatRow({
	chat,
	isOpen,
	onOpen,
	onRename,
	onDelete,
}: {
	chat: ChatListing;
	isOpen: boolean;
	onOpen: () => void;
	onRename: () => void;
	onDelete: () => void;
}) {
	const title = chat.title || "New";
	return (
		<div className={isOpen ? "side-one side-row-on" : "side-one"} data-chat={chat.id}>
			<button
				type="button"
				className="side-row"
				aria-current={isOpen ? "page" : undefined}
				title={STATE[chat.state] || undefined}
				onClick={onOpen}>
				<span className={`state-dot state-${chat.state}`} aria-hidden="true" />
				<span>{title}</span>
			</button>
			<MenuButton
				label={`More for ${title}`}
				items={[
					{ label: "Rename", icon: Pencil, onPick: onRename },
					{ label: "Delete", icon: Trash2, onPick: onDelete },
				]}>
				<Ellipsis size={15} aria-hidden="true" />
			</MenuButton>
		</div>
	);
}

/** Chats by when they were last used. */
function byDay(chats: ChatListing[]): Array<[string, ChatListing[]]> {
	const midnight = new Date().setHours(0, 0, 0, 0);
	const groups: Array<[string, ChatListing[]]> = [
		["Today", []],
		["This week", []],
		["Earlier", []],
	];
	for (const chat of chats) {
		const at = chat.updatedAtMs;
		groups[at >= midnight ? 0 : at >= midnight - 6 * DAY ? 1 : 2][1].push(chat);
	}
	return groups.filter(([, some]) => some.length > 0);
}

export function WorkSidebar({
	area,
	place,
	projectBehind,
	work,
	onGo,
	onProblem,
}: {
	area: WorkArea;
	place: SidebarPlace;
	/** The project that was open before Hindsight. */
	projectBehind: string | null;
	work: UseWorkResult;
	onGo: (place: WorkPlace) => void;
	onProblem: (text: string) => void;
}) {
	const [search, setSearch] = useState<string>("");
	const [renaming, setRenaming] = useState<Project | null>(null);
	const [chatAsked, setChatAsked] = useState<{ chat: ChatListing; to: "rename" | "delete" } | null>(null);
	const [parent, setParent] = useState<string | null>(null);
	const [making, setMaking] = useState<{ project: Project; isFolder: boolean } | null>(null);
	const [isClearing, setIsClearing] = useState<boolean>(false);

	const run = async (doing: () => Promise<Project | null | void>) => {
		try {
			const project = await doing();
			onProblem("");
			await work.refresh();
			if (project) onGo({ area: "code", view: "project", project: project.id });
		} catch (failure) {
			onProblem(String(failure));
		}
	};
	/** Does something to a project's files, and shows them. */
	const inFiles = (project: Project, doing: () => Promise<unknown>) =>
		void run(async () => {
			await doing();
			tellFilesChanged();
			onGo({ area: "code", view: "project", project: project.id, tab: "Files" });
		});
	const openFolder = () =>
		void run(async () => {
			const path = await chooseFolder("Choose the folder of one project");
			return path ? addProject(path) : null;
		});

	const wanted = search.trim().toLowerCase();
	const all = work.chats.filter((chat) => chat.area === area);
	const chats = all.filter((chat) => chat.title.toLowerCase().includes(wanted));
	const row = (chat: ChatListing) => (
		<ChatRow
			key={chat.id}
			chat={chat}
			isOpen={place.view === "chat" && place.id === chat.id}
			onOpen={() => onGo({ area, view: "chat", id: chat.id })}
			onRename={() => setChatAsked({ chat, to: "rename" })}
			onDelete={() => setChatAsked({ chat, to: "delete" })}
		/>
	);
	useDeleteKey((id) => {
		const chat = all.find((one) => one.id === id);
		if (chat) setChatAsked({ chat, to: "delete" });
	});
	const deleteOne = (chat: ChatListing) =>
		void run(async () => {
			await deleteChat(chat.id);
			// Another chat that is open stays open.
			if (place.view !== "chat" || place.id !== chat.id) return;
			onGo(area === "chat" ? { area, view: "new" } : { area, view: "new", project: chat.project });
		});
	// A task whose project was taken off the list is still the person's.
	const other = chats.filter((chat) => !work.projects.some((project) => project.id === chat.project));
	const currentProject =
		place.area === "code" && place.view === "project" ? place.project
		: place.view === "chat" ? (work.chats.find((chat) => chat.id === place.id)?.project ?? null)
		: place.view === "hindsight" ? projectBehind
		: null;

	return (
		<div className="work-side">
			<button
				type="button"
				className={place.view === "new" ? "side-row side-row-on" : "side-row"}
				onClick={() =>
					onGo(
						area === "chat" ?
							{ area: "chat", view: "new" }
						:	{ area: "code", view: "new", project: currentProject ?? work.projects[0]?.id ?? null },
					)
				}>
				<SquarePen size={16} aria-hidden="true" />
				<span>{area === "chat" ? "New chat" : "New task"}</span>
			</button>
			{area === "chat" ?
				<button
					type="button"
					className={place.view === "documents" ? "side-row side-row-on" : "side-row"}
					onClick={() => onGo({ area: "chat", view: "documents" })}>
					<Files size={16} aria-hidden="true" />
					<span>Your library</span>
				</button>
			:	null}
			<div className="side-search-row">
				<input
					type="search"
					className="field side-search"
					aria-label={area === "chat" ? "Search chats" : "Search tasks"}
					placeholder="Search"
					value={search}
					onChange={(event) => setSearch(event.target.value)}
				/>
				{all.length > 0 ?
					<MenuButton
						label={area === "chat" ? "More for chats" : "More for tasks"}
						items={[
							{
								label: area === "chat" ? "Delete all chats…" : "Delete all tasks…",
								icon: Trash2,
								onPick: () => setIsClearing(true),
							},
						]}>
						<Ellipsis size={15} aria-hidden="true" />
					</MenuButton>
				:	null}
			</div>
			<div className="side-list">
				{area === "code" ?
					<>
						<div className="side-title">
							<span>Projects</span>
							<MenuButton
								label="Add a project"
								tip="Add a project"
								items={[
									{ label: "Open a folder…", hint: "Loudio works only inside it", icon: FolderOpen, onPick: openFolder },
									{
										label: "Start an empty project…",
										hint: "Choose where, then give it a name",
										icon: FolderPlus,
										onPick: () => void chooseFolder("Where should the new folder be?").then(setParent),
									},
								]}>
								<FolderPlus size={15} aria-hidden="true" />
							</MenuButton>
						</div>
						{work.projects.length === 0 ?
							<div className="work-empty">
								<p>Open the folder of a project to start.</p>
								<button type="button" className="btn" onClick={openFolder}>
									<FolderOpen size={15} aria-hidden="true" /> Open a folder
								</button>
							</div>
						:	null}
						{work.projects.map((project) => {
							const tasks = chats.filter((chat) => chat.project === project.id);
							if (wanted && tasks.length === 0 && !project.name.toLowerCase().includes(wanted)) return null;
							const isOn = place.area === "code" && place.view === "project" && place.project === project.id;
							const open = () => onGo({ area: "code", view: "project", project: project.id });
							return (
								<div key={project.id}>
									<div className={isOn ? "side-project side-row-on" : "side-project"}>
										<button type="button" className="side-row" title={project.path} onClick={open}>
											<FolderClosed size={16} aria-hidden="true" />
											<span>{project.name}</span>
										</button>
										<button
											type="button"
											className="work-icon"
											data-tip="New task here"
											aria-label={`New task in ${project.name}`}
											onClick={() => onGo({ area: "code", view: "new", project: project.id })}>
											<Plus size={15} aria-hidden="true" />
										</button>
										<MenuButton
											label={`More for ${project.name}`}
											items={[
												{ label: "New file…", icon: FilePlus, onPick: () => setMaking({ project, isFolder: false }) },
												{ label: "New folder…", icon: FolderPlus, onPick: () => setMaking({ project, isFolder: true }) },
												{
													label: "Add files…",
													hint: "Copies them into the project",
													icon: Upload,
													onPick: () => inFiles(project, () => addFiles({ project: project.id }, "")),
												},
												"line",
												{
													label: "All files",
													icon: FolderOpen,
													onPick: () => onGo({ area: "code", view: "project", project: project.id, tab: "Files" }),
												},
												{
													label: "Instructions",
													hint: "What Loudio reads before every task here",
													icon: BookOpen,
													onPick: () => onGo({ area: "code", view: "project", project: project.id, tab: "Instructions" }),
												},
												"line",
												{ label: "Rename", hint: "Only here, not the folder", icon: Pencil, onPick: () => setRenaming(project) },
												{
													label: "Take off the list",
													hint: "The folder stays as it is",
													icon: FolderMinus,
													onPick: () =>
														void run(() => removeProject(project.id)).then(() =>
															onGo({ area: "code", view: "new", project: null }),
														),
												},
											]}>
											<Ellipsis size={15} aria-hidden="true" />
										</MenuButton>
									</div>
									<div className="side-tasks">{tasks.map(row)}</div>
								</div>
							);
						})}
						{other.length > 0 ?
							<>
								<div className="side-title">
									<span>Without a project</span>
								</div>
								{other.map(row)}
							</>
						:	null}
					</>
				:	byDay(chats).map(([title, some]) => (
						<div key={title}>
							<div className="side-title">
								<span>{title}</span>
							</div>
							{some.map(row)}
						</div>
					))
				}
				{wanted && chats.length === 0 ?
					<p className="work-empty">Nothing found.</p>
				:	null}
			</div>
			{isClearing ?
				<DeleteAllDialog
					area={area}
					count={all.length}
					onDelete={() => void run(() => clearChats(area).then(() => undefined))}
					onClose={() => setIsClearing(false)}
				/>
			: chatAsked?.to === "rename" ?
				<NameDialog
					title="Rename"
					action="Rename"
					initial={chatAsked.chat.title}
					onName={(title) => void run(() => renameChat(chatAsked.chat.id, title))}
					onClose={() => setChatAsked(null)}
				/>
			: chatAsked ?
				<DeleteChatDialog
					title={chatAsked.chat.title || "New"}
					area={area}
					onDelete={() => deleteOne(chatAsked.chat)}
					onClose={() => setChatAsked(null)}
				/>
			: renaming ?
				<NameDialog
					title="Rename project"
					action="Rename"
					initial={renaming.name}
					onName={(name) => void run(() => renameProject(renaming.id, name))}
					onClose={() => setRenaming(null)}
				/>
			: making ?
				<NameDialog
					title={making.isFolder ? `New folder in ${making.project.name}` : `New file in ${making.project.name}`}
					action="Make it"
					placeholder={making.isFolder ? "pictures" : "about.html"}
					onName={(name) =>
						inFiles(making.project, () => createFile({ project: making.project.id }, name, making.isFolder))
					}
					onClose={() => setMaking(null)}
				/>
			: parent ?
				<NameDialog
					title="New project"
					action="Make it"
					placeholder="my-project"
					onName={(name) => void run(() => createProject(parent, name))}
					onClose={() => setParent(null)}
				/>
			:	null}
		</div>
	);
}
