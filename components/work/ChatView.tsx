"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, FileDiff, FolderTree, Globe, ListTree, Pencil, Pin, Trash2, X } from "lucide-react";

import { useCommand } from "@/components/home/windowCommands";
import { BrowserPane } from "@/components/work/BrowserPane";
import { Composer } from "@/components/work/Composer";
import { ContextDialog, roomUsed } from "@/components/work/ContextDialog";
import { Dialog, NameDialog } from "@/components/work/Dialog";
import { DiffCount, DiffView } from "@/components/work/DiffView";
import { FileEditor } from "@/components/work/FileEditor";
import { FileTree } from "@/components/work/FileTree";
import { GetModel } from "@/components/work/GetModel";
import { MenuButton, type MenuItem } from "@/components/work/Menu";
import { Messages } from "@/components/work/Messages";
import { SideChat } from "@/components/work/SideChat";
import { useChat } from "@/components/work/useChat";
import { useFiles } from "@/components/work/useFiles";
import type { LocalModel } from "@/components/work/useModel";
import {
	addFiles,
	answerStep,
	deleteChat,
	listenBrowserShow,
	pinAnswer,
	renameChat,
	sendMessage,
	setChatMode,
	shortenChat,
	stopChat,
	undoStep,
} from "@/lib/tauri";
import type { ChatMessage, ChatStep, FilePlace, Project, WorkArea, WorkMode } from "@/lib/tauri/types";

interface ChatViewProps {
	area: WorkArea;
	/** None while nothing was said yet. */
	id: string | null;
	project: Project | null;
	/** Its project was taken off the list. */
	isProjectGone: boolean;
	/** To choose from before the first message, in Code. */
	projects: Project[];
	onProject: (id: string | null) => void;
	model: LocalModel;
	canDictate: boolean;
	autoFiles: boolean;
	onAutoFiles: (on: boolean) => void;
	onStarted: (id: string) => void;
	onNew: () => void;
	onOpenModels: () => void;
	onOpenProject: (id: string) => void;
	/** A side chat, in full. */
	onOpenChat: (id: string) => void;
}

/** "document" is all that a chat shows beside itself; the rest is for Code. */
type Pane = "document" | "files" | "changes" | "browser" | "side";

const PANE_NAME: Record<Pane, string> = { document: "Document", files: "Files", changes: "Changes", browser: "Browser", side: "Side chat" };

const IDEAS: Record<WorkArea, string[]> = {
	chat: ["Draft an email", "Make a one-page flyer", "What was decided in my last meeting?"],
	code: ["Explain this project", "Make a simple web page", "Find a train from "],
};

const changed = (message: ChatMessage): message is ChatStep =>
	message.kind === "step" && message.change !== null && (message.status === "done" || message.status === "waiting");

const MOST_TITLE = 60;

