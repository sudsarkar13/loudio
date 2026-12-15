"use client";

import { useEffect, useRef, useState } from "react";

import { captureKeys, listenCapturedKey } from "@/lib/tauri";

/** Loudio keeps dictation waiting for 5 s each time it is told. */
const REMIND_MS = 2000;

/** These work the window itself, so they are never part of a shortcut. Shift with
 *  Tab goes back to the button before, and keeps the keys chosen. */
const OWN_KEYS = ["Enter", "NumpadEnter", "Tab"];

/** On GNOME a laptop's fn arrives under this name. */
const codeOf = (event: KeyboardEvent) => (event.code === "WakeUp" ? "Fn" : event.code);

/**
 * The keys pressed while this is shown: `codes` are those last held together,
 * `held` those down right now. Dictation waits meanwhile. Escape is `onEscape`.
 *
 * Windows hands the keys over from outside the page, so that Alt or the Windows
 * key opens no menu; macOS does so for fn, which pages are never told about.
 */
export function useKeyCapture(onEscape: () => void): { codes: string[]; held: string[] } {
	const [codes, setCodes] = useState<string[]>([]);
	const [held, setHeld] = useState<string[]>([]);
	const escape = useRef(onEscape);
	useEffect(() => {
		escape.current = onEscape;
	}, [onEscape]);

	useEffect(() => {
		let isOpen = true;
		let stop: (() => void) | undefined;
		let down: string[] = [];
		let chosen: string[] = [];
		let chosenBefore: string[] = [];
		const choose = (next: string[]) => {
			chosen = next;
			setCodes(next);
		};
		const hold = (next: string[]) => {
			down = next;
			setHeld(next);
		};
		const move = (code: string, isDown: boolean) => {
			if (!isDown) {
				// macOS tells of no other key coming up while Command is held.
				return hold(code.startsWith("Meta") ? [] : down.filter((other) => other !== code));
			}
			if (down.includes(code)) return;
			if (down.length === 0) chosenBefore = chosen;
			hold([...down, code]);
			choose(down);
		};

		// Behind another app, dictation must work there.
		const remind = () => {
			if (document.hasFocus()) void captureKeys(true).catch(() => undefined);
		};
		remind();
		const timer = window.setInterval(remind, REMIND_MS);
		void listenCapturedKey(move).then((unlisten) => {
			if (isOpen) stop = unlisten;
			else unlisten();
		});

		const onKey = (event: KeyboardEvent) => {
			const isDown = event.type === "keydown";
			if (OWN_KEYS.includes(event.code)) {
				const isGoingBack = down.length > 0 && down.every((code) => code.startsWith("Shift"));
				if (event.code === "Tab" && isDown && isGoingBack) choose(chosenBefore);
				return;
			}
			event.preventDefault();
			event.stopPropagation();
			if (event.code === "Escape") {
				if (isDown) escape.current();
			} else if (!event.repeat && event.code) {
				move(codeOf(event), isDown);
			}
		};
		const letGo = () => {
			hold([]);
			void captureKeys(false).catch(() => undefined);
		};
		window.addEventListener("keydown", onKey, true);
		window.addEventListener("keyup", onKey, true);
		window.addEventListener("blur", letGo);
		window.addEventListener("focus", remind);
		return () => {
			isOpen = false;
			stop?.();
			window.clearInterval(timer);
			window.removeEventListener("keydown", onKey, true);
			window.removeEventListener("keyup", onKey, true);
			window.removeEventListener("blur", letGo);
			window.removeEventListener("focus", remind);
			void captureKeys(false).catch(() => undefined);
		};
	}, []);

	return { codes, held };
}
