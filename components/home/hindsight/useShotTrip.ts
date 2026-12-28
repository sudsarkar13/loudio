"use client";

import { useCallback, useEffect, useRef, useState } from "react";

import { SHOT_PAGES, type ShotPage, type Taken } from "@/components/home/hindsight/shotPages";
import { takeWindowShot } from "@/lib/window-shot";

/** So that the page has moved in and read what it shows. */
const AFTER_MS = 900;

/**
 * Opens a page of Loudio for a moment, takes a picture of it, and comes back.
 * `open` shows the page and gives what leads back; that gives false if the person
 * went elsewhere meanwhile.
 */
export function useShotTrip(open: (at: ShotPage["at"]) => () => boolean) {
	const [taken, setTaken] = useState<Taken | null>(null);
	const isAway = useRef<boolean>(false);
	const opening = useRef(open);
	useEffect(() => {
		opening.current = open;
	});

	const take = useCallback(async (id: string, page: string): Promise<void> => {
		const at = SHOT_PAGES.find(({ label }) => label === page)?.at;
		if (!at || isAway.current) return;
		isAway.current = true;
		const back = opening.current(at);
		let result: Taken;
		try {
			await new Promise((done) => window.setTimeout(done, AFTER_MS));
			result = { id, page, picture: await takeWindowShot() };
		} catch (failure) {
			result = { id, page, problem: failure instanceof Error ? failure.message : String(failure) };
		}
		isAway.current = false;
		// Elsewhere: the picture may be of that page, so it is not used.
		if (back()) setTaken(result);
	}, []);

	const forget = useCallback(() => setTaken(null), []);
	return { taken, take, forget };
}
