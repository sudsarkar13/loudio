"use client";

import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import { invokeCommand, isTauriRuntime } from "@/lib/tauri/runtime";
import { isLinuxDesktop } from "@/lib/tauri/window";
import type {
	AdminMode,
	ChatListing,
	ComputerWarning,
	FileEntry,
	FilePlace,
	MemoryImport,
	MemoryKind,
	MemoryPage,
	OpenedChat,
	Project,
	WorkArea,
	WorkDocument,
	WorkMode,
} from "@/lib/tauri/types";

/** Loudio Code: chats and tasks done by the model on this computer. */

export async function listChats(): Promise<ChatListing[]> {
	return isTauriRuntime() ? invokeCommand("chats_list") : [];
}

export async function getChat(id: string): Promise<OpenedChat> {
	return invokeCommand("chats_get", { id });
}

export interface SendMessage {
	/** None starts a new one. */
	id: string | null;
	area: WorkArea;
	project: string | null;
	mode: WorkMode;
	text: string;
	files: string[];
	/** Also add the files it seems to be about. */
	autoFiles: boolean;
	/** Let it use the browser. */
	browser: boolean;
}

export async function sendMessage(message: SendMessage): Promise<OpenedChat> {
	return invokeCommand("chats_send", { ...message });
}

export async function stopChat(id: string): Promise<void> {
	await invokeCommand("chats_stop", { id });
}

/** The OK, or not, for a step. With `always`, the rest of the task needs none. */
export async function answerStep(id: string, step: string, allow: boolean, always = false): Promise<OpenedChat> {
	return invokeCommand("chats_answer", { id, step, allow, always });
}

export async function undoStep(id: string, step: string): Promise<OpenedChat> {
	return invokeCommand("chats_undo", { id, step });
}

export async function shortenChat(id: string): Promise<OpenedChat> {
	return invokeCommand("chats_shorten", { id });
}

export async function setChatMode(id: string, mode: WorkMode): Promise<OpenedChat> {
	return invokeCommand("chats_set_mode", { id, mode });
}

export async function renameChat(id: string, title: string): Promise<void> {
	await invokeCommand("chats_rename", { id, title });
}

/** Pins an answer as a chapter, or takes the pin off. */
export async function pinAnswer(id: string, message: number): Promise<OpenedChat> {
	return invokeCommand("chats_pin", { id, message });
}

/** Reads a text aloud on this computer, until it ends or is stopped. */
export async function readAloud(text: string): Promise<void> {
	await stopReading();
	// Loudio's own voice, or Linux's speech service; the page's own otherwise.
	if (isTauriRuntime() && (await invokeCommand<boolean>("read_aloud", { text }))) return;
	await new Promise<void>((done) => {
		const speech = new SpeechSynthesisUtterance(text);
		speech.onend = () => done();
		speech.onerror = () => done();
		window.speechSynthesis.speak(speech);
	});
}

export async function stopReading(): Promise<void> {
	if (isTauriRuntime()) await invokeCommand("stop_reading");
	if (!isLinuxDesktop()) window.speechSynthesis.cancel();
}

export async function deleteChat(id: string): Promise<void> {
	await invokeCommand("chats_delete", { id });
}

/** Deletes every chat, or every task: how many went. */
export async function deleteAllChats(area: WorkArea): Promise<number> {
	return invokeCommand("chats_delete_all", { area });
}

export async function listenChatsChanged(callback: (id: string) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<string>("chats://changed", (event) => callback(event.payload));
}

export async function getComputerWarnings(): Promise<ComputerWarning[]> {
	if (!isTauriRuntime()) return [];
	return invokeCommand("computer_warnings");
}

export async function listenComputerWarnings(callback: (warnings: ComputerWarning[]) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<ComputerWarning[]>("computer://warnings", (event) => callback(event.payload));
}

/** Whether a Mac lets Loudio read every folder. Null on other systems, which have no such permission. */
export async function hasFullAccess(): Promise<boolean | null> {
	return isTauriRuntime() ? invokeCommand("computer_full_access") : null;
}

/** Opens Full Disk Access in the Mac's System Settings. */
export async function showFullAccess(): Promise<void> {
	await invokeCommand("computer_show_full_access");
}

/** Whether admin cleanups go without the password, as the system says it. */
export async function getAdminMode(): Promise<AdminMode | null> {
	return isTauriRuntime() ? invokeCommand("admin_mode") : null;
}

/** On opens the system's password window, and ends when that is answered. Off needs no password. */
export async function turnAdminMode(on: boolean): Promise<void> {
	await invokeCommand("admin_mode_turn", { on });
}

export async function showAdminLog(): Promise<void> {
	await invokeCommand("admin_mode_show_log");
}

/** Frees Loudio's model from memory. False while it is answering. */
export async function freeModel(): Promise<boolean> {
	return invokeCommand("free_model");
}

