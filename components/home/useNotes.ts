"use client";

import { useCallback, useEffect, useState } from "react";

import {
	chooseRecording,
	getNotesRecording,
	importNote,
	listNotes,
	listenNotesChanged,
	listenNotesProblem,
	listenNotesRecording,
	startNotes,
	stopNotes,
} from "@/lib/tauri";
import type { NoteListing, NoteRecording } from "@/lib/tauri/types";

export interface UseNotesResult {
	notes: NoteListing[];
	recording: NoteRecording | null;
	isStarting: boolean;
	/** A chosen file is being read, before its note opens. */
	isImporting: boolean;
	error: string;
	/** Bumps whenever any note changes, so an open note can reload. */
	changedId: { id: string; at: number } | null;
	start: () => Promise<string | null>;
	stop: () => Promise<void>;
	/** Asks for a recording and makes a note from it; its id, or null. */
	importRecording: () => Promise<string | null>;
	refresh: () => Promise<void>;
}

/** The list of notes and whether one is being taken, kept current by events. */
export function useNotes(): UseNotesResult {
	const [notes, setNotes] = useState<NoteListing[]>([]);
	const [recording, setRecording] = useState<NoteRecording | null>(null);
	const [isStarting, setIsStarting] = useState<boolean>(false);
	const [isImporting, setIsImporting] = useState<boolean>(false);
	const [error, setError] = useState<string>("");
	const [changedId, setChangedId] = useState<{ id: string; at: number } | null>(null);

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setNotes(await listNotes());
			setRecording(await getNotesRecording());
		} catch (failure) {
			setError(String(failure));
		}
	}, []);

	useEffect(() => {
		void refresh();
		let disposed = false;
		const stops: Array<() => void> = [];
		const keep = (stop: () => void) => {
			if (disposed) stop();
			else stops.push(stop);
		};
		void listenNotesChanged((id) => {
			setChangedId({ id, at: Date.now() });
			void listNotes().then(setNotes).catch(() => undefined);
		}).then(keep);
		void listenNotesRecording((now) => {
			setRecording(now);
			// Started after all, so an earlier failure is over.
			if (now) setError("");
		}).then(keep);
		void listenNotesProblem(setError).then(keep);
		return () => {
			disposed = true;
			stops.forEach((stop) => stop());
		};
	}, [refresh]);

	const start = useCallback(async (): Promise<string | null> => {
		setIsStarting(true);
		setError("");
		try {
			const note = await startNotes();
			await refresh();
			return note.id;
		} catch (failure) {
			setError(String(failure));
			return null;
		} finally {
			setIsStarting(false);
		}
	}, [refresh]);

	const stop = useCallback(async (): Promise<void> => {
		await stopNotes();
		await refresh();
	}, [refresh]);

	const importRecording = useCallback(async (): Promise<string | null> => {
		setError("");
		try {
			const path = await chooseRecording();
			if (!path) return null;
			setIsImporting(true);
			const note = await importNote(path);
			await refresh();
			return note.id;
		} catch (failure) {
			setError(String(failure));
			return null;
		} finally {
			setIsImporting(false);
		}
	}, [refresh]);

	return {
		notes,
		recording,
		isStarting,
		isImporting,
		error,
		changedId,
		start,
		stop,
		importRecording,
		refresh,
	};
}
