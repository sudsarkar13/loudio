"use client";

import { useLayoutEffect, useRef, useState } from "react";
import { Pencil } from "lucide-react";

import { editNoteLine } from "@/lib/tauri";
import type { DictationStatus, LineFix, Note, NoteSegment } from "@/lib/tauri/types";

interface TranscriptLineProps {
	noteId: string;
	index: number;
	segment: NoteSegment;
	speaker: string;
	speakerClass: string;
	time: string;
	/** Only a finished note can be corrected. */
	canEdit: boolean;
	dictation: DictationStatus | null;
	onEdited: (note: Note, fixes: LineFix[]) => void;
}

function voiceHint(dictation: DictationStatus | null): string {
	if (!dictation?.supported || !dictation.running) return "Enter saves.";
	return `Hold ${dictation.key} to speak where the cursor is. Select words to say them again, or to say what to change. Enter saves.`;
}

/** One line of a transcript, corrected in place by typing or by voice. */
export function TranscriptLine({
	noteId,
	index,
	segment,
	speaker,
	speakerClass,
	time,
	canEdit,
	dictation,
	onEdited,
}: TranscriptLineProps) {
	const [draft, setDraft] = useState<string | null>(null);
	const [isSaving, setIsSaving] = useState<boolean>(false);
	const [problem, setProblem] = useState<string>("");
	const field = useRef<HTMLTextAreaElement>(null);
	const isEditing = draft !== null;

	// As tall as its text, however it got there.
	useLayoutEffect(() => {
		const element = field.current;
		if (!element) return;
		element.style.height = "auto";
		element.style.height = `${element.scrollHeight}px`;
	}, [draft]);

	useLayoutEffect(() => {
		const element = field.current;
		if (!isEditing || !element) return;
		element.focus();
		element.setSelectionRange(element.value.length, element.value.length);
	}, [isEditing]);

	const start = () => {
		if (canEdit) setDraft(segment.text);
	};
	const close = () => {
		setDraft(null);
		setProblem("");
	};
	const save = async () => {
		if (draft === null || isSaving) return;
		if (draft.trim() === segment.text) return close();
		setIsSaving(true);
		try {
			const { note, fixes } = await editNoteLine(noteId, index, segment.text, draft);
			close();
			onEdited(note, fixes);
		} catch (failure) {
			setProblem(String(failure));
		} finally {
			setIsSaving(false);
		}
	};

	return (
		<li className="list-row">
			<span className={`notes-speaker ${speakerClass}`}>{speaker}</span>
			<span className="notes-time muted">{time}</span>
			{isEditing ?
				<div className="notes-text notes-line-edit">
					<textarea
						ref={field}
						className="field"
						aria-label={`What ${speaker} said at ${time}`}
						rows={1}
						value={draft}
						onChange={(event) => setDraft(event.target.value)}
						onKeyDown={(event) => {
							if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
								event.preventDefault();
								void save();
							}
							// Escape also cancels a dictation, so it never throws a change away.
							if (event.key === "Escape" && draft === segment.text) close();
						}}
					/>
					{problem ? <p className="app-status app-status-error">{problem}</p> : null}
					<div className="notes-line-tools">
						<span className="muted">{voiceHint(dictation)}</span>
						<button type="button" className="btn btn-ghost" onClick={close}>
							Cancel
						</button>
						<button
							type="button"
							className="btn btn-primary"
							disabled={isSaving}
							onClick={() => void save()}>
							{draft.trim() === "" ? "Remove line" : "Save"}
						</button>
					</div>
				</div>
			:	<>
					<span className="notes-text" onDoubleClick={start}>
						{segment.text}
					</span>
					{canEdit ?
						<button
							type="button"
							className="icon-btn notes-line-pencil"
							aria-label={`Correct what ${speaker} said at ${time}`}
							title={segment.heard ? `Corrected. Loudio wrote: ${segment.heard}` : "Correct this line"}
							onClick={start}>
							<Pencil size={14} aria-hidden="true" />
						</button>
					:	null}
				</>
			}
		</li>
	);
}
