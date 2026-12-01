"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { describeError, logDiagnostic } from "@/lib/diagnostics";
import { MODEL_OPTIONS } from "@/components/transcription-studio/constants";
import {
	formatPlaybackTime,
	formatRecordingDate,
	formatRecordingSize,
} from "@/components/transcription-studio/utils/format";
import { LANGUAGES } from "@/lib/defaults";
import { chooseAudioFile } from "@/lib/tauri";
import type { RecordingHistoryItem, RuntimeProfile } from "@/lib/types";
import { useCompactWindowMode } from "@/components/transcription-studio/hooks/useCompactWindowMode";
import { useMicrophoneRecorder } from "@/components/transcription-studio/hooks/useMicrophoneRecorder";
import { useRecordingHistory } from "@/components/transcription-studio/hooks/useRecordingHistory";
import { useRuntimeBootstrap } from "@/components/transcription-studio/hooks/useRuntimeBootstrap";
import { useSystemReadinessWizard } from "@/components/transcription-studio/hooks/useSystemReadinessWizard";
import { useTranscriptWorkflow } from "@/components/transcription-studio/hooks/useTranscriptWorkflow";
import { useDesktopMenuBindings } from "@/components/transcription-studio/hooks/useDesktopMenuBindings";
import { useAgentBridge } from "@/components/transcription-studio/hooks/useAgentBridge";
import { useMicrophoneDevices } from "@/components/transcription-studio/hooks/useMicrophoneDevices";
import { CompactShell } from "@/components/transcription-studio/components/CompactShell";
import { GeneralTopStrip } from "@/components/transcription-studio/components/GeneralTopStrip";
import { RecordingHistoryView } from "@/components/transcription-studio/components/RecordingHistoryView";
import { SettingsPanel } from "@/components/transcription-studio/components/SettingsPanel";
import { ReadinessDriftBanner } from "@/components/readiness/ReadinessDriftBanner";
import { UpdateReadyBanner } from "@/components/transcription-studio/components/UpdateReadyBanner";
import { useAutoUpdate } from "@/components/transcription-studio/hooks/useAutoUpdate";
import { WorkspaceActivityView } from "@/components/transcription-studio/components/WorkspaceActivityView";
import {
	isAndroidRuntime,
	isTauriRuntime,
	listenReadinessChanged,
	listenReadinessWindowClosed,
	openReadinessWindow,
} from "@/lib/tauri";

