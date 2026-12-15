import {
	useEffect,
	useState,
	type Dispatch,
	type ReactNode,
	type SetStateAction,
} from "react";
import { Check, Info, X } from "lucide-react";

import { AboutLoudio } from "@/components/home/AboutLoudio";
import { KeyChip, Select, SettingRow, Switch } from "@/components/home/parts";
import { useBarExtension } from "@/components/home/useBarExtension";
import { revealDiagnosticsLogs } from "@/lib/diagnostics";
import {
	fixScreenshotKey,
	getOpenAtLogin,
	listenDictationKey,
	isScreenshotKeyLost,
	isTauriRuntime,
	listMicrophones,
	setOpenAtLogin,
	showMeetExtension,
} from "@/lib/tauri";
import type { DictationStatus, Microphone } from "@/lib/tauri/types";
import type { AppSettings, DictationKey, RuntimeProfile } from "@/lib/types";

const DICTATION_KEYS: Array<{ value: DictationKey; label: string }> = [
	{ value: "fn", label: "fn (🌐)" },
	{ value: "rightOption", label: "Right Option ⌥" },
	{ value: "rightCommand", label: "Right Command ⌘" },
	{ value: "rightControl", label: "Right Control ⌃" },
];

/** Windows never sees fn: the keyboard keeps it to itself. */
const WINDOWS_KEYS: typeof DICTATION_KEYS = [
	{ value: "rightControl", label: "Right Ctrl" },
	{ value: "rightOption", label: "Right Alt" },
	{ value: "rightCommand", label: "Right Windows key" },
];

export type SettingsSection =
	| "general"
	| "speech"
	| "dictation"
	| "system"
	| "privacy"
	| "about";

type Section = SettingsSection;

/** Settings in groups, the way the sidebar shows them. */
const SECTION_GROUPS: Array<{ title: string; items: Array<{ id: Section; label: string }> }> = [
	{
		title: "Loudio",
		items: [
			{ id: "general", label: "General" },
			{ id: "dictation", label: "Dictation" },
			{ id: "speech", label: "Speech" },
		],
	},
	{
		title: "This computer",
		items: [
			{ id: "system", label: "System" },
			{ id: "privacy", label: "Privacy" },
		],
	},
	{
		title: "About",
		items: [
			{ id: "about", label: "About" },
		],
	},
];

interface LanguageOption {
	label: string;
	value: string;
}

interface SettingsPageProps {
	settings: AppSettings;
	setSettings: Dispatch<SetStateAction<AppSettings>>;
	profiles: RuntimeProfile[];
	activeProfileModel?: string;
	modelOptions: string[];
	languages: LanguageOption[];
	dictation: {
		status: DictationStatus | null;
		requestAccess: () => void;
		openPrivacySettings: () => void;
		openKeyboardSettings: () => void;
		/** Linux: the desktop asks for the key in a window of its own. */
		changeKey: (second: boolean) => void;
		removeSecondKey: () => void;
	};
	updates: {
		supported: boolean;
		enabled: boolean;
		setEnabled: (enabled: boolean) => void;
	};
	onOpenReadiness: () => void;
	onOpenExamples: () => void;
	/** Page to open on first show, for links from elsewhere in the app. */
	initialSection?: Section;
	/** Closes the panel Settings is shown in. */
	onClose: () => void;
}

/** A key chosen in the desktop's own window, which Linux asks for instead of a list. */
function PickedKey({
	name,
	isDown = false,
	onChange,
	onRemove,
}: {
	name: string;
	isDown?: boolean;
	onChange: () => void;
	onRemove?: () => void;
}) {
	return (
		<div className="key-control">
			{name ?
				<kbd className={isDown ? "key-chip key-chip-down" : "key-chip"}>{name}</kbd>
			:	<span className="muted">None</span>}
			<button type="button" className="btn btn-ghost" onClick={onChange}>
				Change
			</button>
			{name && onRemove ?
				<button type="button" className="btn btn-ghost" onClick={onRemove}>
					Remove
				</button>
			:	null}
		</div>
	);
}

