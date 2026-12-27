"use client";

import { useEffect, useRef, useState, type PointerEvent } from "react";

import { useIsCovered } from "@/components/home/useCover";

/** So that passing over the button on the way to another does not open it. */
const OPEN_AFTER_MS = 120;
/** A pointer that slips off the sidebar for a moment does not close it. */
const CLOSE_AFTER_MS = 250;
/** Where the pointer may be while the sidebar stays: on it, and on the buttons above it. */
const KEEPS_IT = ".app-sidebar, .window-bar";

/** The hidden sidebar, shown over the page while the pointer is on its button or on it. */
export function useSidebarPeek(isHidden: boolean) {
	const [isPeeking, setIsPeeking] = useState<boolean>(false);
	const opening = useRef<number>(0);
	// A menu or dialog opened from the sidebar lies outside it.
	const isCovered = useIsCovered();

	useEffect(() => {
		if (isHidden) return;
		window.clearTimeout(opening.current);
		setIsPeeking(false);
	}, [isHidden]);
	useEffect(() => () => window.clearTimeout(opening.current), []);

	useEffect(() => {
		if (!isPeeking || isCovered) return;
		let closing = 0;
		const stay = () => {
			window.clearTimeout(closing);
			closing = 0;
		};
		const leave = () => {
			if (!closing) closing = window.setTimeout(() => setIsPeeking(false), CLOSE_AFTER_MS);
		};
		const onMove = (event: globalThis.PointerEvent) => {
			if (event.target instanceof Element && event.target.closest(KEEPS_IT)) stay();
			else leave();
		};
		const page = document.documentElement;
		document.addEventListener("pointermove", onMove);
		page.addEventListener("pointerleave", leave);
		return () => {
			stay();
			document.removeEventListener("pointermove", onMove);
			page.removeEventListener("pointerleave", leave);
		};
	}, [isPeeking, isCovered]);

	return {
		isPeeking: isHidden && isPeeking,
		/** For the button that shows and hides the sidebar. */
		onButtonEnter: (event: PointerEvent) => {
			if (!isHidden || event.pointerType === "touch") return;
			window.clearTimeout(opening.current);
			opening.current = window.setTimeout(() => setIsPeeking(true), OPEN_AFTER_MS);
		},
		onButtonLeave: () => window.clearTimeout(opening.current),
	};
}
