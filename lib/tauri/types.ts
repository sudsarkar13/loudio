import type { AppSettings } from "@/lib/types";

export interface MicrophoneTranscriptionPayload {
	audioBase64: string;
	mimeType?: string;
	settings: AppSettings;
}

export interface RuntimeBootstrapProgressEvent {
	percent: number;
	message: string;
	done: boolean;
	/** True when `percent` was not measured; show the step as ongoing. */
	indeterminate: boolean;
}

export interface TranscriptionProgressEvent {
	partialText?: string | null;
	status: string;
	done: boolean;
	error: boolean;
}

export type ReadinessState =
	| "missing"
	| "installed"
	| "outdated"
	| "failed"
	| "skipped"
	| "unknown";

export type ReadinessActionKind = "install" | "reinstall" | "update" | "none";

export type ReadinessSeverity = "required" | "recommended" | "optional";

/** Where Loudio keeps something on this computer. */
export interface StorageLocation {
	/** Matches a readiness check's id where there is one. */
	id: string;
	label: string;
	what: string;
	/** null when the tool is not installed. */
	path: string | null;
}

export interface ReadinessCheck {
	id: string;
	name: string;
	description: string;
	required: string;
	current: string | null;
	state: ReadinessState;
	actionKind: ReadinessActionKind;
	severity: ReadinessSeverity;
	manualCommand: string | null;
	detail: string | null;
	platformSupported: boolean;
	/** Newer stable release on offer, or null when already current. */
	available: string | null;
}

export interface ReadinessReport {
	generatedAt: string;
	os: string;
	arch: string;
	items: ReadinessCheck[];
	drift: string[];
	/** Set where Loudio brings everything itself, so that one button does it. */
	setup: SetupOffer | null;
}

/** What the one button of the setup page gets. */
export interface SetupOffer {
	/** What each tool downloads, in bytes, by check id. */
	tools: Record<string, number>;
	/** The speech models to choose from. */
	models: { id: string; bytes: number; detail: string; suggested: boolean }[];
	/** The one that is chosen, or suggested for this computer. */
	model: string;
}

export interface ReadinessProgressEvent {
	id: string;
	percent: number;
	message: string;
	done: boolean;
	error: boolean;
	/** True when `percent` was not measured; show the step as ongoing. */
	indeterminate?: boolean;
}

/** How Loudio was installed. Decides whether it may update itself. */
export type InstallFlavor = "snap" | "flatpak" | "native";

export interface InstallInfo {
	flavor: InstallFlavor;
	label: string;
	enginesAreBundled: boolean;
}

/** What dictating into other apps needs from this system, and whether it has it. */
export interface DictationStatus {
	/** False on systems where this is not built yet. */
	supported: boolean;
	/** Listening for the key right now. */
	running: boolean;
	/** The key that is held to dictate, as the person sees it. */
	key: string;
	/** Another key that does the same; empty if there is none. */
	secondKey: string;
	inputMonitoring: boolean;
	accessibility: boolean;
	/** Allowed to record. */
	microphone: boolean;
	/** Set when the last attempt failed, in words for the person. */
	problem: string | null;
	/** Fn is the key, and macOS also opens emoji or dictation on Fn. */
	fnKeyConflict: boolean;
}

/** One key of a shortcut. */
export interface ShortcutKey {
	code: string;
	/** As it is printed on this system's keyboards. */
	label: string;
}

/** What came of pressing keys in the window for choosing a shortcut. */
export interface CheckedShortcut {
	keys: ShortcutKey[];
	/** What to save; empty if it cannot be used. */
	setting: string;
	/** Why it cannot be used. */
	problem: string | null;
	/** What using it takes away. */
	note: string | null;
}

/** Linux: the GNOME extension that draws the Bar. */
export interface BarExtensionStatus {
	/** Its files are in the extensions folder. */
	installed: boolean;
	/** What is there is what this Loudio carries. */
	current: boolean;
	/** It is not switched off in GNOME. */
	enabled: boolean;
	/** It is showing the Bar right now. */
	attached: boolean;
}

/** Whether Clearer and Shorter can run here. */
export interface Voice {
	id: string;
	name: string;
	/** The country whose English it speaks. */
	country: string;
	woman: boolean;
}

