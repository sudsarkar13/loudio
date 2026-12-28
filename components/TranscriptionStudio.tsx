"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { AppCommand } from "@/lib/app-menu";
import { logDiagnostic, revealDiagnosticsLogs } from "@/lib/diagnostics";
import { useCommand } from "@/components/home/windowCommands";
import { MODEL_OPTIONS } from "@/components/transcription-studio/constants";
import { LANGUAGES } from "@/lib/defaults";
import type { RuntimeProfile } from "@/lib/types";
import { useRuntimeBootstrap } from "@/components/transcription-studio/hooks/useRuntimeBootstrap";
import { useSystemReadinessWizard } from "@/components/transcription-studio/hooks/useSystemReadinessWizard";
import { useDesktopMenuBindings } from "@/components/transcription-studio/hooks/useDesktopMenuBindings";
import { useAgentBridge } from "@/components/transcription-studio/hooks/useAgentBridge";
import { ReadinessDriftBanner } from "@/components/readiness/ReadinessDriftBanner";
import { SystemSetup } from "@/components/readiness/SystemSetup";
import { AppShell } from "@/components/home/AppShell";
import type { PageId } from "@/components/home/nav";
import type { Area } from "@/components/home/WindowBar";
import { useTrail } from "@/components/home/useTrail";
import { WorkArea } from "@/components/work/WorkArea";
import { WorkSidebar } from "@/components/work/WorkSidebar";
import type { Place, WorkPlace } from "@/components/work/places";
import { useWork } from "@/components/work/useWork";
import { DictionaryPage } from "@/components/home/pages/DictionaryPage";
import { HistoryPage } from "@/components/home/pages/HistoryPage";
import { HomePage } from "@/components/home/pages/HomePage";
import { NotesPage } from "@/components/home/pages/NotesPage";
import { useNotes } from "@/components/home/useNotes";
import { SettingsPage, type SettingsSection } from "@/components/home/pages/SettingsPage";
import { SettingsDialog } from "@/components/home/SettingsDialog";
import { HindsightButton } from "@/components/home/hindsight/HindsightButton";
import { useShotTrip } from "@/components/home/hindsight/useShotTrip";
import { useWindowShots } from "@/components/home/hindsight/useWindowShots";
import { HindsightPage } from "@/components/home/pages/HindsightPage";
import { ExamplesPage } from "@/components/home/pages/ExamplesPage";
import { SnippetsPage } from "@/components/home/pages/SnippetsPage";
import { TonePage } from "@/components/home/pages/TonePage";
import { HelpPage } from "@/components/home/pages/HelpPage";
import { useDictationStatus } from "@/components/home/useDictationStatus";
import { useOwnField } from "@/components/home/useOwnField";
import { useHistory } from "@/components/home/useHistory";
import { UpdateReadyBanner } from "@/components/transcription-studio/components/UpdateReadyBanner";
import { useAutoUpdate } from "@/components/transcription-studio/hooks/useAutoUpdate";
import {
	addProject,
	chooseFolder,
	invokeCommand,
	runRuntimeBootstrap,
	getInstallLocationWarning,
	isTauriRuntime,
	listenLearnedCorrection,
	listenModelChosen,
	listenAppNavigate,
	getPersistedSettings,
	sendMessage,
	showMainWindow,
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
	useWindowShots();

	// Running from the disk image: updates and permissions both fail there.
	const [locationWarning, setLocationWarning] = useState<string | null>(null);
	useEffect(() => {
		void getInstallLocationWarning()
			.then(setLocationWarning)
			.catch(() => setLocationWarning(null));
	}, []);
	const trail = useTrail<Place>({ area: "voice", page: "home" });
	const { place, go } = trail;
	// Each area opens where it was left.
	const left = useRef<Partial<Record<Area, Place>>>({});
	// Shown for a picture only: nobody went there.
	const [isPassing, setIsPassing] = useState<boolean>(false);
	if (!isPassing) left.current[place.area] = place;
	const isHindsight = place.area === "voice" ? place.page === "hindsight" : place.view === "hindsight";
	// Where its button goes back to.
	const beforeHindsight = useRef<Partial<Record<Area, Place>>>({});
	if (!isHindsight && !isPassing) beforeHindsight.current[place.area] = place;
	const behind = isHindsight ? (beforeHindsight.current[place.area] ?? place) : place;
	const page: PageId =
		place.area === "voice" ? place.page
		: left.current.voice?.area === "voice" ? left.current.voice.page
		: "home";
	const setPage = useCallback((target: PageId) => go({ area: "voice", page: target }), [go]);
	const work = useWork();
	const [workProblem, setWorkProblem] = useState<string>("");
	const goToWork = useCallback(
		(target: WorkPlace) => {
			setWorkProblem("");
			go(target);
		},
		[go],
	);
	const currentProject =
		(behind.area === "code" && (behind.view === "new" || behind.view === "project") ? behind.project
		: behind.area === "code" ? work.chats.find((chat) => behind.view === "chat" && chat.id === behind.id)?.project
		: null) ??
		work.projects[0]?.id ??
		null;
	const startOf = (area: Area): Place =>
		area === "voice" ? { area, page: "home" }
		: area === "chat" ? { area, view: "new" }
		: { area, view: "new", project: currentProject };
	const openArea = (area: Area) => go(left.current[area] ?? startOf(area));
	const toggleHindsight = () => {
		const { area } = place;
		const before = beforeHindsight.current[area];
		// The sidebar beside Hindsight can delete the chat that was open.
		const isGone =
			before && before.area !== "voice" && before.view === "chat" && !work.chats.some((chat) => chat.id === before.id);
		go(
			isHindsight ? (before && !isGone ? before : startOf(area))
			: area === "voice" ? { area, page: "hindsight" }
			: { area, view: "hindsight" },
		);
	};

	// Settings opens over the current page rather than replacing it.
	const [settingsSection, setSettingsSection] = useState<SettingsSection | null>(null);
	const openSettings = useCallback((section: SettingsSection = "general") => {
		setSettingsSection(section);
	}, []);
	const placeNow = useRef<Place>(place);
	placeNow.current = place;
	const { taken, take, forget } = useShotTrip((at) => {
		if ("settings" in at) {
			setSettingsSection(at.settings);
			return () => {
				setSettingsSection(null);
				return true;
			};
		}
		const from = place;
		setIsPassing(true);
		trail.replace(at);
		return () => {
			setIsPassing(false);
			const isThere = JSON.stringify(placeNow.current) === JSON.stringify(at);
			if (isThere) trail.replace(from);
			return isThere;
		};
	});
	const navigate = useCallback(
		(target: PageId) => {
			if (target === "settings") openSettings();
			// Models is a part of Settings.
			else if (target === "models") openSettings("models");
			else setPage(target);
		},
		[openSettings, setPage],
	);

	// The menu-bar menu opens pages here.
	useEffect(() => {
		let stop: (() => void) | null = null;
		let disposed = false;
		void listenAppNavigate((target) => navigate(target as PageId)).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, [navigate]);

	// One readiness state for the whole window: the setup page installs
	// through it, and the sidebar and the startup gate read from it.
	const readiness = useSystemReadinessWizard();
	const {
		report: readinessReport,
		needsWizard,
		driftIds,
		hasBlockingItems: hasReadinessIssues,
		enterApp,
		setupIds,
	} = readiness;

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
		runtimeBootstrapIsMeasured,
		runtimeBootstrapMessage,
	} = useRuntimeBootstrap({
		hasAcceptedEula,
		isCheckingEula,
		setStatus,
	});

	const dictation = useDictationStatus(
		settings.dictationEnabled,
		`${settings.dictationKey} ${settings.dictationKey2}`,
	);
	// Pages word themselves for a system Loudio cannot type into other apps on.
	const hasDictation = dictation.status?.supported !== false;
	const notes = useNotes();
	useOwnField();

	// A word fixed right after dictating is saved to the dictionary by Loudio
	// itself, even with this window closed; the window takes the saved list.
	useEffect(() => {
		let disposed = false;
		let unlisten: (() => void) | null = null;
		// Before anything can be changed here, the window may have missed a
		// fix saved while it was closed: read the saved list again on focus.
		const refresh = () => {
			void getPersistedSettings()
				.then((saved) => {
					if (!saved || disposed) return;
					setSettings((prev) =>
						JSON.stringify(prev.learnedTerms) === JSON.stringify(saved.learnedTerms) ? prev
						:	{ ...prev, learnedTerms: saved.learnedTerms },
					);
				})
				.catch(() => undefined);
		};
		window.addEventListener("focus", refresh);
		void listenLearnedCorrection(({ learnedTerms }) => {
			setSettings((prev) => ({ ...prev, learnedTerms }));
		}).then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		});
		return () => {
			disposed = true;
			window.removeEventListener("focus", refresh);
			unlisten?.();
		};
	}, [setSettings]);
	// A model or thinking level that is chosen is saved by Loudio itself; the
	// window takes it, or its next save would put the old one back.
	useEffect(() => {
		let disposed = false;
		let unlisten: (() => void) | null = null;
		void listenModelChosen(({ customModel, rewriteModel, chatThinking }) => {
			setSettings((prev) => ({ ...prev, customModel, rewriteModel, chatThinking }));
		}).then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		});
		return () => {
			disposed = true;
			unlisten?.();
		};
	}, [setSettings]);
	const history = useHistory(settings.autoCopy);

	const openReadiness = useCallback(() => {
		setPage("setup");
	}, [setPage]);

	// Show setup at most once per launch on its own. Without the guard, a user
	// who leaves the page while something is still outstanding would be sent
	// back by the very next re-check.
	const hasAutoOpenedReadiness = useRef<boolean>(false);
	useEffect(() => {
		if (!isTauri || hasAutoOpenedReadiness.current) return;
		if (isCheckingEula) return;
		hasAutoOpenedReadiness.current = true;
		if (!needsWizard) {
			logDiagnostic("info", "readiness", "System is ready; setup not shown");
			return;
		}
		logDiagnostic("info", "readiness", "Showing setup at startup");
		setPage("setup");
		// Started hidden at login, the window would keep setup out of sight.
		void showMainWindow().catch(() => undefined);
	}, [isCheckingEula, isTauri, needsWizard, setPage]);

	// Leaving setup for any other place does what Continue does, at once or when
	// what is still installing is done. Until then the engine is not prepared,
	// with nothing to say so.
	const isInSetup = place.area === "voice" && page === "setup";
	const hasSeenSetup = useRef<boolean>(false);
	useEffect(() => {
		if (isInSetup) hasSeenSetup.current = true;
		else if (hasSeenSetup.current && needsWizard && !hasReadinessIssues) enterApp();
	}, [enterApp, hasReadinessIssues, isInSetup, needsWizard]);

	// The one click of the setup page is the only one: dictation is on and Home
	// is open once everything has arrived, wherever the person went meanwhile.
	const isSettingUp = setupIds.length > 0;
	const wasSettingUp = useRef<boolean>(false);
	useEffect(() => {
		if (wasSettingUp.current && !isSettingUp && !hasReadinessIssues) {
			enterApp();
			setSettings((prev) => ({ ...prev, dictationEnabled: true }));
			if (isInSetup) setPage("home");
		}
		wasSettingUp.current = isSettingUp;
	}, [enterApp, hasReadinessIssues, isInSetup, isSettingUp, setPage, setSettings]);

	const { transcribeFile } = history;
	const onTranscribeFile = useCallback(async (): Promise<void> => {
		setPage("history");
		await transcribeFile();
	}, [setPage, transcribeFile]);

	useDesktopMenuBindings(settings.autoCopy);
	const openChatWith = async (text: string): Promise<void> => {
		try {
			const opened = await sendMessage({ id: null, area: "chat", project: null, mode: "changes", text, files: [], autoFiles: false, browser: false });
			await work.refresh();
			goToWork({ area: "chat", view: "chat", id: opened.chat.id });
		} catch (failure) {
			openArea("chat");
			setWorkProblem(String(failure));
		}
	};
	const openProjectFolder = async (): Promise<void> => {
		try {
			const path = await chooseFolder("Choose the folder of one project");
			if (!path) return;
			const project = await addProject(path);
			await work.refresh();
			goToWork({ area: "code", view: "project", project: project.id });
		} catch (failure) {
			openArea("code");
			setWorkProblem(String(failure));
		}
	};
	useCommand((command) => {
		const doing: Partial<Record<AppCommand, () => void>> = {
			settings: () => openSettings(),
			about: () => openSettings("about"),
			updates: openReadiness,
			readiness: openReadiness,
			"new-chat": () => goToWork({ area: "chat", view: "new" }),
			"new-task": () => goToWork({ area: "code", view: "new", project: currentProject }),
			"open-folder": () => void openProjectFolder(),
			transcribe: () => void onTranscribeFile(),
			import: () => {
				setPage("notes");
				void notes.importRecording();
			},
			"area-voice": () => openArea("voice"),
			"area-chat": () => openArea("chat"),
			"area-code": () => openArea("code"),
			"auto-copy": () => setSettings((prev) => ({ ...prev, autoCopy: !prev.autoCopy })),
			back: trail.back,
			forward: trail.forward,
			home: () => setPage("home"),
			history: () => setPage("history"),
			notes: () => setPage("notes"),
			documents: () => goToWork({ area: "chat", view: "documents" }),
			dictionary: () => setPage("dictionary"),
			snippets: () => setPage("snippets"),
			tone: () => setPage("tone"),
			training: () => setPage("examples"),
			models: () => openSettings("models"),
			help: () => setPage("help"),
			logs: () => void revealDiagnosticsLogs(),
			reload: () => window.location.reload(),
			website: () => void invokeCommand<void>("open_link", { url: "https://github.com/sudsarkar13/loudio" }).catch(() => undefined),
			engine: () => {
				setPage("home");
				setFlash("Checking the speech engine…");
				void runRuntimeBootstrap()
					.then(setFlash)
					.catch((failure) => setFlash(String(failure)));
			},
		};
		doing[command]?.();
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
			navigate,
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

	const isRestartBlocked =
		isBootstrapping ||
		history.isTranscribing ||
		notes.isImporting ||
		work.chats.some((chat) => chat.state === "working") ||
		notes.notes.some((note) => note.status !== "done");
	// A ref as well, so an install in progress sees work started after the click.
	const isRestartBlockedRef = useRef<boolean>(isRestartBlocked);
	isRestartBlockedRef.current = isRestartBlocked;

	const setupFailed = runtimeBootstrapMessage.startsWith("Runtime setup failed");

	const hindsightPage = (
		<HindsightPage
			chatCount={work.chats.length}
			onOpenChat={(area, id) => goToWork({ area, view: "chat", id })}
			taken={taken}
			onTake={(id, target) => void take(id, target)}
			onTaken={forget}
		/>
	);

	return (
		<div className="loudio-shell loudio-shell-app">
			<AppShell
				page={settingsSection ? "settings" : page}
				onNavigate={navigate}
				area={place.area}
				onArea={openArea}
				isPassing={isPassing}
				isAutoCopy={settings.autoCopy}
				trail={trail}
				sidebar={
					place.area === "voice" ? undefined : (
						<WorkSidebar
							key={place.area}
							area={place.area}
							place={place}
							projectBehind={currentProject}
							work={work}
							onGo={goToWork}
							onProblem={setWorkProblem}
						/>
					)
				}
				fullBleed={page === "setup"}
				notice={
					page === "setup" || place.area !== "voice" ? null : <>
						{locationWarning ?
							<p className="app-status app-status-error" role="alert">
								{locationWarning}
							</p>
						:	null}
						<ReadinessDriftBanner driftIds={driftIds} onReview={openReadiness} />
						{isBootstrapping ?
							<p className="app-status" role="status">
								Preparing the speech engine…
								{runtimeBootstrapIsMeasured ?
									` ${Math.round(runtimeBootstrapPercent)}%`
								:	""}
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
				sidebarCorner={<HindsightButton isOpen={isHindsight} onToggle={toggleHindsight} />}
				sidebarFoot={
					isSettingUp ?
						<button
							type="button"
							className="btn btn-ghost"
							onClick={openReadiness}>
							Setting up Loudio…
						</button>
					: hasReadinessIssues ?
						<button
							type="button"
							className="app-nav-alert"
							onClick={openReadiness}>
							Action needed
						</button>
					:	null
				}>
				{place.area !== "voice" && place.view === "hindsight" ?
					<>
						{workProblem ?
							<p className="app-status app-status-error work-notice" role="alert">
								{workProblem}
							</p>
						:	null}
						<div className="work-page">
							<header className="work-head" data-tauri-drag-region />
							<div className="work-scroll">{hindsightPage}</div>
						</div>
					</>
				: place.area !== "voice" ?
					<WorkArea
						place={place}
						work={work}
						canDictate={hasDictation && settings.dictationEnabled}
						problem={workProblem}
						onGo={goToWork}
						onReplace={trail.replace}
						onOpenModels={() => openSettings("models")}
						onOpenSafety={() => openSettings("safety")}
					/>
				:	<div className="page-enter" key={page}>
					{page === "home" ?
						<HomePage
							settings={settings}
							dictation={dictation.status}
							history={history}
							onNavigate={navigate}
							onOpenSettings={openSettings}
							onAllowAccess={dictation.requestAccess}
							onOpenKeyboardSettings={dictation.openKeyboardSettings}
							onOpenChat={openChatWith}
						/>
					: page === "history" ?
						<HistoryPage
							history={history}
							settings={settings}
							isTauri={isTauri}
							hasDictation={hasDictation}
							onOpenSettings={openSettings}
						/>
					: page === "notes" ?
					<NotesPage notes={notes} dictation={dictation.status} />
				: page === "dictionary" ?
						<DictionaryPage settings={settings} setSettings={setSettings} />
					: page === "snippets" ?
						<SnippetsPage settings={settings} setSettings={setSettings} />
					: page === "tone" ?
						<TonePage
							settings={settings}
							setSettings={setSettings}
							history={history}
							hasDictation={hasDictation}
						/>
					: page === "help" ?
						<HelpPage hasDictation={hasDictation} />
					: page === "hindsight" ?
						hindsightPage
					: page === "examples" ?
						<ExamplesPage settings={settings} onOpenSettings={openSettings} />
					: page === "setup" ?
						<SystemSetup wizard={readiness} onDone={() => setPage("home")} />
					:	null}
				</div>
				}
			</AppShell>
			{settingsSection ?
				<SettingsDialog onClose={() => setSettingsSection(null)}>
					{(close) => (
						<SettingsPage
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
									openKeyboardSettings: dictation.openKeyboardSettings,
									changeKey: dictation.changeKey,
									removeSecondKey: dictation.removeSecondKey,
								}}
								updates={{
									supported: appUpdate.isSupported,
									enabled: appUpdate.isEnabled,
									setEnabled: appUpdate.setEnabled,
								}}
								onOpenReadiness={() => {
									close();
									openReadiness();
								}}
								onOpenExamples={() => {
									close();
									setPage("examples");
								}}
								initialSection={settingsSection}
								onClose={close}
							/>
					)}
				</SettingsDialog>
			:	null}
		</div>
	);
}
