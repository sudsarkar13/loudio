"use client";

import { useCallback, useEffect, useState } from "react";
import { ArrowLeft, Copy, Square, Trash2 } from "lucide-react";

import { EmptyState, IntroBanner, PageHeader } from "@/components/home/parts";
import type { UseNotesResult } from "@/components/home/useNotes";
import { copyToClipboard, deleteNote, getNote, renameNote, resummarizeNote } from "@/lib/tauri";
import type { Note } from "@/lib/tauri/types";

function clock(ms: number): string {
	const total = Math.max(0, Math.floor(ms / 1000));
	const hours = Math.floor(total / 3600);
	const minutes = Math.floor((total % 3600) / 60);
	const seconds = total % 60;
	const two = (n: number) => String(n).padStart(2, "0");
	return hours > 0 ? `${hours}:${two(minutes)}:${two(seconds)}` : `${minutes}:${two(seconds)}`;
}

function when(ms: number): string {
	return new Date(ms).toLocaleString(undefined, {
		day: "numeric",
		month: "short",
		hour: "2-digit",
		minute: "2-digit",
	});
}

const STATUS: Record<Note["status"], string> = {
	recording: "Recording",
	summarizing: "Writing notes",
	done: "Done",
};

/** The note as Markdown, for pasting elsewhere. */
function asMarkdown(note: Note): string {
	const lines = [`# ${note.title}`, "", when(note.createdAtMs), ""];
	if (note.summary) lines.push("## Summary", "", note.summary, "");
	if (note.decisions.length) lines.push("## Decisions", "", ...note.decisions.map((d) => `- ${d}`), "");
	if (note.actionItems.length) lines.push("## Action items", "", ...note.actionItems.map((a) => `- ${a}`), "");
	lines.push("## Transcript", "");
	for (const segment of note.segments) {
		lines.push(`**${segment.source === "you" ? "You" : "Others"}** (${clock(segment.startMs)}): ${segment.text}`);
	}
	return lines.join("\n");
}

function useTicker(active: boolean): number {
	const [now, setNow] = useState<number>(() => Date.now());
	useEffect(() => {
		if (!active) return;
		const timer = window.setInterval(() => setNow(Date.now()), 1000);
		return () => window.clearInterval(timer);
	}, [active]);
	return now;
}

export function NotesPage({ notes }: { notes: UseNotesResult }) {
	const [openId, setOpenId] = useState<string | null>(null);
	const now = useTicker(notes.recording !== null);

	const startAndOpen = async () => {
		const id = await notes.start();
		if (id) setOpenId(id);
	};

	if (openId) {
		return (
			<NoteView
				id={openId}
				notes={notes}
				onBack={() => setOpenId(null)}
			/>
		);
	}

	return (
		<div className="app-page">
			<PageHeader title="Notes">
				{notes.recording ?
					<button type="button" className="btn btn-danger" onClick={() => void notes.stop()}>
						<Square size={13} aria-hidden="true" /> Stop · {clock(now - notes.recording.startedMs)}
					</button>
				:	<button
						type="button"
						className="btn btn-primary"
						disabled={notes.isStarting}
						onClick={() => void startAndOpen()}>
						{notes.isStarting ? "Starting…" : "Take notes"}
					</button>
				}
			</PageHeader>

			<IntroBanner storageKey="loudio:ui:intro:notes:v1" title="Notes from your calls and meetings">
				Loudio writes down what you say and what the others on a call say, as it
				happens, and adds a title, summary, decisions and action items when you stop.
				Everything stays on this computer; only the text is kept.
			</IntroBanner>

			{notes.recording ?
				<p className="app-status notes-consent" role="status">
					<span className="notes-dot" aria-hidden="true" /> Taking notes. Let the people
					on the call know.
					<button type="button" className="link-btn" onClick={() => setOpenId(notes.recording!.noteId)}>
						Open
					</button>
				</p>
			:	null}
			{notes.error ?
				<p className="app-status app-status-error" role="alert">
					{notes.error}
				</p>
			:	null}

			{notes.notes.length === 0 ?
				<EmptyState title="No notes yet">
					Start taking notes before a call or meeting, and stop when it ends.
				</EmptyState>
			:	<ul className="list">
					{notes.notes.map((note) => (
						<li key={note.id} className="list-row notes-row">
							<button type="button" className="notes-row-open" onClick={() => setOpenId(note.id)}>
								<span className="history-entry-text">{note.title}</span>
								<span className="history-entry-meta muted">
									{when(note.createdAtMs)}
									{note.endedAtMs ? ` · ${clock(note.endedAtMs - note.createdAtMs)}` : ""}
									{` · ${note.words} words`}
								</span>
							</button>
							{note.status === "done" ? null : (
								<span className="chip">{STATUS[note.status]}</span>
							)}
						</li>
					))}
				</ul>
			}
		</div>
	);
}