export interface VoiceStatus {
	ready: boolean;
	/** A download is under way, perhaps started before the page was opened. */
	installing: boolean;
	/** What is left to download; null where there is no voice for this computer. */
	downloadBytes: number | null;
	voices: Voice[];
}

export type VoiceProgress = Omit<RewriteProgress, "part">;

export interface RewriteStatus {
	engineReady: boolean;
	/** Installed but fails to start; reinstalling usually fixes it. */
	engineBroken: boolean;
	modelReady: boolean;
	modelName: string;
	modelBytes: number;
	/** Loaded and answering. */
	loaded: boolean;
	canInstallEngine: boolean;
	/** The size of the download, where there is one for this processor. */
	engineDownloadBytes: number | null;
	manualCommand: string;
}

/** A model download running, or stopped partway (Linux and Windows). */
export interface ModelDownload {
	id: string;
	received: number;
	/** 0 where only the model's finished size is known. */
	total: number;
	running: boolean;
}

/** Installing the engine or downloading the model. */
export interface RewriteProgress {
	part: "engine" | "model";
	message: string;
	/** Only when measured. */
	percent: number | null;
	done: boolean;
	error: boolean;
}

/** One tone's result in a comparison. */
export interface ToneAttempt {
	outcome: "ok" | "rejected" | "short" | "unavailable";
	text: string | null;
	millis: number;
}

export interface TonePreview {
	exact: string;
	light: string;
	clearer: ToneAttempt;
	shorter: ToneAttempt;
}

/** A model Loudio uses, for the help page. */
export interface ModelInfo {
	/** What installModel and deleteModel take, e.g. "whisper:small". */
	id: string;
	name: string;
	role: string;
	detail: string;
	bytes: number | null;
	installed: boolean;
	inUse: boolean;
	location: string | null;
	/** Loudio can download it from the Models page. */
	canInstall: boolean;
	kind: "speech" | "rewrite" | "speakers" | "translation";
	/** Can be chosen as the one model of its kind. */
	canUse: boolean;
	/** How it suits this computer. */
	fit: "good" | "slow" | "too-big" | "no-space" | "unknown";
	/** About how much memory it takes while in use. */
	memoryNeeded: number | null;
	/** The one of its kind suggested for this computer. */
	recommended: boolean;
	facts: {
		parameters: string | null;
		quantization: string | null;
		languages: string | null;
		licence: string | null;
		/** Its page on Hugging Face (or GitHub). */
		source: string | null;
		/** What it can take in. */
		capabilities: ModelCapability[];
		/** How a rewriting model did in Loudio's tests. */
		scores: ModelScores | null;
		/** It can think before it answers in Chat. */
		thinks: boolean;
	};
}

/** Tests a model passed, of each kind. */
export interface ModelScores {
	rewriting: number;
	code: number;
	automations: number;
	reasoning: number;
	memory: number;
	/** Nothing for a model that cannot read pictures. */
	pictures: number | null;
}

/** What a model can take in: speech, text or images. */
export type ModelCapability = "audio" | "text" | "vision";

/** This computer's memory and free disk, for the Models page. */
export interface DeviceInfo {
	memory: number | null;
	freeDisk: number | null;
}

/** One stretch of speech in a note. */
export interface NoteSegment {
	/** "you" is the microphone; "others" is the call's sound. */
	source: "you" | "others";
	startMs: number;
	endMs?: number | null;
	text: string;
	/** What Loudio wrote, when the person has corrected the line. */
	heard?: string;
	/** Which of the others spoke, from 1, once speakers are told apart. */
	speaker?: number | null;
}

/** The text box in use in this window, with the text around its cursor. */
export interface OwnField {
	before: string;
	selected: string;
	after: string;
}

/** One fix made in a line of a transcript. */
export interface LineFix {
	heard: string;
	intended: string;
	/** What the Dictionary now does with it; null when it was not learned. */
	status: "active" | "learning" | "ignored" | null;
	/** How often the same mistake is in the note's other lines. */
	elsewhere: number;
}

/** What to do when a browser call is being noted without names. */
export type NamesHelp = "setUp" | "reload";

/** Someone on the call, named by the meeting page. */
export interface Participant {
	name: string;
	/** The person taking the notes. */
	you: boolean;
	/** When they were first and last seen, since the note started. */
	joinedMs: number;
	lastSeenMs: number;
	/** How much of the transcript is theirs; 0 when they said nothing, null when
	 *  the meeting page did not show who was speaking. */
	spokeMs: number | null;
}

