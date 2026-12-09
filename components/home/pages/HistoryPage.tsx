"use client";

import { useState } from "react";
import { Copy, FileAudio, Mic, Trash2 } from "lucide-react";

import { OlderRecordings } from "@/components/home/OlderRecordings";
import { EmptyState, PageHeader } from "@/components/home/parts";
import { SelectBox, SelectionTools, useSelection } from "@/components/home/Selection";
import type { UseHistoryResult } from "@/components/home/useHistory";
import type { SettingsSection } from "@/components/home/pages/SettingsPage";
import type { AppSettings, HistoryEntry } from "@/lib/types";

interface HistoryPageProps {
	history: UseHistoryResult;
	settings: AppSettings;
	isTauri: boolean;
	hasDictation: boolean;
	onOpenSettings: (section: SettingsSection) => void;
}

export function formatEntryTime(entry: HistoryEntry): string {
	return new Date(entry.createdAtMs).toLocaleString();
}

export function HistoryEntryRow({
	entry,
	onCopy,
	onDelete,
	select,
}: {
	entry: HistoryEntry;
	onCopy: () => void;
	onDelete?: () => void;
	/** While choosing rows to delete together. */
	select?: { checked: boolean; onToggle: () => void };
}) {
	const Icon = entry.source === "file" ? FileAudio : Mic;
	return (
		<li className="list-row history-entry">
			{select ?
				<SelectBox checked={select.checked} onChange={select.onToggle} thing="this entry" />
			:	<Icon size={15} aria-hidden="true" className="muted history-entry-icon" />}
			<span className="history-entry-body">
				<span className="history-entry-text">{entry.text}</span>
				<span className="history-entry-meta muted">
					{formatEntryTime(entry)}
					{entry.source === "file" && entry.fileName ? ` · ${entry.fileName}` : ""}
				</span>
			</span>
			<button type="button" className="icon-btn" aria-label="Copy text" onClick={onCopy}>
				<Copy size={15} />
			</button>
			{onDelete ?
				<button type="button" className="icon-btn" aria-label="Delete" onClick={onDelete}>
					<Trash2 size={15} />
				</button>
			:	null}
		</li>
	);
}

export function HistoryPage({
	history,
	settings,
	isTauri,
	hasDictation,
	onOpenSettings,
}: HistoryPageProps) {
	// Clearing everything cannot be undone, so it takes a second press.
	const [confirmingClear, setConfirmingClear] = useState<boolean>(false);
	const [recordingStatus, setRecordingStatus] = useState<string>("");
	const message = history.message || recordingStatus;
	const selection = useSelection(history.entries.map((entry) => entry.id));

	return (
		<div className="app-page">
			<PageHeader title="History">
				{history.canTranscribeFiles ?
					<button
						type="button"
						className="btn btn-primary"
						disabled={history.isTranscribing}
						onClick={() => void history.transcribeFile()}>
						{history.isTranscribing ? "Transcribing…" : "Transcribe a file"}
					</button>
				:	null}
			</PageHeader>

			{message ?
				<p className="page-note" role="status">
					{message}
				</p>
			:	null}

			{hasDictation && !settings.keepHistory ?
				<p className="page-note">
					New dictations are not being kept.{" "}
					<button type="button" className="link-btn" onClick={() => onOpenSettings("privacy")}>
						Change this in Settings
					</button>
				</p>
			:	null}

			{history.isLoading && history.entries.length === 0 ?
				<EmptyState title="Loading…" />
			: history.entries.length === 0 ?
				<EmptyState title="Nothing here yet">
					{hasDictation ? "What you dictate" : "Text from the files you transcribe"} shows up here
					{hasDictation ? ", as text" : ""}. Audio is never kept.
				</EmptyState>
			:	<>
					<div className="list-tools">
						<span className="list-count muted">
							{history.entries.length === 1 ? "1 entry" : `${history.entries.length} entries`}
						</span>
						{selection.selecting ?
							<SelectionTools
								selection={selection}
								noun={["entry", "entries"]}
								onDelete={async (ids) => {
									for (const id of ids) await history.remove(id);
								}}
							/>
						: confirmingClear ?
							<span className="history-confirm">
								<button
									type="button"
									className="btn btn-danger"
									onClick={() => {
										setConfirmingClear(false);
										void history.clearAll();
									}}>
									Delete all
								</button>
								<button
									type="button"
									className="btn btn-ghost"
									onClick={() => setConfirmingClear(false)}>
									Keep
								</button>
							</span>
						:	<span className="history-confirm">
								<button type="button" className="btn btn-ghost" onClick={selection.start}>
									Select
								</button>
								<button
									type="button"
									className="btn btn-ghost"
									onClick={() => setConfirmingClear(true)}>
									Clear all
								</button>
							</span>
						}
					</div>
					<ul className="list">
						{history.entries.map((entry) => (
							<HistoryEntryRow
								key={entry.id}
								entry={entry}
								onCopy={() => void history.copy(entry)}
								onDelete={selection.selecting ? undefined : () => void history.remove(entry.id)}
								select={
									selection.selecting ?
										{ checked: selection.selected.has(entry.id), onToggle: () => selection.toggle(entry.id) }
									:	undefined
								}
							/>
						))}
					</ul>
				</>
			}

			<OlderRecordings
				isTauri={isTauri}
				setStatus={setRecordingStatus}
				onTranscribe={(item) => void history.transcribeFile(item.absolutePath)}
			/>
		</div>
	);
}
