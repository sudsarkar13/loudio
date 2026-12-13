"use client";

import { useEffect } from "react";

import { reportOwnField } from "@/lib/tauri";
import type { OwnField } from "@/lib/tauri/types";

const TEXT_INPUTS = ["text", "search", "email", "url", "tel"];

function fieldInUse(): OwnField | null {
	const element = document.activeElement;
	const isText =
		element instanceof HTMLTextAreaElement ||
		(element instanceof HTMLInputElement && TEXT_INPUTS.includes(element.type));
	if (!document.hasFocus() || !isText || element.selectionStart === null) return null;
	const { value, selectionStart: start, selectionEnd } = element;
	const end = selectionEnd ?? start;
	return { before: value.slice(0, start), selected: value.slice(start, end), after: value.slice(end) };
}

/** Tells Loudio which text box is in use here, so that dictating and editing by
 *  voice work in its own window as they do in other apps. */
export function useOwnField(): void {
	useEffect(() => {
		let told = "null";
		const tell = () => {
			const field = fieldInUse();
			const now = JSON.stringify(field);
			if (now === told) return;
			told = now;
			reportOwnField(field);
		};
		// Where the focus goes is known only after it has left.
		const tellSoon = () => window.setTimeout(tell, 0);
		document.addEventListener("selectionchange", tell);
		document.addEventListener("input", tell);
		document.addEventListener("focusin", tell);
		document.addEventListener("focusout", tellSoon);
		window.addEventListener("focus", tell);
		window.addEventListener("blur", tell);
		return () => {
			document.removeEventListener("selectionchange", tell);
			document.removeEventListener("input", tell);
			document.removeEventListener("focusin", tell);
			document.removeEventListener("focusout", tellSoon);
			window.removeEventListener("focus", tell);
			window.removeEventListener("blur", tell);
			reportOwnField(null);
		};
	}, []);
}