export interface Note {
	id: string;
	title: string;
	createdAtMs: number;
	endedAtMs: number | null;
	status: "recording" | "transcribing" | "labelling" | "summarizing" | "done";
	/** Made from a recording file, with everyone on one track. */
	imported?: boolean;
	segments: NoteSegment[];
	summary: string | null;
	decisions: string[];
	actionItems: string[];
	/** Names for the speakers; the first is Speaker 1's. Empty means unnamed. */
	speakerNames?: string[];
	/** Everyone who was on the call, when the meeting page could be read. */
	participants?: Participant[];
	problem: string | null;
}

/** A note's kept recording: your voice on the left, the call on the right. */
export interface NoteAudio {
	path: string;
	bytes: number;
}

/** A microphone notes can record from. */
export interface Microphone {
	id: string;
	name: string;
	/** This computer's own microphone. */
	builtIn: boolean;
}

export interface SpeakersStatus {
	/** Speaker labels can run on this computer. */
	supported: boolean;
	installed: boolean;
}

export interface SpeakersProgress {
	message: string;
	percent: number | null;
	done: boolean;
	error: boolean;
}

export interface NoteListing {
	id: string;
	title: string;
	createdAtMs: number;
	endedAtMs: number | null;
	status: Note["status"];
	words: number;
}

export interface NoteRecording {
	noteId: string;
	startedMs: number;
}

/** How much Loudio does by itself in a chat or task. */
export type WorkMode = "every" | "changes" | "plan" | "alone";

export type WorkArea = "chat" | "code";

/** A folder the person lets Loudio work in. */
export interface Project {
	id: string;
	name: string;
	path: string;
}

/** A chat or task in the sidebar's list. */
export interface ChatListing {
	id: string;
	area: WorkArea;
	project: string | null;
	title: string;
	updatedAtMs: number;
	state: "working" | "waiting" | "idle";
}

export interface DiffLine {
	/** " " kept, "+" added, "-" taken out, "…" lines left out here. */
	sign: " " | "+" | "-" | "…";
	text: string;
	number: number;
}

/** What a step did, or wants to do, to a file. */
export interface FileChange {
	path: string;
	isNew: boolean;
	diff: { added: number; removed: number; lines: DiffLine[] };
}

export type MemoryKind = "person" | "work" | "likes" | "projects" | "problems" | "other";

/** One topic's file of what Chat remembers. */
export interface MemoryPage {
	kind: MemoryKind;
	title: string;
	/** One fact to a line. */
	text: string;
	/** Lines in the file that may not be kept, which no chat is given. */
	left: string[];
}

/** A note Chat remembers about the person. */
export interface MemoryNote {
	/** Never changes and is never given to another note. */
	number: number;
	text: string;
	kind: MemoryKind;
	by: "you" | "chat" | "import";
	madeMs: number;
	changedMs: number;
	usedMs: number;
}

/** What importing a memory file does. */
export interface MemoryImport {
	added: MemoryNote[];
	changed: MemoryNote[];
	same: number;
	rejected: number;
}

export interface ChatStep {
	kind: "step";
	id: string;
	tool: string;
	label: string;
	status: "waiting" | "done" | "failed" | "refused" | "undone";
	result: string;
	change: FileChange | null;
	/** What only the person can do now, such as signing in. */
	turn: string | null;
	/** What Undo puts back where it is not a file or a note: "2 recordings". */
	undo?: string;
	/** What the person can run in a terminal instead of saying yes. */
	command?: string;
	atMs: number;
}

export type ChatMessage =
	| { kind: "user"; text: string; files: string[]; atMs: number }
	| { kind: "assistant"; text: string; thought?: { text: string; ms: number }; atMs: number }
	| { kind: "problem"; text: string; atMs: number }
	| ChatStep;

export interface Chat {
	id: string;
	area: WorkArea;
	project: string | null;
	title: string;
	mode: WorkMode;
	messages: ChatMessage[];
	/** The first `summarized` messages, shortened for the model. */
	summary: string | null;
	summarized: number;
	/** Tokens it took when it was last answered. */
	used: number;
	/** It may use the browser. */
	browser: boolean;
	/** Websites the person said yes to, in this chat only. */
	sites: string[];
	/** Answers pinned as chapters, by their place in `messages`. */
	chapters: number[];
}

