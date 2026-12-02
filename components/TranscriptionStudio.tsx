"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { describeError, logDiagnostic } from "@/lib/diagnostics";
import { MODEL_OPTIONS } from "@/components/transcription-studio/constants";
import { LANGUAGES } from "@/lib/defaults";
import type { RuntimeProfile } from "@/lib/types";
import { useRuntimeBootstrap } from "@/components/transcription-studio/hooks/useRuntimeBootstrap";
import { useSystemReadinessWizard } from "@/components/transcription-studio/hooks/useSystemReadinessWizard";
import { useDesktopMenuBindings } from "@/components/transcription-studio/hooks/useDesktopMenuBindings";
import { useAgentBridge } from "@/components/transcription-studio/hooks/useAgentBridge";
import { ReadinessDriftBanner } from "@/components/readiness/ReadinessDriftBanner";
import { AppShell } from "@/components/home/AppShell";
import type { PageId } from "@/components/home/nav";
import { DictionaryPage } from "@/components/home/pages/DictionaryPage";
import { HistoryPage } from "@/components/home/pages/HistoryPage";
import { HomePage } from "@/components/home/pages/HomePage";
import { SettingsPage } from "@/components/home/pages/SettingsPage";
import { SnippetsPage } from "@/components/home/pages/SnippetsPage";
import { TonePage } from "@/components/home/pages/TonePage";
import { useDictationStatus } from "@/components/home/useDictationStatus";
import { useHistory } from "@/components/home/useHistory";
import { UpdateReadyBanner } from "@/components/transcription-studio/components/UpdateReadyBanner";
import { useAutoUpdate } from "@/components/transcription-studio/hooks/useAutoUpdate";
import {
	isTauriRuntime,
	listenReadinessChanged,
	listenReadinessWindowClosed,
	openReadinessWindow,
} from "@/lib/tauri";

/** How long a message from a menu command stays up. */
const FLASH_MS = 6000;

export function TranscriptionStudio() {
	// The engine's latest progress line, for the agent bridge.
	const [status, setStatus] = useState<string>("");
	// A short-lived message from a menu command.
	const [flash, setFlash] = useState<string>("");
	useEffect(() => {
		if (!flash) return;
		const timer = window.setTimeout(() => setFlash(""), FLASH_MS);
		return () => window.clearTimeout(timer);
	}, [flash]);

	const appUpdate = useAutoUpdate();
	const [page, setPage] = useState<PageId>("home");

	const {
		report: readinessReport,
		needsWizard,
		driftIds,
		check: recheckReadiness,
		hasBlockingItems: hasReadinessIssues,
		refreshAcknowledgement,
	} = useSystemReadinessWizard();

	const isTauri = isTauriRuntime();

	// In a web preview (no Tauri runtime) we never gate the UI on the readiness
	// wizard — there is no native runtime to bootstrap.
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

	const dictation = useDictationStatus(settings.dictationEnabled);
	// A web preview has nothing on disk; let it show an empty History at once.
	const history = useHistory(
		!isTauri || (hasAcceptedEula && !isCheckingEula),
		settings.autoCopy,
	);

	const openReadiness = useCallback(() => {
		// Failing to open readiness used to be silent, which is the worst
		// outcome for the one screen that explains why nothing else works.
		void openReadinessWindow().catch((error: unknown) => {
			logDiagnostic("error", "readiness", "Could not open readiness window", {
				error: describeError(error),
			});
		});
	}, []);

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

	// Readiness lives in its own window, so its results arrive as events rather
	// than as shared React state.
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

	const { transcribeFile } = history;
	const onTranscribeFile = useCallback(async (): Promise<void> => {
		setPage("history");
		await transcribeFile();
	}, [transcribeFile]);

	useDesktopMenuBindings({
		onTranscribeFile,
		setStatus: setFlash,
		setSettings,
		settings,
		onOpenSystemReadiness: openReadiness,
	});

	// Development-only: lets an AI agent observe and drive the running app. The
	// hook is inert in a packaged build.
	useAgentBridge(
		{
			page,
			isTranscribing: history.isTranscribing,
			isBootstrapping,
			status,
			historyCount: history.entries.length,
			settings,
		},
		{
			transcribeFile: (path?: string) => {
				setPage("history");
				void transcribeFile(path);
			},
			updateSettings: (patch) => {
				setSettings((prev) => ({ ...prev, ...patch }));
			},
			navigate: setPage,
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

	const isRestartBlocked = isBootstrapping || history.isTranscribing;
	// A ref as well, so an install in progress sees work started after the click.
	const isRestartBlockedRef = useRef<boolean>(isRestartBlocked);
	isRestartBlockedRef.current = isRestartBlocked;

	const setupFailed = runtimeBootstrapMessage.startsWith("Runtime setup failed");

	return (
		<div className="loudio-shell loudio-shell-app">
			<AppShell
				page={page}
				onNavigate={setPage}
				notice={
					<>
						<ReadinessDriftBanner driftIds={driftIds} onReview={openReadiness} />
						{isBootstrapping ?
							<p className="app-status" role="status">
								Preparing the speech engine… {Math.round(runtimeBootstrapPercent)}%
								{runtimeBootstrapMessage ? ` · ${runtimeBootstrapMessage}` : ""}
							</p>
						: setupFailed ?
							<p className="app-status app-status-error" role="alert">
								{runtimeBootstrapMessage}
							</p>
						: flash ?
							<p className="app-status" role="status">
								{flash}
							</p>
						:	null}
						<UpdateReadyBanner
							stage={appUpdate.stage}
							version={appUpdate.version}
							isBusy={isRestartBlocked}
							hasTranscript={false}
							onInstall={() => {
								void appUpdate.installAndRestart(() => !isRestartBlockedRef.current);
							}}
						/>
					</>
				}
				sidebarFoot={
					hasReadinessIssues ?
						<button
							type="button"
							className="app-nav-alert"
							onClick={openReadiness}>
							Action needed
						</button>
					:	null
				}>
				{page === "home" ?
					<HomePage
						settings={settings}
						dictation={dictation.status}
						history={history}
						onNavigate={setPage}
					/>
				: page === "history" ?
					<HistoryPage
						history={history}
						settings={settings}
						isTauri={isTauri}
						onNavigate={setPage}
					/>
				: page === "dictionary" ?
					<DictionaryPage settings={settings} setSettings={setSettings} />
				: page === "snippets" ?
					<SnippetsPage settings={settings} setSettings={setSettings} />
				: page === "tone" ?
					<TonePage settings={settings} setSettings={setSettings} />
				:	<SettingsPage
						settings={settings}
						setSettings={setSettings}
						profiles={profiles}
						activeProfileModel={activeProfile?.model}
						modelOptions={MODEL_OPTIONS}
						languages={LANGUAGES}
						dictation={{
							status: dictation.status,
							requestAccess: dictation.requestAccess,
							openPrivacySettings: dictation.openPrivacySettings,
						}}
						updates={{
							supported: appUpdate.isSupported,
							enabled: appUpdate.isEnabled,
							setEnabled: appUpdate.setEnabled,
						}}
						onOpenReadiness={openReadiness}
					/>
				}
			</AppShell>
		</div>
	);
}