function NoteView({ id, notes, onBack }: { id: string; notes: UseNotesResult; onBack: () => void }) {
	const [note, setNote] = useState<Note | null>(null);
	const [title, setTitle] = useState<string>("");
	const [confirmingDelete, setConfirmingDelete] = useState<boolean>(false);
	const [message, setMessage] = useState<string>("");
	const isLive = notes.recording?.noteId === id;
	const now = useTicker(isLive);

	const load = useCallback(async () => {
		try {
			const loaded = await getNote(id);
			setNote(loaded);
			setTitle((current) => (current === "" ? loaded.title : current));
		} catch {
			onBack();
		}
	}, [id, onBack]);

	useEffect(() => {
		void load();
	}, [load]);

	// Reload as pieces are transcribed and when the notes are written.
	useEffect(() => {
		if (notes.changedId?.id === id) void load();
	}, [notes.changedId, id, load]);

	// The title follows the written notes until the person edits it.
	useEffect(() => {
		if (note && note.status === "done") setTitle(note.title);
	}, [note?.status, note?.title]); // eslint-disable-line react-hooks/exhaustive-deps

	if (!note) return null;

	const saveTitle = async () => {
		const next = title.trim();
		if (!next || next === note.title) return;
		try {
			await renameNote(id, next);
		} catch (failure) {
			setMessage(String(failure));
		}
	};

	return (
		<div className="app-page">
			<div className="notes-view-head">
				<button type="button" className="icon-btn" aria-label="Back to notes" onClick={onBack}>
					<ArrowLeft size={16} />
				</button>
				<input
					className="notes-title"
					aria-label="Note title"
					value={title}
					onChange={(event) => setTitle(event.target.value)}
					onBlur={() => void saveTitle()}
					onKeyDown={(event) => {
						if (event.key === "Enter") (event.target as HTMLInputElement).blur();
					}}
				/>
				{isLive ?
					<button type="button" className="btn btn-danger" onClick={() => void notes.stop()}>
						<Square size={13} aria-hidden="true" /> Stop · {clock(now - note.createdAtMs)}
					</button>
				:	null}
			</div>
			<p className="page-note">
				{when(note.createdAtMs)}
				{note.endedAtMs ? ` · ${clock(note.endedAtMs - note.createdAtMs)}` : ""} ·{" "}
				{STATUS[note.status]}
			</p>

			{note.problem ? <p className="app-status app-status-error">{note.problem}</p> : null}
			{message ? <p className="app-status">{message}</p> : null}

			{note.status === "summarizing" ?
				<p className="app-status" role="status">
					Writing the summary, decisions and action items…
				</p>
			:	null}

			{note.summary ?
				<section className="setting-group">
					<h3>Summary</h3>
					<div className="setting-card notes-block">
						<p>{note.summary}</p>
					</div>
				</section>
			:	null}
			{note.decisions.length ?
				<section className="setting-group">
					<h3>Decisions</h3>
					<ul className="setting-card notes-block notes-points">
						{note.decisions.map((item) => (
							<li key={item}>{item}</li>
						))}
					</ul>
				</section>
			:	null}
			{note.actionItems.length ?
				<section className="setting-group">
					<h3>Action items</h3>
					<ul className="setting-card notes-block notes-points">
						{note.actionItems.map((item) => (
							<li key={item}>{item}</li>
						))}
					</ul>
				</section>
			:	null}

			<section className="setting-group">
				<h3>Transcript</h3>
				{note.segments.length === 0 ?
					<EmptyState title={isLive ? "Listening…" : "Nothing was said"}>
						{isLive ? "Lines appear here a few seconds after each pause." : null}
					</EmptyState>
				:	<ol className="list notes-transcript">
						{note.segments.map((segment, index) => (
							<li key={`${segment.startMs}-${index}`} className="list-row">
								<span className={`notes-speaker notes-speaker-${segment.source}`}>
									{segment.source === "you" ? "You" : "Others"}
								</span>
								<span className="notes-time muted">{clock(segment.startMs)}</span>
								<span className="notes-text">{segment.text}</span>
							</li>
						))}
					</ol>
				}
			</section>

			<div className="notes-actions">
				<button
					type="button"
					className="btn btn-ghost"
					onClick={() =>
						void copyToClipboard(asMarkdown(note)).then(() => setMessage("Copied as Markdown."))
					}>
					<Copy size={14} aria-hidden="true" /> Copy notes
				</button>
				{note.status === "done" && !note.summary && note.segments.length > 0 ?
					<button
						type="button"
						className="btn btn-ghost"
						onClick={() =>
							void resummarizeNote(id)
								.then(setNote)
								.catch((failure) => setMessage(String(failure)))
						}>
						Write the summary again
					</button>
				:	null}
				{confirmingDelete ?
					<>
						<button
							type="button"
							className="btn btn-danger"
							onClick={() => void deleteNote(id).then(onBack)}>
							Delete this note
						</button>
						<button type="button" className="btn btn-ghost" onClick={() => setConfirmingDelete(false)}>
							Keep
						</button>
					</>
				:	<button type="button" className="btn btn-ghost" onClick={() => setConfirmingDelete(true)}>
						<Trash2 size={14} aria-hidden="true" /> Delete
					</button>
				}
			</div>
		</div>
	);
}
