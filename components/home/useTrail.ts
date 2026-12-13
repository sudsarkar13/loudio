"use client";

import { useCallback, useState } from "react";

const MOST = 100;

/** Where the person was, for the back and forward buttons. */
export function useTrail<Place>(start: Place) {
	const [trail, setTrail] = useState<{ places: Place[]; at: number }>({ places: [start], at: 0 });

	const go = useCallback((place: Place): void => {
		setTrail(({ places, at }) => {
			if (JSON.stringify(places[at]) === JSON.stringify(place)) return { places, at };
			const kept = [...places.slice(0, at + 1), place].slice(-MOST);
			return { places: kept, at: kept.length - 1 };
		});
	}, []);
	/** Takes the place of the one shown: a new chat once it has an id. */
	const replace = useCallback((place: Place): void => {
		setTrail(({ places, at }) => ({ places: places.map((one, index) => (index === at ? place : one)), at }));
	}, []);
	const back = useCallback(() => setTrail((now) => ({ ...now, at: Math.max(0, now.at - 1) })), []);
	const forward = useCallback(
		() => setTrail((now) => ({ ...now, at: Math.min(now.places.length - 1, now.at + 1) })),
		[],
	);

	return {
		place: trail.places[trail.at],
		go,
		replace,
		back,
		forward,
		canGoBack: trail.at > 0,
		canGoForward: trail.at < trail.places.length - 1,
	};
}
