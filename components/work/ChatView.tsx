"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, FileDiff, FolderTree, Pencil, Trash2, X } from "lucide-react";

import { Composer } from "@/components/work/Composer";
import { ContextDialog, roomUsed } from "@/components/work/ContextDialog";
import { Dialog, NameDialog } from "@/components/work/Dialog";
import { DiffCount, DiffView } from "@/components/work/DiffView";
import { FileEditor } from "@/components/work/FileEditor";
import { FileTree } from "@/components/work/FileTree";
import { MenuButton } from "@/components/work/Menu";
import { Messages } from "@/components/work/Messages";
import { useChat } from "@/components/work/useChat";
import { useFiles } from "@/components/work/useFiles";
import type { LocalModel } from "@/components/work/useModel";
import { addFiles, answerStep, deleteChat, renameChat, sendMessage, setChatMode, shortenChat, stopChat, undoStep } from "@/lib/tauri";
import type { ChatMessage, ChatStep, FilePlace, Project, WorkArea, WorkMode } from "@/lib/tauri/types";

interface ChatViewProps {
	area: WorkArea;
	/** None while nothing was said yet. */
	id: string | null;
	project: Project | null;
	model: LocalModel;
	canDictate: boolean;
	autoFiles: boolean;
	onAutoFiles: (on: boolean) => void;
	onStarted: (id: string) => void;
	onNew: () => void;
	onOpenModels: () => void;
	onOpenProject: (id: string) => void;
}

type Pane = "files" | "changes";

const IDEAS: Record<WorkArea, string[]> = {
	chat: ["Draft an email", "Make a one-page flyer", "What was decided in my last meeting?"],
	code: ["Explain this project", "Find the mistake in ", "Make a simple web page"],
};

const changed = (message: ChatMessage): message is ChatStep =>
	message.kind === "step" && message.change !== null && (message.status === "done" || message.status === "waiting");

/** A chat or a task: what was said, the message box, and its files beside it. */
export function ChatView(props: ChatViewProps) {
	const { area, id, project, model, autoFiles } = props;
	const { opened, live, error, setError, act } = useChat(id);
	const chat = opened?.chat ?? null;
	const isWorking = opened?.working ?? false;

	// Before the first message there is no chat to keep the mode in.
	const [firstMode, setFirstMode] = useState<WorkMode>("changes");
	const mode = chat?.mode ?? firstMode;

	const place = useMemo<FilePlace | null>(
		() =>
			area === "code" ?
				project ? { project: project.id }
				:	null
			: id ? { chat: id }
			: null,
		[area, project, id],
	);
	const { files, error: filesError, refresh } = useFiles(place, chat?.messages.length);
	const paths = useMemo(() => files.filter((file) => !file.isFolder).map((file) => file.path), [files]);

	const [pane, setPane] = useState<Pane | null>(null);
	const [openFile, setOpenFile] = useState<string | null>(null);
	const [fileProblem, setFileProblem] = useState<string>("");
	const [dialog, setDialog] = useState<"room" | "summary" | "rename" | "delete" | null>(null);
	const [seed, setSeed] = useState<{ text: string; at: number }>();

	// A document Loudio just made opens beside the chat.
	const made = useMemo(() => {
		const steps = (chat?.messages ?? []).filter(changed).filter((step) => step.status === "done");
		return area === "chat" ? (steps.at(-1) ?? null) : null;
	}, [chat, area]);
	const madePath = made?.change?.path ?? null;
	useEffect(() => {
		if (!madePath) return;
		setOpenFile(madePath);
		setPane("files");
	}, [made?.id, madePath]);

	// The end stays in view, unless the person went up to read.
	const feed = useRef<HTMLDivElement>(null);
	const isAtEnd = useRef<boolean>(true);
	useEffect(() => {
		if (isAtEnd.current) feed.current?.scrollTo({ top: feed.current.scrollHeight });
	}, [chat, live]);
	useEffect(() => {
		isAtEnd.current = true;
	}, [id]);

	const send = async (text: string, files: string[]): Promise<boolean> => {
		setError("");
		isAtEnd.current = true;
		try {
			const next = await sendMessage({ id, area, project: project?.id ?? null, mode, text, files, autoFiles });
			if (!id) props.onStarted(next.chat.id);
			else await act(async () => next);
			return true;
		} catch (failure) {
			setError(String(failure));
			return false;
		}
	};
	const openAt = useCallback((path: string) => {
		setOpenFile(path);
		setPane("files");
	}, []);
	const bring = async () => {
		if (!place) {
			setError("Say something first: this chat's folder is made with its first message.");
			return;
		}
		try {
			if ((await addFiles(place, "")) !== null) {
				await refresh();
				setPane("files");
			}
		} catch (failure) {
			setError(String(failure));
		}
	};

	const changes = (chat?.messages ?? []).filter(changed);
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
		/>
	);
	const problems = (
		<>
			{error ?
				<p className="app-status app-status-error" role="alert">
					{error}
				</p>
			:	null}
			{model.isLoaded && !model.current ?
				<p className="app-status">
					Chat needs a model on this computer.{" "}
					<button type="button" className="link-btn" onClick={props.onOpenModels}>
						Get one on the Models page
					</button>
				</p>
			:	null}
		</>
	);

	if (!id) {
		return (
			<div className="work-page">
				<header className="work-head" data-tauri-drag-region />
				<div className="work-hello">
					<h1>{area === "code" ? `What shall we do in ${project?.name ?? "this project"}?` : "What can I help with?"}</h1>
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
					data-tip={area === "chat" ? "Documents" : "Files"}
					aria-label={area === "chat" ? "Documents" : "Files"}
					aria-pressed={pane === "files"}
					onClick={() => setPane(pane === "files" ? null : "files")}>
					<FolderTree size={16} aria-hidden="true" />
				</button>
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
								isWorking={isWorking}
								onShowSummary={() => setDialog("summary")}
								onAnswer={(step, allow, always) => void act(() => answerStep(id, step, allow, always))}
								onUndo={(step) => void act(() => undoStep(id, step)).then(refresh)}
								onOpenFile={openAt}
							/>
						:	null}
					</div>
					<div className="talk-foot">
						{problems}
						{composer}
					</div>
				</section>
				{pane ?
					<aside className="work-pane" aria-label={pane === "changes" ? "Changes" : "Files"}>
						<div className="pane-bar">
							<strong>{pane === "changes" ? "Changes" : area === "chat" ? "Documents" : "Files"}</strong>
							<span className="work-space" />
							<button type="button" className="work-icon" aria-label="Close this pane" onClick={() => setPane(null)}>
								<X size={15} aria-hidden="true" />
							</button>
						</div>
						{pane === "changes" ?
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