/** A titled card of settings. `info` is an explanation, not a setting: it
 *  stays behind an ⓘ beside the title until asked for. */
function Group({ title, info, children }: { title?: string; info?: ReactNode; children: ReactNode }) {
	const [showInfo, setShowInfo] = useState<boolean>(false);
	return (
		<section className="setting-group">
			{title ?
				<h3 className="setting-group-title">
					{title}
					{info ?
						<button
							type="button"
							className="info-btn"
							aria-label={`About ${title}`}
							aria-expanded={showInfo}
							title={`About ${title}`}
							onClick={() => setShowInfo(!showInfo)}>
							<Info size={14} />
						</button>
					:	null}
				</h3>
			:	null}
			{info && showInfo ?
				<p className="setting-note setting-group-info">{info}</p>
			:	null}
			<div className="setting-card">{children}</div>
		</section>
	);
}

/** The languages Auto Detect keeps to: the main one first, then the others. */
function SpokenLanguages({
	spoken,
	languages,
	onChange,
}: {
	spoken: string[];
	languages: LanguageOption[];
	onChange: (spoken: string[]) => void;
}) {
	const [main = "en", ...others] = spoken;
	const name = (code: string) =>
		languages.find((language) => language.value === code)?.label ?? code;
	return (
		<>
			<SettingRow
				title="Main language"
				hint="When Loudio is unsure which language you spoke, or hears one you do not speak, it uses this one.">
				<Select
					label="Main language"
					value={main}
					onChange={(code) => onChange([code, ...[main, ...others].filter((other) => other !== code)])}>
					{languages.map((language) => (
						<option key={language.value} value={language.value}>
							{language.label}
						</option>
					))}
				</Select>
			</SettingRow>
			<SettingRow
				title="Other languages you speak"
				hint="Auto Detect keeps to these and your main language.">
				<div className="btn-row">
					{others.map((code) => (
						<button
							key={code}
							type="button"
							className="btn btn-ghost"
							aria-label={`Remove ${name(code)}`}
							onClick={() => onChange([main, ...others.filter((other) => other !== code)])}>
							{name(code)} <X size={14} aria-hidden="true" />
						</button>
					))}
					<Select
						label="Add a language"
						value=""
						onChange={(code) => code && onChange([main, ...others, code])}>
						<option value="">Add a language…</option>
						{languages
							.filter((language) => language.value !== main && !others.includes(language.value))
							.map((language) => (
								<option key={language.value} value={language.value}>
									{language.label}
								</option>
							))}
					</Select>
				</div>
			</SettingRow>
		</>
	);
}

/** Linux: on many laptops Print Screen is another key while fn is held. Shown
 *  only where the desktop does nothing with it. */
function ScreenshotKey() {
	const [state, setState] = useState<"fine" | "lost" | "fixed">("fine");
	const [problem, setProblem] = useState<string>("");

	useEffect(() => {
		void isScreenshotKeyLost()
			.then((isLost) => setState(isLost ? "lost" : "fine"))
			.catch(() => undefined);
	}, []);

	const fix = () =>
		void fixScreenshotKey()
			.then(() => setState("fixed"))
			.catch((failure) => setProblem(String(failure)));

	if (state === "fine") return null;
	return (
		<SettingRow
			title="Print Screen while holding fn"
			hint={
				problem ? problem
				: state === "fixed" ?
					"Fixed. Hold fn and press Print Screen to open the screenshot panel, also while you dictate."
				:	"On many laptops Print Screen becomes another key while fn is held, and your desktop does nothing with it. Press Fix to have it open the screenshot panel."
			}>
			{state === "lost" ?
				<button type="button" className="btn btn-primary" onClick={fix}>
					Fix
				</button>
			:	null}
		</SettingRow>
	);
}

