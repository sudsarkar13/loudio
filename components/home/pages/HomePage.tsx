import { AdminModeCard } from "@/components/home/AdminModeCard";
import { ComputerWarnings } from "@/components/home/ComputerWarnings";
import { EmptyState, KeyChip, PageHeader } from "@/components/home/parts";
import type { PageId } from "@/components/home/nav";
import type { SettingsSection } from "@/components/home/pages/SettingsPage";
import { HistoryEntryRow } from "@/components/home/pages/HistoryPage";
import type { UseHistoryResult } from "@/components/home/useHistory";
import { isLinuxDesktop } from "@/lib/tauri";
import type { DictationStatus } from "@/lib/tauri/types";
import type { AppSettings } from "@/lib/types";

interface HomePageProps {
	settings: AppSettings;
	dictation: DictationStatus | null;
	history: UseHistoryResult;
	onNavigate: (page: PageId) => void;
	onOpenSettings: (section: SettingsSection) => void;
	/** Has the system ask for what dictation may still not do. */
	onAllowAccess: () => void;
	/** macOS: where it is set what its own fn key does. */
	onOpenKeyboardSettings: () => void;
	/** Starts a chat with this message and opens it. */
	onOpenChat: (text: string) => Promise<void>;
}

const RECENT_COUNT = 6;

function DictationCard({
	settings,
	dictation,
	onOpenSettings,
	onAllowAccess,
	onOpenKeyboardSettings,
}: Omit<HomePageProps, "history" | "onNavigate" | "onOpenChat">) {
	if (dictation === null) return null;

	if (!dictation.supported) {
		return (
			<section className="hero-card">
				<h2>Dictate anywhere</h2>
				<p>
					Typing into other apps with a held key is not available on this
					system yet. You can still transcribe audio files in History.
				</p>
			</section>
		);
	}

	// On, as after the setup, but not allowed yet to hear or to type.
	const needsAccess =
		settings.dictationEnabled &&
		!(dictation.microphone && dictation.inputMonitoring && dictation.accessibility);
	if (needsAccess) {
		return (
			<section className="hero-card">
				<h2>One thing left</h2>
				<p>
					Dictation is on, but Loudio may not hear you and type for you yet.
					{isLinuxDesktop() ?
						" Press the button. Your desktop first asks for the key to hold, then whether Loudio may type. GNOME calls that Remote Desktop: switch on “Allow Remote Interaction” and press Share."
					:	" Press the button, say yes to what your computer asks, and switch Loudio on where it opens a list. Loudio may start again by itself."}
				</p>
				{isLinuxDesktop() && dictation.problem ?
					<p className="setting-problem">{dictation.problem}</p>
				:	null}
				<button type="button" className="btn btn-primary" onClick={onAllowAccess}>
					Allow access
				</button>
			</section>
		);
	}

	if (settings.dictationEnabled && dictation.running) {
		return (
			<section className="hero-card">
				<h2>Dictate anywhere</h2>
				<p>
					Hold <KeyChip>{dictation.key}</KeyChip> in any text field, speak, and
					let go. Press it twice quickly to keep recording hands-free.
				</p>
				{dictation.fnKeyConflict ?
					<>
						<p>
							macOS uses fn too, and may open the emoji picker. Set “Press 🌐 key
							to” to “Do Nothing” in its Keyboard settings.
						</p>
						<button type="button" className="btn btn-ghost" onClick={onOpenKeyboardSettings}>
							Open Keyboard settings
						</button>
					</>
				:	null}
			</section>
		);
	}

	return (
		<section className="hero-card">
			<h2>Dictate anywhere</h2>
			<p>
				Turn it on to speak into any app: hold a key, talk, let go, and the
				words appear where your cursor is. Everything stays on this computer.
			</p>
			<button
				type="button"
				className="btn btn-primary"
				onClick={() => onOpenSettings("dictation")}>
				Set up dictation
			</button>
		</section>
	);
}

export function HomePage({
	settings,
	dictation,
	history,
	onNavigate,
	onOpenSettings,
	onAllowAccess,
	onOpenKeyboardSettings,
	onOpenChat,
}: HomePageProps) {
	const recent = history.entries.slice(0, RECENT_COUNT);

	return (
		<div className="app-page">
			<PageHeader title="Home" />

			<ComputerWarnings onOpenChat={onOpenChat} />

			<DictationCard
				settings={settings}
				dictation={dictation}
				onOpenSettings={onOpenSettings}
				onAllowAccess={onAllowAccess}
				onOpenKeyboardSettings={onOpenKeyboardSettings}
			/>

			<AdminModeCard />

			<section>
				<div className="section-heading">
					<h2>Recent</h2>
					<button
						type="button"
						className="btn btn-ghost"
						onClick={() => onNavigate("history")}>
						See all
					</button>
				</div>

				{history.isLoading && recent.length === 0 ?
					<EmptyState title="Loading…" />
				: recent.length === 0 ?
					<EmptyState title="Nothing yet">
						{dictation?.supported === false ?
							"Text from the files you transcribe shows up here."
						:	"What you dictate shows up here, as text."}
					</EmptyState>
				:	<ul className="list">
						{recent.map((entry) => (
							<HistoryEntryRow
								key={entry.id}
								entry={entry}
								onCopy={history.copy}
							/>
						))}
					</ul>
				}
			</section>
		</div>
	);
}
