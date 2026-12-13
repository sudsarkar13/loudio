"use client";

import { useEffect, useSyncExternalStore } from "react";

/** How many menus and dialogs are open over the window. The browser is drawn
 *  by the system above the whole page, so it steps aside for them. */
let covers = 0;
const listeners = new Set<() => void>();
const change = (by: number) => {
	covers += by;
	for (const tell of listeners) tell();
};

/** Says that something is open over the window, while this is shown. */
export function useCover(): void {
	useEffect(() => {
		change(1);
		return () => change(-1);
	}, []);
}

export function useIsCovered(): boolean {
	return useSyncExternalStore(
		(tell) => {
			listeners.add(tell);
			return () => listeners.delete(tell);
		},
		() => covers > 0,
		() => false,
	);
}