/** The page in Loudio's own browser. */
export interface BrowserState {
	isOpen: boolean;
	url: string;
	title: string;
	isLoading: boolean;
	/** Something to tell the person, such as a file that was saved. */
	notice: string;
}

/** Admin cleanups without the system's password each time. */
export interface AdminMode {
	isOn: boolean;
	/** On, but not working until the password is given once more. */
	needsRenewal: boolean;
	/** Why it can't be turned on here. */
	whyNot: string | null;
	hasLog: boolean;
}

/** A warning before the memory or the disk runs out. */
export interface ComputerWarning {
	kind: "memory" | "disk";
	text: string;
	/** Loudio's own model is loaded, and freeing it gives memory back. */
	modelLoaded: boolean;
}

export interface OpenedChat {
	chat: Chat;
	working: boolean;
	/** Tokens there is room for. */
	room: number;
}

/** Whose files: a project's, or a chat's documents. */
export type FilePlace = { project: string } | { chat: string };

export interface FileEntry {
	/** Inside the folder, with "/" on every system. */
	path: string;
	isFolder: boolean;
	bytes: number;
}

/** A document a chat made. */
export interface WorkDocument {
	chat: string;
	title: string;
	path: string;
	updatedAtMs: number;
}

/** One matter Hindsight noted, or what the person told it. */
export interface HindsightNote {
	id: string;
	code: string;
	kind: "problem" | "hardToFind" | "known" | "missing" | "outside" | "toSort" | "wish";
	part: string;
	feature: string;
	featureName: string;
	isWish: boolean;
	title: string;
	detail?: string;
	/** What the last time was like: "Took 21 s, usually 4 s". */
	lastTime?: string;
	times: number;
	firstMs: number;
	lastMs: number;
	versions: string[];
	system: string;
	/** How often the feature worked since it last happened. */
	workedSince: number;
	/** The message it is about. Its words stay in the chat. */
	said?: { chat: string; atMs: number };
	feedback?: { words: string; pictures: string[] };
}

export interface HindsightReport {
	/** "2026-12-28", in this computer's time. */
	day: string;
	text: string;
	/** "64 dictations · 9 answers in Chat"; empty when nothing was used. */
	uses: string;
	/** The ids of its notes. */
	notes: string[];
}

export interface HindsightWorking {
	part: string;
	name: string;
	state: "works" | "weak" | "broken" | "missing" | "untried";
	worked: number;
	failed: number;
}

export type HindsightIssueState = "draft" | "approved" | "posted" | "dropped";

/** Loudio posts, signed in as the person; or GitHub's page opens, filled in. */
export type HindsightWay = "signIn" | "browser";

export interface HindsightGitHub {
	/** Null until the person has chosen. */
	way: HindsightWay | null;
	/** Who is signed in. */
	login: string | null;
	/** Whether this version can sign in at all. */
	canSignIn: boolean;
	/** Whether pictures can be posted from Loudio. */
	takesPictures: boolean;
}

/** What became of an issue on its way to GitHub. */
export interface HindsightPosted {
	/** What looks private and was not agreed to. If there is any, nothing was done. */
	private: string[];
	/** It was posted in the browser before, without Loudio being told. */
	isThere: boolean;
	/** The older issue it was added to, or belongs to. */
	addedTo: number | null;
	/** To be put on the clipboard: the page could not be filled in with it. */
	copy: string | null;
}

/** What could be posted on GitHub of a note. */
export interface HindsightIssue {
	/** Of its note. */
	id: string;
	/** Empty for the person's own words. */
	feature: string;
	title: string;
	text: string;
	/** Names, for `getHindsightPicture`. */
	pictures: string[];
	state: HindsightIssueState;
	/** Where it is on GitHub. The number is null if it was posted in the browser. */
	posted?: { number: number | null; comment: number | null; isNew: boolean };
	/** It may be on GitHub: the answer did not come. */
	begun?: boolean;
	/** Pictures that went there. */
	sent?: string[];
	isWish: boolean;
	lastMs: number;
}

export interface HindsightLook {
	version: string;
	/** The last seen first. */
	notes: HindsightNote[];
	/** Today first. */
	reports: HindsightReport[];
	workings: HindsightWorking[];
	/** The last seen first. */
	issues: HindsightIssue[];
	github: HindsightGitHub;
}