/** Each piece of an answer, or of what the model thinks first, as it is written. */
export async function listenChatText(callback: (id: string, text: string, thought: boolean) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<{ id: string; text: string; thought?: boolean }>("chats://token", ({ payload }) =>
		callback(payload.id, payload.text, payload.thought === true),
	);
}

/** The memory's files, one for each topic. */
export async function memoryPages(): Promise<MemoryPage[]> {
	return isTauriRuntime() ? invokeCommand("memory_pages") : [];
}

/** Saves a page; `was` is what it said when it was opened. */
export async function saveMemoryPage(kind: MemoryKind, was: string, text: string): Promise<MemoryPage[]> {
	return invokeCommand("memory_save_page", { kind, was, text });
}

export async function showMemoryFolder(): Promise<void> {
	return invokeCommand("memory_show_folder");
}

/** The memory file as it is, to be saved elsewhere. */
export async function exportMemory(): Promise<string> {
	return invokeCommand("memory_export");
}

/** What importing would do, before the person says yes. */
export async function checkMemoryImport(text: string): Promise<MemoryImport> {
	return invokeCommand("memory_import_check", { text });
}

export async function importMemory(text: string): Promise<MemoryImport> {
	return invokeCommand("memory_import", { text });
}

export async function listProjects(): Promise<Project[]> {
	return isTauriRuntime() ? invokeCommand("projects_list") : [];
}

export async function chooseFolder(title: string): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const path = await open({ directory: true, multiple: false, title });
	return typeof path === "string" ? path : null;
}

export async function addProject(path: string): Promise<Project> {
	return invokeCommand("projects_add", { path });
}

/** Makes an empty folder called `name` in `parent`, and adds it. */
export async function createProject(parent: string, name: string): Promise<Project> {
	return invokeCommand("projects_create", { parent, name });
}

export async function renameProject(id: string, name: string): Promise<void> {
	await invokeCommand("projects_rename", { id, name });
}

/** Takes it off the list. The folder stays as it is. */
export async function removeProject(id: string): Promise<void> {
	await invokeCommand("projects_remove", { id });
}

export async function listFiles(place: FilePlace): Promise<FileEntry[]> {
	return isTauriRuntime() ? invokeCommand("files_list", { place }) : [];
}

export async function listDocuments(): Promise<WorkDocument[]> {
	return isTauriRuntime() ? invokeCommand("documents_list") : [];
}

export async function readFile(place: FilePlace, path: string): Promise<string> {
	return invokeCommand("files_read", { place, path });
}

/** `was` is the text the person started from: a file changed since is not written over. */
export async function writeFile(place: FilePlace, path: string, was: string, text: string): Promise<void> {
	await invokeCommand("files_write", { place, path, was, text });
}

export async function createFile(place: FilePlace, path: string, isFolder: boolean): Promise<void> {
	await invokeCommand("files_create", { place, path, isFolder });
}

export async function renameFile(place: FilePlace, from: string, to: string): Promise<void> {
	await invokeCommand("files_rename", { place, from, to });
}

/** The copy's path. */
export async function copyFile(place: FilePlace, path: string): Promise<string> {
	return invokeCommand("files_copy", { place, path });
}

export async function binFile(place: FilePlace, path: string): Promise<void> {
	await invokeCommand("files_bin", { place, path });
}

/** Asks for files and copies them in; how many, or null when none were picked. */
export async function addFiles(place: FilePlace, folder: string): Promise<number | null> {
	if (!isTauriRuntime()) return null;
	const picked = await open({ multiple: true, title: "Add files" });
	if (!picked || picked.length === 0) return null;
	return invokeCommand("files_bring_in", { place, folder, from: Array.isArray(picked) ? picked : [picked] });
}

/** Starts or ends hands-free dictation into the text box in use. */
export async function toggleDictation(): Promise<void> {
	if (isTauriRuntime()) await invokeCommand("dictation_toggle");
}

export interface RunningServer {
	name: string;
	isRunning: boolean;
	/** Where it can be seen, once it has said so. */
	url: string | null;
	log: string[];
}

/** What can be started in a project, as name and command, and what runs. */
export interface ProjectServers {
	choices: Array<[string, string]>;
	now: RunningServer | null;
}

export async function listServers(project: string): Promise<ProjectServers> {
	return invokeCommand("servers_list", { project });
}

export async function startServer(project: string, name: string): Promise<void> {
	await invokeCommand("servers_start", { project, name });
}

export async function stopServer(project: string): Promise<void> {
	await invokeCommand("servers_stop", { project });
}

export async function listenServersChanged(callback: (project: string) => void): Promise<() => void> {
	if (!isTauriRuntime()) return () => {};
	return listen<string>("servers://changed", (event) => callback(event.payload));
}
