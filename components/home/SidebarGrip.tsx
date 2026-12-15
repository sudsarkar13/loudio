"use client";

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";

const WIDTH_KEY = "loudio:sidebar-width";
const NARROWEST = 200;
const WIDEST = 480;
/** Of the window, so that the page beside it keeps its room. */
const WIDEST_SHARE = 0.4;
const KEY_STEP = 16;

/** Back and Forward step aside: a narrow sidebar has no room for them above it. */
const NARROW_CLASS = "side-narrow";

interface Limits {
	least: number;
	most: number;
	/** Where the buttons above the sidebar all fit. */
	roomy: number;
}

/** The buttons above the sidebar limit how narrow it gets, or they would lie over the page. */
function measure(): Limits {
	const root = document.documentElement;
	const isNarrow = root.classList.contains(NARROW_CLASS);
	root.classList.remove(NARROW_CLASS);
	const roomy = Math.ceil(document.querySelector(".window-bar")?.getBoundingClientRect().right ?? 0) + 2;
	let steps = 0;
	for (const step of document.querySelectorAll<HTMLElement>(".bar-step")) steps += step.offsetWidth;
	root.classList.toggle(NARROW_CLASS, isNarrow);
	const least = Math.max(NARROWEST, roomy - steps);
	return { roomy, least, most: Math.max(least, Math.min(WIDEST, Math.floor(window.innerWidth * WIDEST_SHARE))) };
}

const within = (width: number, { least, most }: Limits) => Math.min(most, Math.max(least, Math.round(width)));

/** The sidebar's right edge: pulled, or moved with the arrow keys, it sets the
 *  width, kept for the next start. A double-click goes back to the usual one. */
export function SidebarGrip() {
	const grip = useRef<HTMLDivElement>(null);
	/** What the person asked for; `null` is the usual width. */
	const wanted = useRef<number | null>(null);
	const pulledFrom = useRef<{ x: number; width: number } | null>(null);
	const [shown, setShown] = useState<(Limits & { width: number }) | null>(null);
	const [isPulled, setIsPulled] = useState<boolean>(false);

	/** A smaller window shows it narrower, without forgetting what was asked for. */
	const show = useCallback(() => {
		const root = document.documentElement;
		const limits = measure();
		if (wanted.current === null) root.style.removeProperty("--side-width");
		else root.style.setProperty("--side-width", `${within(wanted.current, limits)}px`);
		const width = grip.current?.parentElement?.offsetWidth ?? limits.least;
		root.classList.toggle(NARROW_CLASS, width < limits.roomy);
		setShown({ ...limits, width });
	}, []);

	useLayoutEffect(() => {
		const saved = Number(window.localStorage.getItem(WIDTH_KEY));
		wanted.current = saved > 0 ? saved : null;
		show();
	}, [show]);

	useEffect(() => {
		// The buttons depend on the system, known only once the window is up.
		const bar = document.querySelector(".window-bar");
		// In the next frame: showing it can change the buttons being watched.
		let frame = 0;
		const buttons = new ResizeObserver(() => {
			cancelAnimationFrame(frame);
			frame = requestAnimationFrame(show);
		});
		if (bar) buttons.observe(bar);
		window.addEventListener("resize", show);
		return () => {
			buttons.disconnect();
			cancelAnimationFrame(frame);
			window.removeEventListener("resize", show);
		};
	}, [show]);

	const set = (width: number | null) => {
		wanted.current = width === null ? null : within(width, measure());
		show();
	};
	const keep = () => {
		if (wanted.current === null) window.localStorage.removeItem(WIDTH_KEY);
		else window.localStorage.setItem(WIDTH_KEY, String(wanted.current));
	};

	const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
		if (event.button !== 0) return;
		event.preventDefault();
		event.currentTarget.setPointerCapture(event.pointerId);
		pulledFrom.current = { x: event.clientX, width: event.currentTarget.parentElement?.offsetWidth ?? 0 };
		setIsPulled(true);
	};
	const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
		const from = pulledFrom.current;
		// A click alone changes nothing.
		if (from && event.clientX !== from.x) set(from.width + event.clientX - from.x);
	};
	const onPointerEnd = () => {
		if (!pulledFrom.current) return;
		pulledFrom.current = null;
		setIsPulled(false);
		keep();
	};
	const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
		const { least, most } = measure();
		const width = event.currentTarget.parentElement?.offsetWidth ?? least;
		const next = {
			ArrowLeft: width - KEY_STEP,
			ArrowRight: width + KEY_STEP,
			Home: least,
			End: most,
		}[event.key];
		if (next === undefined) return;
		event.preventDefault();
		set(next);
		keep();
	};

	return (
		<div
			ref={grip}
			className={isPulled ? "side-grip side-grip-pulled" : "side-grip"}
			role="separator"
			aria-orientation="vertical"
			aria-label="Sidebar width"
			aria-valuemin={shown?.least}
			aria-valuemax={shown?.most}
			aria-valuenow={shown?.width}
			tabIndex={0}
			onPointerDown={onPointerDown}
			onPointerMove={onPointerMove}
			onPointerUp={onPointerEnd}
			onPointerCancel={onPointerEnd}
			onLostPointerCapture={onPointerEnd}
			onKeyDown={onKeyDown}
			onDoubleClick={() => {
				set(null);
				keep();
			}}
		/>
	);
}