/** Sets up the Chrome extension that puts people's names in notes. */
function MeetNames() {
	const [isShown, setIsShown] = useState<boolean>(false);
	const [problem, setProblem] = useState<string>("");

	const show = () =>
		void showMeetExtension()
			.then(() => setIsShown(true))
			.catch((failure) => setProblem(String(failure)));

	return (
		<SettingRow
			title="Names from Google Meet"
			hint={
				problem ? problem
				: isShown ?
					<>
						1. In Chrome, open <strong>chrome://extensions</strong> and turn on Developer mode.
						<br />
						2. Press Load unpacked and choose the folder that just opened.
						<br />
						3. Reload any Meet tab, then take notes in the call.
					</>
				:	"A Chrome extension that tells Loudio who is on a Meet call and who is speaking, so notes have names. They go only to Loudio on this computer, and only while it takes notes."
			}>
			<button type="button" className="btn btn-ghost" onClick={show}>
				{isShown ? "Show folder" : "Set up"}
			</button>
		</SettingRow>
	);
}

/** The microphone notes record you from. */
function NotesMicrophone({
	value,
	onChange,
}: {
	value: string;
	onChange: (value: string) => void;
}) {
	const [microphones, setMicrophones] = useState<Microphone[] | null>(null);

	useEffect(() => {
		if (!isTauriRuntime()) return;
		void listMicrophones()
			.then(setMicrophones)
			.catch(() => setMicrophones([]));
	}, []);

	if (microphones === null) return null;
	const builtIn = microphones.find((mic) => mic.builtIn);
	const others = microphones.filter((mic) => !mic.builtIn);
	const isMissing =
		value !== "builtin" && value !== "system" && !others.some((mic) => mic.id === value);

	return (
		<SettingRow
			title="Microphone for notes"
			hint="Your voice is recorded from this one even when headphones connect, so only the call's sound moves to them. If it is not connected, the system's microphone is used.">
			<Select label="Microphone for notes" value={value} onChange={onChange}>
				<option value="builtin">{builtIn?.name ?? "This computer's microphone"}</option>
				<option value="system">Same as the system</option>
				{others.map((mic) => (
					<option key={mic.id} value={mic.id}>
						{mic.name}
					</option>
				))}
				{isMissing ? <option value={value}>A microphone not connected now</option> : null}
			</Select>
		</SettingRow>
	);
}

function Access({ granted, label }: { granted: boolean; label: string }) {
	return (
		<li className={granted ? "access access-ok" : "access"}>
			{granted ? <Check size={14} aria-hidden="true" /> : <X size={14} aria-hidden="true" />}
			<span>{label}</span>
			<span className="muted">{granted ? "Allowed" : "Not allowed yet"}</span>
		</li>
	);
}

/** Read from and written to macOS's Login Items, not the settings file, so
 *  it stays right when changed in System Settings. */
function OpenAtLoginSwitch({ trayName, hasDictation }: { trayName: string; hasDictation: boolean }) {
	const [enabled, setEnabled] = useState<boolean | null>(null);
	const [problem, setProblem] = useState<string>("");

	useEffect(() => {
		if (!isTauriRuntime()) return;
		void getOpenAtLogin()
			.then(setEnabled)
			.catch(() => setEnabled(false));
	}, []);

	const change = (next: boolean) => {
		setProblem("");
		setEnabled(next);
		void setOpenAtLogin(next).catch((failure) => {
			setEnabled(!next);
			setProblem(String(failure));
		});
	};

	return (
		<SettingRow
			title="Open at login"
			hint={
				problem ||
				`Loudio starts when you log in, out of sight in the ${trayName}${hasDictation ? ", so dictation is ready without opening it" : ""}.`
			}>
			<Switch
				label="Open at login"
				checked={enabled ?? false}
				disabled={enabled === null}
				onChange={change}
			/>
		</SettingRow>
	);
}

