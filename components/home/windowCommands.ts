"use client";

import { useEffect, useRef } from "react";

import type { AppCommand } from "@/lib/app-menu";

const EVENT = "loudio:command";

/** Hands a menu command to the part of the window that knows what to do. */
export function sendCommand(command: AppCommand): void {
	window.dispatchEvent(new CustomEvent<AppCommand>(EVENT, { detail: command }));
}

/** Does something when one of these is chosen, from a menu or by its keys. */
export function useCommand(doing: (command: AppCommand) => void): void {
	const latest = useRef(doing);
	useEffect(() => {
		latest.current = doing;
	});
	useEffect(() => {
		const onCommand = (event: Event) => latest.current((event as CustomEvent<AppCommand>).detail);
		window.addEventListener(EVENT, onCommand);
		return () => window.removeEventListener(EVENT, onCommand);
	}, []);
}
