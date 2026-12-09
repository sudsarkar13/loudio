"use client";

export {
	isAndroidRuntime,
	isTauriRuntime,
	invokeCommand,
	listenHistoryChanged,
	listenNotesChanged,
	listenNotesRecording,
	listenAppNavigate,
	listenSpeakersProgress,
	listenLearnedCorrection,
	listenRewriteProgress,
	listenReadinessProgress,
	listenRuntimeBootstrapProgress,
	listenTranscriptionProgress,
} from "@/lib/tauri/runtime";

export {
	checkSystemReadiness,
	chooseAudioFile,
	clearHistory,
	deleteHistoryEntry,
	downloadRewriteModel,
	getRewriteStatus,
	getModelsInfo,
	getDeviceInfo,
	getStorageLocations,
	installModel,
	useModel,
	deleteModel,
	deleteNote,
	getNote,
	getNotesRecording,
	listNotes,
	renameNote,
	resummarizeNote,
	getSpeakersStatus,
	installSpeakers,
	renameSpeaker,
	getOpenAtLogin,
	showMainWindow,
	getLearnedTermStatuses,
	setOpenAtLogin,
	startNotes,
	stopNotes,
	installRewriteEngine,
	previewTones,
	listHistory,
	transcribeFileToHistory,
	deleteMicrophoneRecording,
	getCurrentRecordingsOutputDir,
	getDictationStatus,
	getInstallInfo,
	getInstallLocationWarning,
	getMicrophoneRecordingPlaybackUrl,
	getPersistedSettings,
	getRecordingsDiskUsage,
	getRuntimeProfiles,
	revealRecordingsOutputDir,
	installReadinessItem,
	listLegacyRecordingDirs,
	listMicrophoneRecordingHistory,
	migrateLegacyRecordings,
	openKeyboardSettings,
	openPrivacySettings,
	requestDictationAccess,
	readFullLicense,
	readinessManualCommand,
	resetReadinessSkips,
	runRuntimeBootstrap,
	savePersistedSettings,
	skipReadinessItem,
	updateReadinessItem,
	startMicrophoneTranscription,
	startTranscription,
	suggestCorrections,
} from "@/lib/tauri/commands";

export type {
	LegacyMigrationResult,
	LegacyRecordingDir,
} from "@/lib/tauri/commands";

export { copyToClipboard, exportTextFile } from "@/lib/tauri/clipboard";

export {
	closeDesktopApp,
	isLinuxDesktop,
	minimizeDesktopAppWindow,
	setDesktopMenuBarVisible,
} from "@/lib/tauri/window";

export type {
	InstallFlavor,
	InstallInfo,
	MicrophoneTranscriptionPayload,
	ReadinessActionKind,
	ReadinessCheck,
	ReadinessProgressEvent,
	ReadinessReport,
	ReadinessSeverity,
	ReadinessState,
	RuntimeBootstrapProgressEvent,
	TranscriptionProgressEvent,
} from "@/lib/tauri/types";

export { setupDesktopAppMenu } from "@/lib/desktop-menu";
export type { DesktopMenuActions } from "@/lib/desktop-menu";
