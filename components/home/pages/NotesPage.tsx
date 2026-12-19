"use client";

import { Fragment, useCallback, useEffect, useState } from "react";
import { ArrowLeft, Copy, Download, Square, Trash2, X } from "lucide-react";

import { EmptyState, IntroBanner, IntroInfo, PageHeader, Select, SettingRow } from "@/components/home/parts";
import { SelectBox, SelectionTools, SelectSpace, useSelection } from "@/components/home/Selection";
import { TranscriptLine } from "@/components/home/TranscriptLine";
import type { UseNotesResult } from "@/components/home/useNotes";
import { playInBothEars } from "@/components/home/playInBothEars";
import { useSpeakerLabels } from "@/components/home/useSpeakerLabels";
import {
	changeNoteWord,
	copyToClipboard,
	deleteNote,
	deleteNoteAudio,
	getNamesHelp,
	getNote,
	getAudioUrl,
	getNoteAudio,
	relabelNote,
	saveNoteAudio,
	renameNote,
	renameSpeaker,
	resummarizeNote,
} from "@/lib/tauri";
import type { DictationStatus, LineFix, NamesHelp, Note, NoteAudio, NoteSegment } from "@/lib/tauri/types";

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
	transcribing: "Transcribing",
	labelling: "Telling speakers apart",
	summarizing: "Writing notes",
	done: "Done",
};

/** "You", a speaker's name, "Speaker 2", or "Others" before speakers are told apart. */
function speakerLabel(note: Note, segment: NoteSegment): string {
	if (segment.source === "you") return "You";
	if (!segment.speaker) return note.imported ? "Speaker" : "Others";
	const name = note.speakerNames?.[segment.speaker - 1]?.trim();
	return name || `Speaker ${segment.speaker}`;
}

/** A colour for each voice: You, Others, then four for numbered speakers. */
function speakerClass(segment: NoteSegment): string {
	if (segment.source === "you") return "notes-speaker-you";
	if (!segment.speaker) return "notes-speaker-others";
	return `notes-speaker-s${((segment.speaker - 1) % 4) + 1}`;
}

/** The note as Markdown, for pasting elsewhere. */
function asMarkdown(note: Note): string {
	const lines = [`# ${note.title}`, "", when(note.createdAtMs), ""];
	if (note.summary) lines.push("## Summary", "", note.summary, "");
	if (note.decisions.length) lines.push("## Decisions", "", ...note.decisions.map((d) => `- ${d}`), "");
	if (note.actionItems.length) lines.push("## Action items", "", ...note.actionItems.map((a) => `- ${a}`), "");
	if (note.participants?.length) {
		lines.push(
			"## People",
			"",
			...note.participants.map(
				(person) =>
					`- ${person.name}${person.you ? " (you)" : ""}${
						person.spokeMs === null ? ""
						: person.spokeMs > 0 ? `: spoke for ${clock(person.spokeMs)}`
						: ": did not speak"
					}`,
			),
			"",
		);
	}
	lines.push("## Transcript", "");
	for (const segment of note.segments) {
		lines.push(`**${speakerLabel(note, segment)}** (${clock(segment.startMs)}): ${segment.text}`);
	}
	return lines.join("\n");
}

/** Someone first seen this long (ms) into the call joined late. */
const LATE_AFTER = 60_000;