export function SettingsPage(props: SettingsPageProps) {
	const { settings, setSettings, dictation, updates } = props;
	const [section, setSection] = useState<Section>(props.initialSection ?? "general");
	const [version, setVersion] = useState<string>("");
	// Known only once running in the window, like the ⌘, chip.
	const [isMac, setIsMac] = useState<boolean>(false);
	const [isLinux, setIsLinux] = useState<boolean>(false);
	const [isWindows, setIsWindows] = useState<boolean>(false);
	useEffect(() => {
		setIsMac(/mac/i.test(navigator.userAgent));
		setIsLinux(/linux/i.test(navigator.userAgent) && !/android/i.test(navigator.userAgent));
		setIsWindows(/windows/i.test(navigator.userAgent));
	}, []);
	// The same setting is worded for the system it runs on.
	const systemName = isMac ? "macOS" : isLinux ? "Ubuntu / Linux" : "Windows";
	const trayName = isMac ? "menu bar" : isLinux ? "top bar" : "system tray";
	const quitKeys = isMac ? "⌘Q" : "Ctrl+Q";
	const keyChoices = isWindows ? WINDOWS_KEYS : DICTATION_KEYS;
	// What is saved until a key is chosen is fn, which stands for right Ctrl on Windows.
	const keyInUse = isWindows && settings.dictationKey === "fn" ? "rightControl" : settings.dictationKey;
	const soundSettings =
		isMac ? "System Settings > Sound > Input"
		: isLinux ? "Settings > Sound > Input"
		: "Settings > System > Sound";

	useEffect(() => {
		if (!isTauriRuntime()) return;
		void import("@tauri-apps/api/app")
			.then((app) => app.getVersion())
			.then(setVersion)
			.catch(() => setVersion(""));
	}, []);

	const patch = (change: Partial<AppSettings>) =>
		setSettings((prev) => ({ ...prev, ...change }));
	const isTranslating = settings.task === "translate";
	const translateTarget = (settings.translateTargetLanguage ?? "auto").trim();
	const needsTranslationModel =
		translateTarget !== "auto" && translateTarget !== "en" && translateTarget !== "";
	const status = dictation.status;
	const barExtension = useBarExtension();
	// Whether a dictation key is down right now, for checking it.
	const [keyDown, setKeyDown] = useState(false);
	useEffect(() => {
		let stop: (() => void) | undefined;
		void listenDictationKey(setKeyDown).then((unlisten) => {
			stop = unlisten;
		});
		return () => stop?.();
	}, []);
	// Where Loudio cannot type into other apps, nothing about dictation or the
	// Bar is offered. Assumed possible until the system has answered.
	const hasDictation = status?.supported !== false;
	const missingAccess =
		status !== null &&
		status.supported &&
		(!status.microphone || !status.inputMonitoring || !status.accessibility);

	return (
		<>
			<header className="settings-dialog-head">
				<h1>Settings</h1>
				<button
					type="button"
					className="icon-btn settings-close"
					aria-label="Close Settings"
					onClick={props.onClose}>
					<X size={16} />
				</button>
			</header>

			<div className="settings-layout">
				<div className="settings-tabs" role="tablist" aria-label="Settings sections">
					{SECTION_GROUPS.map((group) => (
						<div key={group.title} className="settings-tab-group" role="presentation">
							<span className="settings-tab-group-title">{group.title}</span>
							{group.items.map((item) => (
								<button
									key={item.id}
									type="button"
									role="tab"
									aria-selected={section === item.id}
									className={
										section === item.id ? "settings-tab settings-tab-active" : "settings-tab"
									}
									onClick={() => setSection(item.id)}>
									{item.label}
								</button>
							))}
						</div>
					))}
				</div>

				{/* A new element per section, so each opens at its top. */}
				<div key={section} className="settings-body">
					{section === "general" ?
						<>
							<Group>
								<SettingRow
									title="Microphone"
									hint={
										hasDictation ?
											`Dictation records from the system's default input. Choose it in ${soundSettings}.`
										:	`Loudio records from the system's default microphone. Choose it in ${soundSettings}.`
									}
								/>
								<NotesMicrophone
									value={settings.notesMicrophone ?? "builtin"}
									onChange={(notesMicrophone) => patch({ notesMicrophone })}
								/>
								<MeetNames />
								<SettingRow
									title={isTranslating ? "Spoken language" : "Language"}
									hint={
										settings.language === "auto" ?
											"Each phrase is kept in the language it was spoken in, so you can mix languages; pause briefly when you switch."
										:	"Speech in any other language is turned into this one. Choose Auto Detect to keep each language as spoken."
									}>
									<Select
										label="Language"
										value={settings.language}
										onChange={(language) => patch({ language })}>
										{props.languages.map((language) => (
											<option key={language.value} value={language.value}>
												{language.label}
											</option>
										))}
									</Select>
								</SettingRow>
								{settings.language === "auto" ?
									<SpokenLanguages
										spoken={settings.spokenLanguages ?? ["en"]}
										languages={props.languages.filter((language) => language.value !== "auto")}
										onChange={(spokenLanguages) => patch({ spokenLanguages })}
									/>
								:	null}
								<SettingRow
									title="Copy results automatically"
									hint="When a file you transcribe in History is done, its text goes on the clipboard.">
									<Switch
										label="Copy results automatically"
										checked={settings.autoCopy}
										onChange={(autoCopy) => patch({ autoCopy })}
									/>
								</SettingRow>
								{hasDictation ?
									<SettingRow
										title="Offer to take notes in calls"
										hint="When Zoom, Teams, Meet or another call app starts using the microphone, the Bar asks whether to take notes. Notes started that way stop when the call ends.">
										<Switch
											label="Offer to take notes in calls"
											checked={settings.offerNotesForCalls ?? true}
											onChange={(offerNotesForCalls) => patch({ offerNotesForCalls })}
										/>
									</SettingRow>
								:	null}
								{status?.supported ?
									<SettingRow
										title="Edit selected text by voice"
										hint="Select text, hold the key and say what to do: “make this shorter”, “fix the grammar”, “translate to Spanish”, or start with “Loudio,” for anything else. Uses the rewrite model from Tone.">
										<Switch
											label="Edit selected text by voice"
											checked={settings.editByVoice}
											onChange={(editByVoice) => patch({ editByVoice })}
										/>
									</SettingRow>
								:	null}
								{status?.supported ?
									<SettingRow
										title="Show tips after dictating"
										hint="A short tip above the Bar about a feature you may not have tried. Close it, or it goes by itself after a few seconds. Needs the Bar shown at all times.">
										<Switch
											label="Show tips after dictating"
											checked={settings.showTips}
											disabled={!settings.showBarAlways}
											onChange={(showTips) => patch({ showTips })}
										/>
									</SettingRow>
								:	null}
							</Group>
							{hasDictation ?
							<Group title="Dictation keys">
								{status?.supported ?
									<SettingRow
										title="Key to hold"
										hint={
											isLinux ?
												`Most keyboards not made by Apple have no fn key; choose another key instead. Hold it now to check that Loudio sees it${keyDown ? ": it does" : ""}.`
											: isWindows ?
												"You can change apps while you hold it: the text goes where the cursor is when you let go. Pressing another key while holding it cancels, so shortcuts still work. If right Alt types letters like € on your keyboard, choose another."
											:	"Most keyboards not made by Apple have no fn key; choose a right-hand key instead. Pressing another key while holding it cancels, so shortcuts still work."
										}>
										{isLinux ?
											<PickedKey
												name={status.key}
												isDown={keyDown}
												onChange={() => dictation.changeKey(false)}
											/>
										:	<Select
												label="Key to hold"
												value={keyInUse}
												onChange={(value) =>
													patch({ dictationKey: value as DictationKey })
												}>
												{keyChoices.map((key) => (
													<option key={key.value} value={key.value}>
														{key.label}
													</option>
												))}
											</Select>
										}
									</SettingRow>
								:	null}
								{status?.supported ?
									<SettingRow
										title="Second key"
										hint="Another key that does the same, for a keyboard where the first is out of reach or missing.">
										{isLinux ?
											<PickedKey
												name={status.secondKey}
												onChange={() => dictation.changeKey(true)}
												onRemove={dictation.removeSecondKey}
											/>
										:	<Select
												label="Second key"
												value={settings.dictationKey2 ?? "none"}
												onChange={(value) =>
													patch({ dictationKey2: value as DictationKey | "none" })
												}>
												<option value="none">None</option>
												{keyChoices.filter((key) => key.value !== keyInUse).map((key) => (
													<option key={key.value} value={key.value}>
														{key.label}
													</option>
												))}
											</Select>
										}
									</SettingRow>
								:	null}
								{isLinux && (status?.key === "fn" || status?.secondKey === "fn") ? <ScreenshotKey /> : null}
							</Group>
							:	null}
							{status?.fnKeyConflict && settings.dictationEnabled ?
								<Group>
									<SettingRow
										title="macOS also uses fn"
										hint="Each press may open the emoji picker or Apple's dictation as well. In Keyboard settings, set “Press 🌐 key to” to “Do Nothing”, or choose another key above.">
										<button
											type="button"
											className="btn btn-ghost"
											onClick={dictation.openKeyboardSettings}>
											Open Keyboard settings
										</button>
									</SettingRow>
								</Group>
							:	null}
							{status?.supported ?
								<Group title="Access this needs">
									<ul className="access-list">
										<Access granted={status.microphone} label="Microphone: hears you" />
										{/* Windows asks for the microphone alone. */}
										{isWindows ? null : (
											<>
												<Access
													granted={status.inputMonitoring}
													label={isLinux ? "Keyboard: sees the key" : "Input Monitoring: sees the key"}
												/>
												<Access
													granted={status.accessibility}
													label={isLinux ? "Typing: types the text" : "Accessibility: types the text"}
												/>
											</>
										)}
									</ul>
									<div className="setting-actions">
										{missingAccess ?
											<>
												<button type="button" className="btn btn-primary" onClick={dictation.requestAccess}>
													{isWindows ? "Open Microphone settings" : "Allow access"}
												</button>
												{isLinux || isWindows ? null : (
													<button type="button" className="btn btn-ghost" onClick={dictation.openPrivacySettings}>
														Open Privacy settings
													</button>
												)}
											</>
										:	null}
									</div>
									<p className="setting-note">
										{isLinux ?
											"Your desktop asks once, in its own dialogs, and remembers. Dictation starts by itself after that. Escape while recording, and dictating into a terminal, need the Bar on GNOME."
										: isWindows ?
											"Windows lets no app type into one that runs as administrator: there the text stays on the clipboard, for you to paste."
										:	"Dictation starts by itself once access is allowed. If another dictation app uses the same key, quit it or choose another key."}
									</p>
									{status.problem ?
										<p className="setting-problem">{status.problem}</p>
									:	null}
								</Group>
							:	null}
						</>
					: section === "speech" ?
						<>
							<Group title="Engine">
								<SettingRow title="Runtime" hint="Where speech is turned into text.">
									<Select
										label="Runtime"
										value={settings.profileId}
										onChange={(profileId) => patch({ profileId })}>
										{props.profiles.map((profile) => (
											<option key={profile.id} value={profile.id}>
												{profile.title}
											</option>
										))}
									</Select>
								</SettingRow>
								<SettingRow title="Model" hint="Bigger models are more accurate and slower.">
									<Select
										label="Model"
										value={(settings.customModel ?? "").trim()}
										onChange={(customModel) => patch({ customModel })}>
										<option value="">
											Default ({props.activeProfileModel ?? "small"})
										</option>
										{/* One chosen on the Models page may not be in the short list. */}
										{[...new Set([...props.modelOptions, (settings.customModel ?? "").trim()])]
											.filter(Boolean)
											.map((model) => (
												<option key={model} value={model}>
													{model}
												</option>
											))}
									</Select>
								</SettingRow>
							</Group>
							<Group title="Output">
								<SettingRow
									title="Task"
									hint={
										isTranslating ?
											"Auto keeps Whisper's own output, which is English. Other targets add a second pass with a local model, downloaded once."
										:	"Keeps the language you speak."
									}>
									<Select
										label="Task"
										value={settings.task}
										onChange={(task) => patch({ task: task as AppSettings["task"] })}>
										<option value="transcribe">Transcribe</option>
										<option value="translate">Translate to English</option>
									</Select>
								</SettingRow>
								{isTranslating ?
									<SettingRow title="Translate into">
										<Select
											label="Translate into"
											value={settings.translateTargetLanguage}
											onChange={(translateTargetLanguage) =>
												patch({ translateTargetLanguage })
											}>
											<option value="auto">Auto (English)</option>
											{props.languages
												.filter((language) => language.value !== "auto")
												.map((language) => (
													<option key={language.value} value={language.value}>
														{language.label}
													</option>
												))}
										</Select>
									</SettingRow>
								:	null}
								{isTranslating && needsTranslationModel ?
									<SettingRow
										title="Translation model"
										hint="Downloaded once, on first use.">
										<Select
											label="Translation model"
											value={settings.translationModelSize}
											onChange={(size) =>
												patch({
													translationModelSize:
														size as AppSettings["translationModelSize"],
												})
											}>
											<option value="small">Small, 2.5 GB, faster</option>
											<option value="large">Large, 5.5 GB, more accurate</option>
										</Select>
									</SettingRow>
								:	null}
							</Group>
							<Group title="Advanced">
								<SettingRow
									title="Search width"
									hint="How many alternatives are tried. Higher is slower.">
									<input
										className="field setting-number"
										type="number"
										min={1}
										max={10}
										aria-label="Search width"
										value={settings.beamSize}
										onChange={(event) =>
											patch({
												beamSize: Math.min(10, Math.max(1, Number(event.target.value) || 1)),
											})
										}
									/>
								</SettingRow>
								<SettingRow
									title="Engine path"
									hint="Only needed when whisper-cli is somewhere unusual.">
									<input
										className="field code setting-wide"
										aria-label="Engine path"
										value={settings.manualEnginePath ?? ""}
										onChange={(event) => patch({ manualEnginePath: event.target.value })}
									/>
								</SettingRow>
							</Group>
						</>
					: section === "dictation" ?
						<>
							<Group>
								<SettingRow
									title="Dictate in any app"
									hint={
										status === null ? "Checking…"
										: status.supported ?
											status.key ?
												<>
													Hold <KeyChip>{status.key}</KeyChip> in a text field, speak, and
													let go.
												</>
											:	"Press Allow access in General to choose the key to hold."
										:	"Not available on this system yet."
									}>
									<Switch
										label="Dictate in any app"
										checked={settings.dictationEnabled}
										disabled={status === null || !status.supported}
										onChange={(dictationEnabled) => patch({ dictationEnabled })}
									/>
								</SettingRow>
								{status?.supported ?
									<SettingRow
										title="Show the Bar at all times"
										hint="A thin line at the bottom of the screen. Point at it to dictate with a click or paste your last dictation.">
										<Switch
											label="Show the Bar at all times"
											checked={settings.showBarAlways}
											onChange={(showBarAlways) => patch({ showBarAlways })}
										/>
									</SettingRow>
								:	null}
								{status?.supported && isLinux ?
									<SettingRow
										title="Bar on GNOME"
										hint={
											barExtension.error ? barExtension.error
											: barExtension.status?.attached ?
												barExtension.status.current ?
													"Showing at the bottom of the screen."
												:	"Showing. A newer version is available: update it, then log out and back in once."
											: barExtension.status?.installed ?
												barExtension.status.current ?
													"Installed. Log out and back in once, so GNOME loads it."
												:	"An older version is installed. Update it, then log out and back in once."
											:	"GNOME lets no app keep a window above the others, so a small GNOME Shell extension draws the Bar. Install it, then log out and back in once."
										}>
										{barExtension.status?.current ? null : (
											<button type="button" className="btn btn-primary" onClick={barExtension.install}>
												{barExtension.status?.installed ? "Update" : "Install"}
											</button>
										)}
									</SettingRow>
								:	null}
								{status?.supported ?
									<SettingRow
										title="Punctuate with the local model"
										hint="Commas, question marks, exclamation marks and quotation marks in every tone, Exact and Light included; only punctuation and capitals change, never words. You can also say “comma”, “question mark”, “open quote” and “close quote”. Keeps the rewrite model from Tone loaded, about 1.3 GB of memory.">
										<Switch
											label="Punctuate with the local model"
											checked={settings.smartPunctuation}
											onChange={(smartPunctuation) => patch({ smartPunctuation })}
										/>
									</SettingRow>
								:	null}
							</Group>
						</>
					: section === "system" ?
						<>
						<Group>
							<SettingRow
								title={isMac ? "This Mac" : "This computer"}
								hint={`${systemName}${version ? ` · Loudio ${version}` : ""}. The settings below are the ones that apply to ${systemName}.`}
							/>
						</Group>
						<Group title="Start and stay running">
							<OpenAtLoginSwitch trayName={trayName} hasDictation={hasDictation} />
							<SettingRow
								title="Keep running when the window is closed"
								hint={`Loudio stays in the ${trayName}, so ${hasDictation ? "dictation and notes" : "notes"} keep working. Quit from its icon there or with ${quitKeys}.`}>
								<Switch
									label="Keep running when the window is closed"
									checked={settings.keepRunning}
									onChange={(keepRunning) => patch({ keepRunning })}
								/>
							</SettingRow>
							{isMac ?
								<SettingRow
									title="Show Loudio in the Dock"
									hint="Off: Loudio lives only in the menu bar. Open the window from its icon there.">
									<Switch
										label="Show Loudio in the Dock"
										checked={settings.showInDock}
										onChange={(showInDock) => patch({ showInDock })}
									/>
								</SettingRow>
							:	null}
						</Group>
						<Group title="Updates">
							<SettingRow
								title="Automatic updates"
								hint={
									updates.supported ?
										"Checks daily, downloads in the background, and installs only when you ask."
									:	"Updates for this install come from where you installed it."
								}>
								<Switch
									label="Automatic updates"
									checked={updates.enabled}
									disabled={!updates.supported}
									onChange={updates.setEnabled}
								/>
							</SettingRow>
						</Group>
						<Group title="Tools">
							<SettingRow
								title="System readiness"
								hint="Check the tools Loudio needs, and install what is missing.">
								<button type="button" className="btn btn-ghost" onClick={props.onOpenReadiness}>
									Open
								</button>
							</SettingRow>
							<SettingRow
								title="Diagnostic logs"
								hint="Show the folder with Loudio's log files, for when something goes wrong.">
								<button
									type="button"
									className="btn btn-ghost"
									onClick={() => void revealDiagnosticsLogs()}>
									Open
								</button>
							</SettingRow>
						</Group>
						</>
					: section === "privacy" ?
						<Group
							title="Privacy"
							info="Everything stays on this computer. Speech is turned into text here. There is no account, nothing is uploaded, and nothing about your use is collected. The only network use is downloading models and checking for updates.">
							{hasDictation ?
								<>
									<SettingRow
										title="Learn from my corrections"
										hint="When you fix a misheard word right after dictating, Loudio reads that one text field for a short while and adds the fix to your Dictionary. Password fields are never read, and nothing but the word pair is kept.">
										<Switch
											label="Learn from my corrections"
											checked={settings.learnFromCorrections}
											onChange={(learnFromCorrections) => patch({ learnFromCorrections })}
										/>
									</SettingRow>
									<SettingRow
										title="Keep dictation history"
										hint="The text of each dictation is saved in History on this computer. Audio is never kept. Delete entries there at any time.">
										<Switch
											label="Keep dictation history"
											checked={settings.keepHistory}
											onChange={(keepHistory) => patch({ keepHistory })}
										/>
									</SettingRow>
									<SettingRow
										title="Keep examples for training"
										hint="To teach a model how you want text written, what you dictate is kept beside what Loudio wrote. Text only, on this computer, never from notes or files. Nothing leaves unless you export it.">
										<Switch
											label="Keep examples for training"
											checked={settings.keepExamples}
											onChange={(keepExamples) => patch({ keepExamples })}
										/>
									</SettingRow>
									<SettingRow
										title="Training examples"
										hint="Fix, approve, export or delete the examples kept so far. Switching them off does not delete them.">
										<button type="button" className="btn btn-ghost" onClick={props.onOpenExamples}>
											Review
										</button>
									</SettingRow>
								</>
							:	<SettingRow
									title="What is kept"
									hint="The text of your notes and of files you transcribe is saved on this computer. Delete it in Notes or History at any time."
								/>
							}
						</Group>
					:	<AboutLoudio version={version} hasDictation={hasDictation} />
					}
				</div>
			</div>
		</>
	);
}
