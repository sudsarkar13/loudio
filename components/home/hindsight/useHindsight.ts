"use client";

import { useCallback, useEffect, useState } from "react";

import { deleteHindsightNote, lookAtHindsight, prepareHindsightIssue, tellHindsight } from "@/lib/tauri";
import type { HindsightLook } from "@/lib/tauri/types";

/** What Hindsight noted, and what the person tells or deletes. */
export function useHindsight(chatCount: number) {
	const [look, setLook] = useState<HindsightLook | null>(null);
	const [problem, setProblem] = useState<string>("");

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setLook(await lookAtHindsight());
			setProblem("");
		} catch (failure) {
			setProblem(`Could not read what Hindsight noted: ${String(failure)}`);
		}
	}, []);

	useEffect(() => {
		void refresh();
		const onFocus = () => void refresh();
		window.addEventListener("focus", onFocus);
		return () => window.removeEventListener("focus", onFocus);
	}, [refresh, chatCount]);

	const tell = useCallback(
		async (isWish: boolean, words: string, pictures: string[]): Promise<void> => {
			await tellHindsight(isWish, words, pictures);
			await refresh();
		},
		[refresh],
	);

	const remove = useCallback(
		async (id: string): Promise<void> => {
			try {
				await deleteHindsightNote(id);
				await refresh();
			} catch (failure) {
				await refresh();
				setProblem(String(failure));
			}
		},
		[refresh],
	);

	/** The issue of a note is there afterwards, unless there is a problem. */
	const prepare = useCallback(
		async (id: string): Promise<void> => {
			try {
				await prepareHindsightIssue(id);
				await refresh();
			} catch (failure) {
				setProblem(String(failure));
			}
		},
		[refresh],
	);

	return { look, problem, refresh, tell, prepare, remove };
}