/** An answer's first line, without its marks. */
function chapterTitle(text: string): string {
	const line = (text.trim().split("\n")[0] ?? "").replace(/^(#{1,6}|[-*•]|\d+[.)])\s+/, "").replace(/\*\*|`/g, "");
	return line.length > MOST_TITLE ? `${line.slice(0, MOST_TITLE).trimEnd()}…` : line;
}

/** A chat or a task: what was said, the message box, and its files beside it. */
export function ChatView(props: ChatViewProps) {
	const { area, id, project, model, autoFiles } = props;
	const { opened, live, liveThought, error, setError, act } = useChat(id);
	const chat = opened?.chat ?? null;
	const isWorking = opened?.working ?? false;

	// Before the first message there is no chat to keep the mode in.
	const [firstMode, setFirstMode] = useState<WorkMode>("changes");
	const mode = chat?.mode ?? firstMode;
	const [wantsBrowser, setWantsBrowser] = useState<boolean>(false);
	// As it was left in this chat, until it is changed here.
	useEffect(() => setWantsBrowser(chat?.browser ?? false), [chat?.id, chat?.browser]);

	const place = useMemo<FilePlace | null>(
		() =>
			project ? { project: project.id }
			: id && !props.isProjectGone ? { chat: id }
			: null,
		[project, id, props.isProjectGone],
	);
	const { files, error: filesError, refresh } = useFiles(place, chat?.messages.length);
	const paths = useMemo(() => files.filter((file) => !file.isFolder).map((file) => file.path), [files]);

	const [pane, setPane] = useState<Pane | null>(null);
	useEffect(() => {
		let stop: (() => void) | null = null;
		let disposed = false;
		void listenBrowserShow(() => setPane("browser")).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, []);
	const [openFile, setOpenFile] = useState<string | null>(null);
	// The answer a side chat is about; a new one for each.
	const [about, setAbout] = useState<{ text: string; at: number }>({ text: "", at: 0 });
	const [fileProblem, setFileProblem] = useState<string>("");
	const [dialog, setDialog] = useState<"room" | "summary" | "rename" | "delete" | null>(null);
	const [seed, setSeed] = useState<{ text: string; at: number; isAdded?: boolean }>();

	// A document Loudio just made opens beside the chat.
	const made = useMemo(() => {
		const steps = (chat?.messages ?? []).filter(changed).filter((step) => step.status === "done");
		return project ? null : (steps.at(-1) ?? null);
	}, [chat, project]);
	const madePath = made?.change?.path ?? null;
	useEffect(() => {
		if (!madePath) return;
		setOpenFile(madePath);
		setPane(area === "chat" ? "document" : "files");
	}, [area, made?.id, madePath]);

	// The end stays in view, unless the person went up to read.
	const feed = useRef<HTMLDivElement>(null);
	const isAtEnd = useRef<boolean>(true);
	useEffect(() => {
		if (isAtEnd.current) feed.current?.scrollTo({ top: feed.current.scrollHeight });
	}, [chat, live, liveThought, isWorking, pane]);
	useEffect(() => {
		isAtEnd.current = true;
	}, [id]);

	const send = async (text: string, files: string[]): Promise<boolean> => {
		setError("");
		isAtEnd.current = true;
		try {
			const next = await sendMessage({ id, area, project: project?.id ?? null, mode, text, files, autoFiles, browser: wantsBrowser });
			if (!id) props.onStarted(next.chat.id);
			else await act(async () => next);
			return true;
		} catch (failure) {
			setError(String(failure));
			return false;
		}
	};
	const openAt = useCallback(
		(path: string) => {
			setOpenFile(path);
			setPane(area === "chat" ? "document" : "files");
		},
		[area],
	);
	const undoAll = async (id: string, steps: string[]) => {
		for (const step of steps) {
			let isUndone = false;
			await act(async () => {
				const next = await undoStep(id, step);
				isUndone = true;
				return next;
			});
			// The message says why; what is older stays as it is.
			if (!isUndone) break;
		}
		await refresh();
	};
	const bring = async () => {
		if (!place) {
			setError("Say something first: this chat's folder is made with its first message.");
			return;
		}
		try {
			if ((await addFiles(place, "")) !== null) {
				await refresh();
				if (area === "code") setPane("files");
			}
		} catch (failure) {
			setError(String(failure));
		}
	};

	useCommand((command) => {
		const asked = ({ "pane-browser": "browser", "pane-files": "files", "pane-changes": "changes" } as const)[command as "pane-files"];
		if (asked && area === "code") setPane((now) => (now === asked ? null : asked));
	});

	const changes = (chat?.messages ?? []).filter(changed);
	const chapters: MenuItem[] = (chat?.chapters ?? []).flatMap((at) => {
		const message = chat?.messages[at];
		if (message?.kind !== "assistant") return [];
		return {
			label: chapterTitle(message.text),
			icon: Pin,
			onPick: () =>
				feed.current?.querySelector(`[data-message="${at}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" }),
		};
	});
	const composer = (
		<Composer
			area={area}
			projectName={project?.name ?? null}
			paths={paths}
			mode={mode}
			onMode={(next) => {
				setFirstMode(next);
				if (id) void act(() => setChatMode(id, next));
			}}
			hasBrowser={wantsBrowser}
			onBrowser={(on) => {
				setWantsBrowser(on);
				if (on) setPane("browser");
			}}
			model={model}
			onOpenModels={props.onOpenModels}
			canDictate={props.canDictate}
			isWorking={isWorking}
			used={opened && opened.chat.used > 0 ? roomUsed(opened) : null}
			onOpenContext={() => setDialog("room")}
			onShorten={() => {
				if (id) void act(() => shortenChat(id));
			}}
			onNew={props.onNew}
			onAddFiles={() => void bring()}
			onSend={send}
			onStop={() => {
				if (id) void stopChat(id);
			}}
			placeholder={area === "code" ? "Say what to build, fix or look into" : "Ask anything, or say what to make"}
			seed={seed}
			projects={
				area === "code" && !id ?
					[
						...props.projects.map((one) => ({
							label: one.name,
							hint: one.path,
							checked: one.id === project?.id,
							onPick: () => props.onProject(one.id),
						})),
						...(props.projects.length > 0 ? (["line"] as const) : []),
						{
							label: "No project",
							hint: "For a booking or a search",
							checked: !project,
							onPick: () => props.onProject(null),
						},
					]
				:	undefined
			}
		/>
	);
	const problems = (
		<>
			{error ?
				<p className="app-status app-status-error" role="alert">
					{error}
				</p>
			:	null}
			{props.isProjectGone ?
				<p className="app-status">This task&rsquo;s project was taken off the list. Open its folder again to go on.</p>
			:	null}
			{model.isLoaded && (!model.current || model.missingEngineBytes) ?
				<GetModel model={model} onOpenModels={props.onOpenModels} />
			:	null}
		</>
	);

	if (!id) {
		return (
			<div className="work-page">
				<header className="work-head" data-tauri-drag-region />
				<div className="work-hello">
					<h1>
						{area === "chat" ? "What can I help with?"
						: project ? `What shall we do in ${project.name}?`
						: "What shall we do?"}
					</h1>
					{problems}
					{composer}
					<div className="work-ideas">
						{IDEAS[area].map((idea) => (
							<button
								key={idea}
								type="button"
								className="btn btn-ghost"
								onClick={() => setSeed({ text: idea, at: Date.now() })}>
								{idea.trim()}
							</button>
						))}
					</div>
				</div>
			</div>
		);
	}

	return (
		<div className="work-page">
			<header className="work-head" data-tauri-drag-region>
				<MenuButton
					label={`${chat?.title ?? "Chat"}: rename or delete`}
					className="work-title"
					items={[
						{ label: "Rename", icon: Pencil, onPick: () => setDialog("rename") },
						{ label: "Delete", icon: Trash2, onPick: () => setDialog("delete") },
					]}>
					<span>{chat?.title ?? ""}</span>
					<ChevronDown size={14} aria-hidden="true" />
				</MenuButton>
				{project ?
					<button type="button" className="work-tag" onClick={() => props.onOpenProject(project.id)}>
						{project.name}
					</button>
				:	null}
				<span className="work-space" data-tauri-drag-region />
				{chapters.length > 0 ?
					<MenuButton label="Chapters" tip="Chapters" items={chapters}>
						<ListTree size={16} aria-hidden="true" />
					</MenuButton>
				:	null}
				{area === "code" ? <>
				<button
					type="button"
					className="work-icon"
					data-tip="Changes"
					aria-label="Changes"
					aria-pressed={pane === "changes"}
					onClick={() => setPane(pane === "changes" ? null : "changes")}>
					<FileDiff size={16} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip="Files"
					aria-label="Files"
					aria-pressed={pane === "files"}
					onClick={() => setPane(pane === "files" ? null : "files")}>
					<FolderTree size={16} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip="Browser"
					aria-label="Browser"
					aria-pressed={pane === "browser"}
					onClick={() => setPane(pane === "browser" ? null : "browser")}>
					<Globe size={16} aria-hidden="true" />
				</button>
				</> : null}
			</header>
			<div className="work-split">
				<section className="talk">
					<div
						ref={feed}
						className="talk-feed"
						onScroll={(event) => {
							const at = event.currentTarget;
							isAtEnd.current = at.scrollHeight - at.scrollTop - at.clientHeight < 60;
						}}>
						{chat ?
							<Messages
								chat={chat}
								live={live}
								liveThought={liveThought}
								isWorking={isWorking}
								onShowSummary={() => setDialog("summary")}
								onAnswer={(step, allow, always) => void act(() => answerStep(id, step, allow, always))}
								onUndo={(step) => void act(() => undoStep(id, step)).then(refresh)}
								onUndoAll={(steps) => void undoAll(id, steps)}
								onOpenFile={openAt}
								onViewChanges={area === "code" ? () => setPane("changes") : undefined}
								onPin={(message) => void act(() => pinAnswer(id, message))}
								onQuote={(text) => setSeed({ text, at: Date.now(), isAdded: true })}
								onSideChat={(text) => {
									setAbout({ text, at: Date.now() });
									setPane("side");
								}}
								onProblem={setError}
							/>
						:	null}
					</div>
					<div className="talk-foot">
						{problems}
						{composer}
					</div>
				</section>
				{pane ?
					<aside
						className={pane === "browser" ? "work-pane work-pane-browser" : "work-pane"}
						aria-label={PANE_NAME[pane]}>
						<div className="pane-bar">
							<strong>{PANE_NAME[pane]}</strong>
							<span className="work-space" />
							<button type="button" className="work-icon" aria-label="Close this pane" onClick={() => setPane(null)}>
								<X size={15} aria-hidden="true" />
							</button>
						</div>
						{pane === "browser" ?
							<BrowserPane
								project={project?.id ?? null}
								onNotes={(text) => setSeed({ text, at: Date.now(), isAdded: true })}
							/>
						: pane === "side" ?
							<SideChat key={about.at} about={about.text} onOpenChat={props.onOpenChat} />
						: pane === "document" ?
							place && openFile && paths.includes(openFile) ?
								<FileEditor key={openFile} place={place} path={openFile} changedAt={chat?.messages.length} />
							:	<p className="work-empty">This document is not there any more.</p>

						: pane === "changes" ?
							<div className="pane-scroll">
								{changes.length === 0 ?
									<p className="work-empty">Nothing was changed yet.</p>
								:	null}
								{changes.map((step) => (
									<div key={step.id} className="change">
										<button type="button" className="change-head" onClick={() => openAt(step.change!.path)}>
											<span className="file-path">{step.change!.path}</span>
											<DiffCount change={step.change!} />
											{step.status === "waiting" ?
												<em>Waiting for your OK</em>
											:	null}
										</button>
										<DiffView change={step.change!} />
									</div>
								))}
							</div>
						: place ?
							<div className="files-split">
								<div className="files-tree">
									{fileProblem || filesError ?
										<p className="app-status app-status-error" role="alert">
											{fileProblem || filesError}
										</p>
									:	null}
									<FileTree
										place={place}
										files={files}
										chosen={openFile}
										onOpen={setOpenFile}
										onChanged={refresh}
										onProblem={setFileProblem}
									/>
								</div>
								{openFile && paths.includes(openFile) ?
									<FileEditor key={openFile} place={place} path={openFile} changedAt={chat?.messages.length} />
								:	<p className="work-empty">Choose a file to open it.</p>}
							</div>
						:	null}
					</aside>
				:	null}
			</div>
			{dialog === "room" ?
				<ContextDialog
					opened={opened}
					area={area}
					autoFiles={autoFiles}
					onAutoFiles={props.onAutoFiles}
					onShorten={() => void act(() => shortenChat(id))}
					onClose={() => setDialog(null)}
				/>
			: dialog === "summary" ?
				<Dialog title="Shortened for the model" onClose={() => setDialog(null)}>
					<p>{chat?.summary}</p>
					<p className="muted">The model reads this in place of the older messages. Nothing was deleted.</p>
				</Dialog>
			: dialog === "rename" ?
				<NameDialog
					title="Rename"
					action="Rename"
					initial={chat?.title ?? ""}
					onName={(title) => void renameChat(id, title).catch((failure) => setError(String(failure)))}
					onClose={() => setDialog(null)}
				/>
			: dialog === "delete" ?
				<Dialog title="Delete this?" onClose={() => setDialog(null)}>
					<p>
						“{chat?.title}” goes for good.{" "}
						{area === "chat" ? "Documents it made go to the Bin." : "Files in the project stay as they are."}
					</p>
					<div className="work-dialog-actions">
						<button type="button" className="btn btn-ghost" onClick={() => setDialog(null)}>
							Keep it
						</button>
						<button
							type="button"
							className="btn btn-danger"
							onClick={() => {
								setDialog(null);
								void deleteChat(id)
									.then(props.onNew)
									.catch((failure) => setError(String(failure)));
							}}>
							Delete
						</button>
					</div>
				</Dialog>
			:	null}
		</div>
	);
}