export function TranscriptionStudio() {
	const {
		result,
		transcriptDraft,
		engineTranscript,
		livePreviewTranscript,
		status,
		isTranscribing,
		isMicTranscribing,
		transcriptDraftRef,
		setStatus,
		setTranscriptDraft,
		onTranscribe: runTranscription,
		transcribeMicrophoneBlob: runMicrophoneTranscription,
		clearTranscriptView: clearTranscriptDraft,
		onCopy: copyTranscriptDraft,
		transcriptWordCount,
		transcriptCharacterCount,
	} = useTranscriptWorkflow();

	const [audioPath, setAudioPath] = useState<string>("");

	// Held here rather than in the banner so downloads continue in compact mode.
	const appUpdate = useAutoUpdate();

	const {
		report: readinessReport,
		needsWizard,
		driftIds,
		check: recheckReadiness,
		hasBlockingItems: hasReadinessIssues,
		refreshAcknowledgement,
	} = useSystemReadinessWizard();

	const isTauri = isTauriRuntime();

	// Resolved after mount so the prerendered markup matches the first render.
	const [isPhone, setIsPhone] = useState<boolean>(false);
	useEffect(() => {
		setIsPhone(isAndroidRuntime());
	}, []);

	// In a web preview (no Tauri runtime) we never gate the UI on the readiness
	// wizard — there is no native runtime to bootstrap and no recordings on disk
	// to list. The wizard itself is also hidden in this mode so the preview is
	// fully usable without a "Loudio" desktop build.
	const hasAcceptedEula = !isTauri || !needsWizard;
	const isCheckingEula = !isTauri || !readinessReport;

	const {
		profiles,
		settings,
		setSettings,
		isBootstrapping,
		runtimeBootstrapPercent,
		runtimeBootstrapMessage,
	} = useRuntimeBootstrap({
		hasAcceptedEula,
		isCheckingEula,
		setStatus,
	});

	const {
		isCompactMode,
		compactAnchor,
		onToggleCompactMode,
		onMoveCompactAnchor,
		onStartCompactDrag,
	} = useCompactWindowMode({
		hasAcceptedEula,
		isCheckingEula,
		setStatus,
	});

	const openReadiness = useCallback(() => {
		// Failing to open readiness used to be silent, which is the worst
		// outcome for the one screen that explains why nothing else works.
		void openReadinessWindow().catch((error: unknown) => {
			logDiagnostic("error", "readiness", "Could not open readiness window", {
				error: describeError(error),
			});
		});
	}, []);

	const onReviewDrift = useCallback(() => {
		openReadiness();
	}, [openReadiness]);

	// Auto-open at most once per launch. Without the guard, a user who closes
	// the window while something is still outstanding would have it reopened by
	// the very next re-check — the window would refuse to stay shut.
	const hasAutoOpenedReadiness = useRef<boolean>(false);
	useEffect(() => {
		if (!isTauri || hasAutoOpenedReadiness.current) return;
		if (isCheckingEula) return;
		if (!needsWizard) {
			logDiagnostic("info", "readiness", "System is ready; window not opened");
			hasAutoOpenedReadiness.current = true;
			return;
		}
		hasAutoOpenedReadiness.current = true;
		logDiagnostic("info", "readiness", "Opening readiness window at startup");
		openReadiness();
	}, [isCheckingEula, isTauri, needsWizard, openReadiness]);

	// Readiness now lives in its own window, so its results arrive as events
	// rather than as shared React state.
	useEffect(() => {
		if (!isTauri) return;
		let disposed = false;
		const unlisteners: Array<() => void> = [];

		const onChanged = () => {
			// The acknowledgement flag is read from storage, not from the
			// payload: the other window has already written it, and re-reading
			// keeps the two windows from disagreeing.
			refreshAcknowledgement();
			void recheckReadiness(true);
		};

		void listenReadinessChanged(onChanged).then((unlisten) => {
			if (disposed) unlisten();
			else unlisteners.push(unlisten);
		});
		void listenReadinessWindowClosed(onChanged).then((unlisten) => {
			if (disposed) unlisten();
			else unlisteners.push(unlisten);
		});

		return () => {
			disposed = true;
			unlisteners.forEach((unlisten) => unlisten());
		};
	}, [isTauri, recheckReadiness, refreshAcknowledgement]);

	const {
		devices: microphoneDevices,
		hasPermission: hasMicrophonePermission,
		isEnumerating: isEnumeratingMicrophones,
		errorMessage: microphoneErrorMessage,
		requestPermission: requestMicrophonePermission,
		refresh: refreshMicrophoneDevices,
	} = useMicrophoneDevices();

	const onMicBlobReady = useCallback(
		(blob: Blob, _mimeType: string) => {
			void runMicrophoneTranscription(blob, settings);
		},
		[runMicrophoneTranscription, settings],
	);

	const {
		isRecording,
		micBlob,
		micMimeType,
		onToggleMicRecording,
		clearMicCapture,
	} = useMicrophoneRecorder({
		selectedDeviceId: settings.micDeviceId ?? "",
		setStatus,
		onMicBlobReady,
	});

	const [activeGeneralView, setActiveGeneralView] = useState<
		"activity" | "history"
	>("activity");

	const {
		recordingHistory,
		isLoadingRecordingHistory,
		deletingRecordingPath,
		selectedRecordingPaths,
		isDeletingSelectedRecordings,
		playingRecordingPath,
		isPlaybackPlaying,
		playbackCurrentSec,
		playbackDurationSec,
		playbackRate,
		playbackReady,
		allHistorySelected,
		hasSelectedRecordings,
		activePlaybackItem,
		loadRecordingHistory,
		onDeleteRecording,
		onToggleSelectRecording,
		onToggleSelectAllRecordings,
		onDeleteSelectedRecordings,
		onDeleteAllRecordings,
		onPlayRecording,
		onSeekPlayback,
		onStepPlayback,
		onSetPlaybackRate,
		onToggleActivePlayback,
		recordingsDiskUsageBytes,
		legacyDirs,
		legacyDiskUsageBytes,
		isMigratingLegacyRecordings,
		currentRecordingsOutputDir,
		migrateLegacyRecordingDirs,
		revealRecordingsOutputDirInFinder,
	} = useRecordingHistory({ setStatus });

	// If a previously selected microphone is no longer present (unplugged, BT
	// disconnected, etc.), fall back to the system default so the next recording
	// attempt does not fail with an OverconstrainedError.
	useEffect(() => {
		const selectedDeviceId = (settings.micDeviceId ?? "").trim();
		if (!selectedDeviceId) return;
		if (isEnumeratingMicrophones) return;

		const stillAvailable = microphoneDevices.some(
			(device) => device.deviceId === selectedDeviceId,
		);

		if (!stillAvailable) {
			setSettings((prev) => ({ ...prev, micDeviceId: "" }));
			setStatus(
				"Selected microphone is no longer available. Falling back to the system default.",
			);
		}
	}, [
		isEnumeratingMicrophones,
		microphoneDevices,
		settings.micDeviceId,
		setSettings,
		setStatus,
	]);

	const onPickAudio = useCallback(async () => {
		// The picker returns a content URI the engine cannot open yet.
		if (isAndroidRuntime()) {
			setStatus("Audio files are not supported on Android yet. Use the microphone.");
			return;
		}

		const picked = await chooseAudioFile();
		if (picked) {
			setAudioPath(picked);
			clearMicCapture();
			setStatus("Audio file selected. Ready to transcribe.");
		} else {
			setStatus("No file selected.");
		}
	}, [clearMicCapture, setStatus]);

	const onTranscribe = useCallback(async (): Promise<void> => {
		await runTranscription(audioPath, settings);
	}, [runTranscription, audioPath, settings]);

	const onCopy = useCallback(async (): Promise<void> => {
		await copyTranscriptDraft();
	}, [copyTranscriptDraft]);

	const clearTranscriptView = useCallback((): void => {
		clearTranscriptDraft();
	}, [clearTranscriptDraft]);

	useDesktopMenuBindings({
		onPickAudio,
		onTranscribe,
		onToggleMicRecording,
		onToggleCompactMode,
		clearTranscriptView,
		transcriptDraftRef,
		setStatus,
		setSettings,
		settings,
		isCompactMode,
		onOpenSystemReadiness: openReadiness,
	});

	// Development-only: lets an AI agent observe and drive the running app. The
	// hook is inert in a packaged build.
	useAgentBridge(
		{
			windowMode: isCompactMode ? "compact" : "general",
			isRecording,
			isTranscribing: isTranscribing || isMicTranscribing,
			isBootstrapping,
			status,
			transcript: transcriptDraft,
			audioPath,
			activeView: activeGeneralView,
			settings,
			microphoneCount: microphoneDevices.length,
			hasMicrophonePermission,
		},
		{
			startRecording: () => {
				if (!isRecording) void onToggleMicRecording();
			},
			stopRecording: () => {
				if (isRecording) void onToggleMicRecording();
			},
			toggleCompactMode: () => {
				void onToggleCompactMode();
			},
			setCompactMode: (compact: boolean) => {
				if (compact !== isCompactMode) void onToggleCompactMode();
			},
			transcribeFile: (path?: string) => {
				if (path) setAudioPath(path);
				void runTranscription(path ?? audioPath, settings);
			},
			clearTranscript: clearTranscriptView,
			updateSettings: (patch) => {
				setSettings((prev) => ({ ...prev, ...patch }));
			},
			selectView: setActiveGeneralView,
			openReadiness,
		},
	);

	const activeProfile = useMemo(
		() =>
			profiles.find(
				(profile: RuntimeProfile) => profile.id === settings.profileId,
			) ?? profiles[0],
		[profiles, settings.profileId],
	);

	const selectedAudioLabel = useMemo(() => {
		if (!audioPath) return "No file selected";
		const parts = audioPath.split(/[\\/]/);
		return parts[parts.length - 1] || audioPath;
	}, [audioPath]);

	const selectedMicrophoneLabel = useMemo(() => {
		const selectedDeviceId = (settings.micDeviceId ?? "").trim();
		const match = microphoneDevices.find(
			(device) => device.deviceId === selectedDeviceId,
		);
		if (match) return `Input: ${match.label}`;
		return "Input: System default microphone";
	}, [microphoneDevices, settings.micDeviceId]);

	const busy =
		isBootstrapping ||
		isTranscribing ||
		isMicTranscribing ||
		isCheckingEula ||
		!hasAcceptedEula;

	const isRestartBlocked =
		isRecording || isTranscribing || isMicTranscribing || isBootstrapping;
	// A ref as well, so an install in progress sees work started after the click.
	const isRestartBlockedRef = useRef<boolean>(isRestartBlocked);
	isRestartBlockedRef.current = isRestartBlocked;

	function onUseRecordingForTranscription(item: RecordingHistoryItem): void {
		if (isRecording || isBootstrapping || isMicTranscribing || isTranscribing) {
			setStatus(
				"Please wait for the current recording/transcription task to finish.",
			);
			return;
		}

		setAudioPath(item.absolutePath);
		clearMicCapture();
		setActiveGeneralView("activity");
		setStatus(
			`Selected ${item.fileName} for transcription. Adjust settings and click Transcribe.`,
		);
	}

	useEffect(() => {
		if (isCompactMode) return;
		if (activeGeneralView !== "history") return;
		if (isCheckingEula || !hasAcceptedEula) return;

		void loadRecordingHistory();
	}, [
		activeGeneralView,
		hasAcceptedEula,
		isCheckingEula,
		isCompactMode,
		loadRecordingHistory,
	]);

	return (
		<main
			className={
				isCompactMode ? "loudio-shell loudio-shell-compact" : "loudio-shell"
			}>
			{isCompactMode ?
				<CompactShell
					compactAnchor={compactAnchor}
					onStartCompactDrag={onStartCompactDrag}
					onMoveCompactAnchor={onMoveCompactAnchor}
					onToggleCompactMode={onToggleCompactMode}
					busy={busy}
					isRecording={isRecording}
					isTranscribing={isTranscribing}
					audioPath={audioPath}
					transcriptDraft={transcriptDraft}
					livePreviewTranscript={livePreviewTranscript}
					onPickAudio={() => {
						void onPickAudio();
					}}
					onToggleMicRecording={() => {
						void onToggleMicRecording();
					}}
					onTranscribe={() => {
						void onTranscribe();
					}}
					onCopy={() => {
						void onCopy();
					}}
					onClearTranscript={clearTranscriptView}
					microphoneDevices={microphoneDevices}
					selectedMicrophoneDeviceId={(settings.micDeviceId ?? "").trim()}
					hasMicrophonePermission={hasMicrophonePermission}
					isEnumeratingMicrophones={isEnumeratingMicrophones}
					setSettings={setSettings}
					status={status}
					setTranscriptDraft={setTranscriptDraft}
					requestMicrophonePermission={() => {
						void requestMicrophonePermission();
					}}
				/>
			:	<>
					<GeneralTopStrip
						activeProfileTitle={activeProfile?.title ?? ""}
						isBootstrapping={isBootstrapping}
						activeView={activeGeneralView}
						onSelectView={setActiveGeneralView}
						onToggleCompactMode={onToggleCompactMode}
						hasReadinessIssues={hasReadinessIssues}
						onOpenReadiness={openReadiness}
						isPhone={isPhone}
					/>

					<ReadinessDriftBanner driftIds={driftIds} onReview={onReviewDrift} />
					<UpdateReadyBanner
						stage={appUpdate.stage}
						version={appUpdate.version}
						isBusy={isRestartBlocked}
						hasTranscript={transcriptDraft.trim().length > 0}
						onInstall={() => {
							// A transcript that changes during the install was not
							// covered by the warning the user just accepted.
							const draftAtClick = transcriptDraftRef.current;
							void appUpdate.installAndRestart(
								() =>
									!isRestartBlockedRef.current &&
									transcriptDraftRef.current === draftAtClick,
							);
						}}
					/>

					<section className="studio-layout">
						<SettingsPanel
							profiles={profiles}
							settings={settings}
							activeProfileModel={activeProfile?.model}
							modelOptions={MODEL_OPTIONS}
							languages={LANGUAGES}
							setSettings={setSettings}
							microphoneDevices={microphoneDevices}
							selectedMicrophoneDeviceId={(settings.micDeviceId ?? "").trim()}
							hasMicrophonePermission={hasMicrophonePermission}
							isEnumeratingMicrophones={isEnumeratingMicrophones}
							microphoneErrorMessage={microphoneErrorMessage}
							onRequestMicrophonePermission={requestMicrophonePermission}
							onRefreshMicrophoneDevices={refreshMicrophoneDevices}
							canAutoUpdate={appUpdate.isSupported}
							isAutoUpdateEnabled={appUpdate.isEnabled}
							onAutoUpdateChange={appUpdate.setEnabled}
						/>

						<section
							className={
								activeGeneralView === "history" ?
									"card studio-workspace studio-workspace-history"
								:	"card studio-workspace"
							}>
							{activeGeneralView === "activity" ?
								<WorkspaceActivityView
									isRecording={isRecording}
									busy={busy}
									isTranscribing={isTranscribing}
									audioPath={audioPath}
									transcriptDraft={transcriptDraft}
									engineTranscript={engineTranscript}
									settings={settings}
									setSettings={setSettings}
									livePreviewTranscript={livePreviewTranscript}
									selectedAudioLabel={selectedAudioLabel}
									micBlob={micBlob}
									selectedMicrophoneLabel={selectedMicrophoneLabel}
									isBootstrapping={isBootstrapping}
									runtimeBootstrapPercent={runtimeBootstrapPercent}
									runtimeBootstrapMessage={runtimeBootstrapMessage}
									status={status}
									transcriptWordCount={transcriptWordCount}
									transcriptCharacterCount={transcriptCharacterCount}
									result={result}
									setTranscriptDraft={setTranscriptDraft}
									onPickAudio={() => {
										void onPickAudio();
									}}
									onToggleMicRecording={() => {
										void onToggleMicRecording();
									}}
									onTranscribe={() => {
										void onTranscribe();
									}}
									onCopy={() => {
										void onCopy();
									}}
									onClearTranscript={clearTranscriptView}
								/>
							:	<RecordingHistoryView
									isLoadingRecordingHistory={isLoadingRecordingHistory}
									deletingRecordingPath={deletingRecordingPath}
									isDeletingSelectedRecordings={isDeletingSelectedRecordings}
									recordingHistory={recordingHistory}
									selectedRecordingPaths={selectedRecordingPaths}
									allHistorySelected={allHistorySelected}
									hasSelectedRecordings={hasSelectedRecordings}
									activePlaybackItem={activePlaybackItem}
									playbackReady={playbackReady}
									isPlaybackPlaying={isPlaybackPlaying}
									playbackRate={playbackRate}
									playbackCurrentSec={playbackCurrentSec}
									playbackDurationSec={playbackDurationSec}
									playingRecordingPath={playingRecordingPath}
									formatRecordingSize={formatRecordingSize}
									formatRecordingDate={formatRecordingDate}
									formatPlaybackTime={formatPlaybackTime}
									loadRecordingHistory={loadRecordingHistory}
									onToggleSelectAllRecordings={onToggleSelectAllRecordings}
									onDeleteSelectedRecordings={onDeleteSelectedRecordings}
									onDeleteAllRecordings={onDeleteAllRecordings}
									onStepPlayback={onStepPlayback}
									onToggleActivePlayback={onToggleActivePlayback}
									onSetPlaybackRate={onSetPlaybackRate}
									onSeekPlayback={onSeekPlayback}
									onPlayRecording={onPlayRecording}
									onUseRecordingForTranscription={
										onUseRecordingForTranscription
									}
									onDeleteRecording={onDeleteRecording}
									onToggleSelectRecording={onToggleSelectRecording}
									recordingsDiskUsageBytes={recordingsDiskUsageBytes}
									legacyDirs={legacyDirs}
									legacyDiskUsageBytes={legacyDiskUsageBytes}
									isMigratingLegacyRecordings={isMigratingLegacyRecordings}
									currentRecordingsOutputDir={currentRecordingsOutputDir}
									revealRecordingsOutputDir={revealRecordingsOutputDirInFinder}
									onMigrateLegacyRecordings={migrateLegacyRecordingDirs}
									isTauri={isTauri}
								/>
							}
						</section>
					</section>
				</>
			}
		</main>
	);
}
