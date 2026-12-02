"use client";

import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

type BarState = "listening" | "working" | "done" | "error";

interface BarPayload {
	state: BarState;
	locked: boolean;
	message: string | null;
}

const BAR_COUNT = 9;

/** The level, 0 to 1, shaped so quiet speech still moves the bars. */
function shape(level: number): number {
	return Math.min(1, Math.sqrt(Math.max(0, level)) * 1.4);
}

/**
 * What dictation is doing, in a small window that never takes focus.
 *
 * Everything here is driven by events from the app; the window has no controls.
 */
export function BarOverlay() {
	const [payload, setPayload] = useState<BarPayload | null>(null);
	const [heights, setHeights] = useState<number[]>(() =>
		Array.from({ length: BAR_COUNT }, () => 0.12),
	);

	useEffect(() => {
		// The page background is a gradient; this window must be see-through.
		document.documentElement.style.background = "transparent";
		document.body.style.background = "transparent";

		const stops: Array<() => void> = [];
		let disposed = false;
		const keep = (stop: () => void) => {
			if (disposed) stop();
			else stops.push(stop);
		};

		void listen<BarPayload>("dictation://state", (event) => {
			setPayload(event.payload);
			if (event.payload.state !== "listening") {
				setHeights(Array.from({ length: BAR_COUNT }, () => 0.12));
			}
		}).then(keep);

		void listen<number>("dictation://level", (event) => {
			const level = shape(event.payload);
			setHeights((previous) => {
				// New loudness enters in the middle and moves outwards.
				const next = [...previous];
				const middle = Math.floor(BAR_COUNT / 2);
				for (let index = 0; index < BAR_COUNT; index += 1) {
					const distance = Math.abs(index - middle);
					const target = Math.max(0.12, level * (1 - distance * 0.13));
					next[index] = previous[index] * 0.45 + target * 0.55;
				}
				return next;
			});
		}).then(keep);

		return () => {
			disposed = true;
			stops.forEach((stop) => stop());
		};
	}, []);

	if (payload === null) return null;

	const text =
		payload.state === "done" ? (payload.message ?? "Typed")
		: payload.state === "error" ? (payload.message ?? "Something went wrong")
		: payload.state === "working" ? "Working…"
		: payload.locked ? "Listening, press again to finish"
		: "Listening";

	return (
		<div className="bar-stage" aria-live="polite">
			<div className={`bar-pill bar-${payload.state}`}>
				{payload.state === "listening" ?
					<span className="bar-levels" aria-hidden="true">
						{heights.map((height, index) => (
							<span
								key={index}
								className="bar-level"
								style={{ transform: `scaleY(${height})` }}
							/>
						))}
					</span>
				: payload.state === "working" ?
					<span className="bar-dots" aria-hidden="true">
						<span />
						<span />
						<span />
					</span>
				:	null}
				<span className="bar-text">{text}</span>
			</div>
		</div>
	);
}
