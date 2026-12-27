export interface RuntimeProfile {
	id: string;
	title: string;
	description: string;
	engine: "whisper_cpp" | "openai_whisper";
	model: string;
	recommended: boolean;
}

export interface AppSettings {
	profileId: string;
	customModel?: string;
	/** The rewriting model, chosen on the Models page. */
	rewriteModel?: string;
	language: string;
	task: "transcribe" | "translate";
	autoCopy: boolean;
	temperature: number;
	beamSize: number;
	manualEnginePath?: string;
	micDeviceId?: string;
	/** Domain terms biased during decoding, one per line. */
	customVocabulary: string;
	/** Confirmed corrections replayed after decoding. */
	learnedTerms: LearnedTerm[];
	/**
	 * Language the translate task outputs, as ISO-639-1.
	 *
	 * "auto" means English — the only direction Whisper itself can produce.
	 * Anything else runs the transcript through NLLB-200 afterwards.
	 */
	translateTargetLanguage: string;
	/**
	 * Which NLLB checkpoint translation uses.
	 *
	 * "small" (~2.5 GB) is the default; "large" (~5.5 GB) is more accurate but
	 * costs roughly twice the disk and is slower per sentence.
	 */
	translationModelSize: "small" | "large";
	/** Spoken triggers that expand to saved text. */
	snippets: Snippet[];
	/** How much the text is tidied after transcription. */
	cleanupLevel: CleanupLevel;
	/** Dictate into other apps with a held key. */
	dictationEnabled: boolean;
	/** Keep the text of each dictation in History. Audio is never kept. */
	keepHistory: boolean;
	/** Keep what was said and how it was written, to train a model with. */
	keepExamples: boolean;
	/** The key or keys held to dictate. */
	dictationKey: DictationKey;
	/** Another key that does the same, or "none". */
	dictationKey2: DictationKey;
	/** Add words fixed right after dictating to the dictionary. */
	learnFromCorrections: boolean;
	/** Keep the Bar on screen while idle, as a dash that opens on hover. */
	showBarAlways: boolean;
	/** A short tip above the Bar after each dictation. */
	showTips: boolean;
	/** The local model punctuates every tone; keeps it loaded (about 1.3 GB) until unused for 10 minutes. */
	smartPunctuation: boolean;
	/** Languages the person speaks, main one first. Auto Detect keeps to these. */
	spokenLanguages: string[];
	/** When a call app starts using the microphone, the Bar offers to take notes. */
	offerNotesForCalls: boolean;
	/** Notes record you from "builtin" (this computer's), "system", or a device id. */
	notesMicrophone?: string;
	/** The voice answers are read aloud in, such as "am_michael". */
	readAloudVoice?: string;
	/** Chat may offer notes to remember; each waits for an OK. */
	learnFromChats?: boolean;
	/** What Chat may do on the computer: Settings, Safety. */
	mayLook?: boolean;
	mayClean?: boolean;
	mayClose?: boolean;
	mayAdmin?: boolean;
	/** Looks after this computer without asking, in Chat and Code; what could be lost for good still asks. */
	lookAfter?: boolean;
	/** How long a model that can think does so in Chat: "off", "low", "medium" or "high". */
	chatThinking?: string;
	/** With text selected, a spoken instruction ("make this shorter") edits it. */
	editByVoice: boolean;
	/** Closing the window leaves Loudio running in the menu bar. */
	keepRunning: boolean;
	/** Show Loudio's icon in the Dock (macOS). */
	showInDock: boolean;
}

export type CleanupLevel = "exact" | "light" | "clearer" | "shorter";

/** Keys held together, by their `KeyboardEvent.code`: "Fn", "ControlLeft+Space".
 *  Older versions saved "fn", "rightOption", "rightCommand" or "rightControl". */
export type DictationKey = string;

/** Saying `trigger` types `expansion`. */
export interface Snippet {
	trigger: string;
	expansion: string;
}

/** A confirmed `heard -> intended` correction. */
export interface LearnedTerm {
	heard: string;
	intended: string;
	hits: number;
	/** Added by the person in the Dictionary, so used at once. */
	manual?: boolean;
}

/** Whether a saved correction is used: "learning" waits for the same fix again. */
export type LearnedTermStatus = "active" | "learning" | "ignored";

export interface TranscriptionRequest {
	audioPath: string;
	settings: AppSettings;
}

export interface TranscriptionResponse {
	text: string;
	languageDetected?: string;
	elapsedMs: number;
	modelUsed: string;
}

/** A dictation or a transcribed file, kept as text. */
export interface HistoryEntry {
	id: string;
	createdAtMs: number;
	source: "dictation" | "file";
	text: string;
	fileName?: string;
	recordingStem?: string;
}

/** What was said and how it should be written, kept to train a model with. */
export interface Example {
	id: string;
	createdAtMs: number;
	said: string;
	written: string;
	tone: CleanupLevel;
	/** The rewriting model that wrote it. */
	model: string;
	approved: boolean;
	/** Changed by the person from what the model wrote. */
	edited: boolean;
}

export interface RecordingHistoryItem {
	id: string;
	fileName: string;
	absolutePath: string;
	extension: string;
	sizeBytes: number;
	createdAtEpochMs: number;
	createdAtIso: string;
}

/** A suggested correction awaiting the user's confirmation. */
export interface CorrectionCandidate {
	heard: string;
	intended: string;
}
