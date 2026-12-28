"use client";

import { useEffect, useSyncExternalStore } from "react";

import { getAdminMode, turnAdminMode } from "@/lib/tauri";
import type { AdminMode } from "@/lib/tauri/types";

interface Shown {
	/** Null until it is known. */
	mode: AdminMode | null;
	/** The system's password window is open, or the helper is being taken away. */
	isBusy: boolean;
	problem: string | null;
}

const UNKNOWN: Shown = { mode: null, isBusy: false, problem: null };

// One for the whole window: the card on Home and the switch in Settings can both be there.
let shown = UNKNOWN;
let wanted: boolean | null = null;
const listeners = new Set<() => void>();

function change(part: Partial<Shown>) {
	shown = { ...shown, ...part };
	listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
	listeners.add(listener);
	return () => void listeners.delete(listener);
}

async function refresh() {
	const mode = await getAdminMode().catch(() => null);
	// A turn under way says itself how it ended.
	if (shown.isBusy) return;
	// What went wrong may have been put right in the system's settings since.
	change({ mode, problem: mode?.isOn === wanted ? null : shown.problem });
}

async function turn(on: boolean) {
	if (shown.isBusy) return;
	wanted = on;
	change({ isBusy: true, problem: null });
	const problem = await turnAdminMode(on).then(() => null, String);
	const mode = await getAdminMode().catch(() => null);
	change({ mode, isBusy: false, problem });
}

/** Whether Loudio may do admin work without the password, read again when the person comes back. */
export function useAdminMode() {
	const now = useSyncExternalStore(
		subscribe,
		() => shown,
		() => UNKNOWN,
	);
	useEffect(() => {
		const onFocus = () => void refresh();
		onFocus();
		window.addEventListener("focus", onFocus);
		return () => window.removeEventListener("focus", onFocus);
	}, []);
	return { ...now, turn };
}