/** How much of an imported recording is written down, from 0 to 100. */
function importedPercent(note: Note): number {
	const length = (note.endedAtMs ?? note.createdAtMs) - note.createdAtMs;
	const last = note.segments.at(-1);
	if (length <= 0 || !last) return 0;
	return Math.min(100, Math.round(((last.endMs ?? last.startMs) / length) * 100));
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

export function NotesPage({ notes, dictation }: { notes: UseNotesResult; dictation: DictationStatus | null }) {
	const [openId, setOpenId] = useState<string | null>(null);
	// The note being taken now is not chosen for deleting.
	const recordingId = notes.recording?.noteId ?? null;
	const selection = useSelection(notes.notes.map((note) => note.id).filter((id) => id !== recordingId));
	const [deleteProblem, setDeleteProblem] = useState<string>("");
	const now = useTicker(notes.recording !== null);

	const startAndOpen = async () => {
		const id = await notes.start();
		if (id) setOpenId(id);
	};

	const importAndOpen = async () => {
		const id = await notes.importRecording();
		if (id) setOpenId(id);
	};

	if (openId) {
		return (
			<NoteView
				id={openId}
				notes={notes}
				dictation={dictation}
				onBack={() => setOpenId(null)}
			/>
		);
	}

	return (
		<div className="app-page">
			<PageHeader title="Notes">
				<IntroInfo storageKey="loudio:ui:intro:notes:v2" label="About notes" />
				<button
					type="button"
					className="btn btn-ghost"
					disabled={notes.isImporting}
					onClick={() => void importAndOpen()}>
					{notes.isImporting ? "Reading the file…" : "Import a recording"}
				</button>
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

			<IntroBanner storageKey="loudio:ui:intro:notes:v2" title="Notes from your calls and meetings">
				Loudio writes down what you say and what the others on a call say, as it
				happens, and adds a title, summary, decisions and action items when you stop.
				Forgot to start it? Import an audio or video recording instead. Everything stays on
				this computer, and each meeting&rsquo;s recording is kept until you delete it.
			</IntroBanner>

			<SpeakerLabelsCard />

			{notes.recording ?
				<p className="app-status notes-consent" role="status">
					<span className="notes-dot" aria-hidden="true" /> Taking notes. Let the people
					on the call know.
					<button type="button" className="link-btn" onClick={() => setOpenId(notes.recording!.noteId)}>
						Open
					</button>
				</p>
			:	null}
			{notes.recording ? <NoNames /> : null}
			{notes.error ?
				<p className="app-status app-status-error" role="alert">
					{notes.error}
				</p>
			:	null}

			{notes.notes.length === 0 ?
				<EmptyState title="No notes yet">
					Start taking notes before a call or meeting, and stop when it ends, or import a
					recording you already have.
				</EmptyState>
			:	<>
				<div className="list-tools">
					<span className="list-count muted">
						{notes.notes.length === 1 ? "1 note" : `${notes.notes.length} notes`}
					</span>
					<SelectionTools
						selection={selection}
						noun={["note", "notes"]}
						onDelete={async (ids) => {
							setDeleteProblem("");
							let failed = 0;
							for (const id of ids) await deleteNote(id).catch(() => (failed += 1));
							if (failed > 0) {
								setDeleteProblem(failed === 1 ? "One note could not be deleted." : `${failed} notes could not be deleted.`);
							}
							await notes.refresh();
						}}
					/>
				</div>
				{deleteProblem ?
					<p className="app-status app-status-error" role="alert">
						{deleteProblem}
					</p>
				:	null}
				<ul className="list">
					{notes.notes.map((note) => (
						<li key={note.id} className="list-row notes-row">
							{!selection.selecting ? null
							: note.id === recordingId ?
								<SelectSpace />
							:	<SelectBox
									checked={selection.selected.has(note.id)}
									onChange={() => selection.toggle(note.id)}
									thing="this note"
								/>
							}
							<button
								type="button"
								className="notes-row-open"
								onClick={() => (selection.selecting ? selection.toggle(note.id) : setOpenId(note.id))}>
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
				</>
			}
		</div>
	);
}

function NoteView({
	id,
	notes,
	dictation,
	onBack,
}: {
	id: string;
	notes: UseNotesResult;
	dictation: DictationStatus | null;
	onBack: () => void;
}) {
	const [note, setNote] = useState<Note | null>(null);
	const [title, setTitle] = useState<string>("");
	const [confirmingDelete, setConfirmingDelete] = useState<boolean>(false);
	const [message, setMessage] = useState<string>("");
	const [fixes, setFixes] = useState<LineFix[]>([]);
	const [correctedLine, setCorrectedLine] = useState<number>(-1);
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

			{note.status === "transcribing" ?
				<p className="app-status" role="status">
					Transcribing the recording… {importedPercent(note)}%. You can leave this page;
					deleting the note stops it.
				</p>
			: note.status === "labelling" ?
				<p className="app-status" role="status">
					Telling the speakers apart…
				</p>
			: note.status === "summarizing" ?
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

			{note.status === "done" ? <NoteRecording id={id} note={note} /> : null}

			{isLive ? <NoNames /> : null}

			<People note={note} />

			<SpeakerNames note={note} onRenamed={() => void load()} />
			{note.status === "done" ? <SpeakerCount note={note} onLabelled={setNote} /> : null}

			<section className="setting-group">
				<h3>Transcript</h3>
				{note.segments.length === 0 ?
					<EmptyState
						title={
							isLive ? "Listening…"
							: note.status === "transcribing" ? "Transcribing…"
							: "Nothing was said"
						}>
						{isLive ? "Lines appear here a few seconds after each pause." : null}
					</EmptyState>
				:	<ol className="list notes-transcript">
						{note.segments.map((segment, index) => (
							<Fragment key={`${segment.startMs}-${index}`}>
								<TranscriptLine
									noteId={id}
									index={index}
									segment={segment}
									speaker={speakerLabel(note, segment)}
									speakerClass={speakerClass(segment)}
									time={clock(segment.startMs)}
									canEdit={note.status === "done"}
									dictation={dictation}
									onEdited={(edited, found) => {
										setNote(edited);
										setFixes(found);
										setCorrectedLine(index);
									}}
								/>
								{index === correctedLine ?
									<LessonsLearned
										fixes={fixes}
										onChangeAll={(fix) =>
											void changeNoteWord(id, fix.heard, fix.intended)
												.then((changed) => {
													setNote(changed);
													setFixes((all) =>
														all.map((one) => (one === fix ? { ...one, elsewhere: 0 } : one)),
													);
												})
												.catch((failure) => setMessage(String(failure)))
										}
										onClose={() => setFixes([])}
									/>
								:	null}
							</Fragment>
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
				{note.status === "done" && note.segments.length > 0 ?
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

/** The meeting's sound, kept until the person deletes it. */
function NoteRecording({ id, note }: { id: string; note: Note }) {
	const [audio, setAudio] = useState<NoteAudio | null>(null);
	const [src, setSrc] = useState<string>("");
	const [confirming, setConfirming] = useState<boolean>(false);
	const [problem, setProblem] = useState<string>("");
	const [saved, setSaved] = useState<string>("");
	const [saving, setSaving] = useState<"mixed" | "split" | null>(null);

	// Looked up again whenever the note changes: the file is written a few
	// seconds after the note is done.
	useEffect(() => {
		void getNoteAudio(id)
			.then(setAudio)
			.catch(() => setAudio(null));
	}, [id, note]);

	// By path, so that editing the note does not start the sound over.
	const path = audio?.path;
	useEffect(() => {
		if (!path) return;
		let disposed = false;
		let url = "";
		void getAudioUrl(path)
			.then((found) => {
				url = found;
				if (disposed) URL.revokeObjectURL(url);
				else setSrc(url);
			})
			.catch((failure) => setProblem(String(failure)));
		return () => {
			disposed = true;
			URL.revokeObjectURL(url);
		};
	}, [path]);

	if (!audio) return null;

	const save = async (split: boolean) => {
		setProblem("");
		setSaved("");
		setSaving(split ? "split" : "mixed");
		try {
			setSaved(await saveNoteAudio(id, split));
		} catch (failure) {
			setProblem(String(failure));
		} finally {
			setSaving(null);
		}
	};

	const remove = async () => {
		try {
			await deleteNoteAudio(id);
			setAudio(null);
		} catch (failure) {
			setProblem(String(failure));
		} finally {
			setConfirming(false);
		}
	};

	return (
		<section className="setting-group">
			<h3>Recording</h3>
			<div className="setting-card notes-block">
				<audio
					ref={playInBothEars}
					className="notes-audio"
					controls
					preload="metadata"
					src={src || undefined}
				/>
				<p className="muted">
					{audio.bytes < 1e6 ? "Under 1 MB" : `${Math.round(audio.bytes / 1e6)} MB`} · The
					transcript stays if you delete it.
				</p>
				{saved ? <p className="app-status" role="status">Saved in Downloads: {saved}</p> : null}
				{problem ? <p className="app-status app-status-error">{problem}</p> : null}
				<div className="notes-actions">
					<button
						type="button"
						className="btn btn-ghost"
						disabled={saving !== null}
						onClick={() => void save(false)}>
						<Download size={14} aria-hidden="true" /> {saving === "mixed" ? "Saving…" : "Save to Downloads"}
					</button>
					{note.imported ? null : (
						<button
							type="button"
							className="btn btn-ghost"
							disabled={saving !== null}
							title="Your voice on the left, the call on the right"
							onClick={() => void save(true)}>
							<Download size={14} aria-hidden="true" /> {saving === "split" ? "Saving…" : "Save split"}
						</button>
					)}
					{confirming ?
						<>
							<button type="button" className="btn btn-danger" onClick={() => void remove()}>
								Delete the recording
							</button>
							<button type="button" className="btn btn-ghost" onClick={() => setConfirming(false)}>
								Keep
							</button>
						</>
					:	<button type="button" className="btn btn-ghost" onClick={() => setConfirming(true)}>
							<Trash2 size={14} aria-hidden="true" /> Delete recording
						</button>
					}
				</div>
			</div>
		</section>
	);
}

/** Offers the speaker-labels download until it is on this computer. */
function SpeakerLabelsCard() {
	const { status, progress, isInstalling, install } = useSpeakerLabels();
	if (!status?.supported || status.installed) return null;
	const failed = progress?.done && progress.error;
	return (
		<section className="setting-group">
			<div className="setting-card">
				<SettingRow
					title="Tell speakers apart"
					hint={
						(isInstalling || failed) && progress ?
							progress.message
						:	"Label the others on a call Speaker 1, Speaker 2 and so on, and name them afterwards. Downloads 55 MB. Everything runs on this computer."
					}>
					<button
						type="button"
						className="btn btn-ghost"
						disabled={isInstalling}
						onClick={() => void install()}>
						{isInstalling ?
							progress?.percent != null ?
								`${progress.percent}%`
							:	"Downloading…"
						: failed ?
							"Try again"
						:	"Download"}
					</button>
				</SettingRow>
			</div>
		</section>
	);
}

/** What a correction taught Loudio, and the same mistake elsewhere in the note. */
function LessonsLearned({
	fixes,
	onChangeAll,
	onClose,
}: {
	fixes: LineFix[];
	onChangeAll: (fix: LineFix) => void;
	onClose: () => void;
}) {
	const shown = fixes.filter(
		(fix) => fix.status === "active" || fix.status === "learning" || fix.elsewhere > 0,
	);
	if (shown.length === 0) return null;
	return (
		<li className="list-row notes-lessons">
			<ul className="notes-people" aria-live="polite">
				{shown.map((fix) => (
					<li key={`${fix.heard} ${fix.intended}`}>
						<span>
							<strong>
								{fix.heard} → {fix.intended}
							</strong>{" "}
							<span className="muted">
								{fix.status === "active" ? "Learned, and in your Dictionary."
								: fix.status === "learning" ?
									"Noted in your Dictionary. Make the same fix once more and Loudio uses it."
								:	null}
							</span>
						</span>
						{fix.elsewhere > 0 ?
							<button type="button" className="btn btn-ghost" onClick={() => onChangeAll(fix)}>
								Change {fix.elsewhere} more in this note
							</button>
						:	null}
					</li>
				))}
			</ul>
			<button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
				<X size={14} aria-hidden="true" />
			</button>
		</li>
	);
}

const NAMES_HELP: Record<NamesHelp, string> = {
	setUp:
		"On a Google Meet call? To have people's names in the note, set up Names from Google Meet in Settings → General.",
	reload:
		"No names are coming from Google Meet. Reload the Meet tab and rejoin; the Loudio extension's icon should then show ON.",
};

/** Says so while a browser call is being noted without names. */
function NoNames() {
	const [help, setHelp] = useState<NamesHelp | null>(null);

	useEffect(() => {
		const look = () =>
			void getNamesHelp()
				.then(setHelp)
				.catch(() => setHelp(null));
		look();
		const timer = window.setInterval(look, 5000);
		return () => window.clearInterval(timer);
	}, []);

	return help ?
			<p className="app-status" role="status">
				{NAMES_HELP[help]}
			</p>
		:	null;
}

/** Who was on the call: those who spoke, longest first, then the silent ones. */
function People({ note }: { note: Note }) {
	const people = [...(note.participants ?? [])].sort((a, b) => (b.spokeMs ?? 0) - (a.spokeMs ?? 0));
	if (people.length === 0) return null;
	// Who said what is worked out when the call ends.
	const isOver = note.status === "summarizing" || note.status === "done";
	const knowsWhoSpoke = isOver && people.every((person) => person.spokeMs !== null);
	const spoke = people.filter((person) => (person.spokeMs ?? 0) > 0).length;
	return (
		<section className="setting-group">
			<h3>People</h3>
			<div className="setting-card notes-block">
				<p className="muted">
					{people.length} joined
					{knowsWhoSpoke ? ` · ${spoke} spoke · ${people.length - spoke} stayed silent` : ""}
				</p>
				<ul className="notes-people">
					{people.map((person) => (
						<li key={person.name}>
							<span>
								{person.name}
								{person.you ? " (you)" : ""}
							</span>
							<span className="muted">
								{person.joinedMs > LATE_AFTER ? `Joined at ${clock(person.joinedMs)}` : null}
								{person.joinedMs > LATE_AFTER && knowsWhoSpoke ? " · " : null}
								{!knowsWhoSpoke ? null
								: person.spokeMs ? `Spoke for ${clock(person.spokeMs)}`
								: "Did not speak"}
							</span>
						</li>
					))}
				</ul>
			</div>
		</section>
	);
}

const SPEAKER_COUNTS = Array.from({ length: 12 }, (_, index) => index + 1);

/** Labels the speakers again as the number of people the person says spoke.
 *  Needs the recording; not offered where the call itself said who spoke. */
function SpeakerCount({ note, onLabelled }: { note: Note; onLabelled: (note: Note) => void }) {
	const { status } = useSpeakerLabels();
	const found = new Set(note.segments.map((segment) => segment.speaker).filter(Boolean)).size;
	const [hasRecording, setHasRecording] = useState<boolean>(false);
	const [count, setCount] = useState<number>(Math.min(Math.max(found, 2), SPEAKER_COUNTS.length));
	const [isWorking, setIsWorking] = useState<boolean>(false);
	const [problem, setProblem] = useState<string>("");
	const isNamedByCall = note.participants?.some((person) => !person.you && person.spokeMs !== null);

	useEffect(() => {
		void getNoteAudio(note.id)
			.then((audio) => setHasRecording(audio !== null))
			.catch(() => setHasRecording(false));
	}, [note]);

	if (!status?.installed || !hasRecording || isNamedByCall) return null;
	if (!note.segments.some((segment) => segment.source === "others")) return null;

	const label = async () => {
		setIsWorking(true);
		setProblem("");
		try {
			onLabelled(await relabelNote(note.id, count));
		} catch (failure) {
			setProblem(String(failure));
		} finally {
			setIsWorking(false);
		}
	};

	return (
		<div className="setting-card">
			<SettingRow
				title={found === 1 ? "1 speaker found" : `${found} speakers found`}
				hint={
					problem ? problem
					: isWorking ? "Telling the speakers apart again. A long recording takes a few minutes…"
					: note.imported ?
						"Not right? Say how many people spoke, and the lines are labelled again from the recording."
					:	"Not right? Say how many people spoke, not counting you, and the lines are labelled again from the recording."
				}>
				<Select
					label="How many people spoke"
					value={String(count)}
					onChange={(chosen) => setCount(Number(chosen))}>
					{SPEAKER_COUNTS.map((number) => (
						<option key={number} value={String(number)}>
							{String(number)}
						</option>
					))}
				</Select>
				<button
					type="button"
					className="btn btn-ghost notes-label-again"
					disabled={isWorking}
					onClick={() => void label()}>
					Label again
				</button>
			</SettingRow>
		</div>
	);
}

/** Names for the numbered speakers in a note, saved when a field is left. */
function SpeakerNames({ note, onRenamed }: { note: Note; onRenamed: () => void }) {
	const numbers = [
		...new Set(note.segments.map((segment) => segment.speaker).filter((n): n is number => !!n)),
	].sort((a, b) => a - b);
	if (numbers.length === 0) return null;
	return (
		<section className="setting-group">
			<h3>Speakers</h3>
			<div className="setting-card notes-block notes-speaker-names">
				{numbers.map((number) => (
					// The name is in the key so the field shows a name changed elsewhere.
					<label key={`${number} ${note.speakerNames?.[number - 1] ?? ""}`} className="notes-speaker-name">
						<span className={`notes-speaker notes-speaker-s${((number - 1) % 4) + 1}`}>
							Speaker {number}
						</span>
						<input
							className="field"
							placeholder="Name"
							defaultValue={note.speakerNames?.[number - 1] ?? ""}
							maxLength={60}
							onBlur={(event) => {
								const name = event.target.value.trim();
								if (name === (note.speakerNames?.[number - 1] ?? "").trim()) return;
								void renameSpeaker(note.id, number, name).then(onRenamed);
							}}
							onKeyDown={(event) => {
								if (event.key === "Enter") (event.target as HTMLInputElement).blur();
							}}
						/>
					</label>
				))}
			</div>
		</section>
	);
}
