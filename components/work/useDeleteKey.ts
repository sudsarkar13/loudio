"use client";

import { useEffect, useRef } from "react";

import { useIsCovered } from "@/components/home/useCover";

/** Whether the key has text to delete where the cursor is. */
function isEditing(): boolean {
	const at = document.activeElement;
	if (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement) return at.value !== "";
	return at instanceof HTMLElement && at.isContentEditable && at.textContent !== "";
}

/** Delete (⌫ on a Mac), pressed with the pointer on a chat or task: its id,
 *  from the `data-chat` of its row. */
export function useDeleteKey(onAsk: (id: string) => void): void {
	const latest = useRef(onAsk);
	useEffect(() => {
		latest.current = onAsk;
	});
	const isCovered = useIsCovered();
	useEffect(() => {
		if (isCovered) return;
		const onKey = (event: KeyboardEvent) => {
			if (event.key !== "Delete" && event.key !== "Backspace") return;
			if (event.repeat || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || isEditing()) return;
			const id = document.querySelector<HTMLElement>("[data-chat]:hover")?.dataset.chat;
			if (!id) return;
			event.preventDefault();
			latest.current(id);
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [isCovered]);
}
