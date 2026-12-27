"use client";

import { type RefObject, useCallback, useEffect, useRef } from "react";

import type { ChatMessage } from "@/lib/tauri/types";

/** How near the end still counts as being at it, in pixels. */
const NEAR_END = 60;

/** The ids of the steps waiting for the person's answer, as one key. */
export const waitingIds = (messages: ChatMessage[]): string =>
	messages.flatMap((message) => (message.kind === "step" && message.status === "waiting" ? [message.id] : [])).join(" ");

/**
 * Keeps a chat's end in view while the person is at it, whatever changes size:
 * an answer as it is written, a card fading in, the message box growing. A new
 * card that waits for an answer (`waiting`, the ids of those steps) is brought
 * into full view even when the person went up to read: it waits for them.
 */
export function useFollowEnd(feed: RefObject<HTMLDivElement | null>, waiting: string) {
	const isAtEnd = useRef<boolean>(true);

	const toEnd = useCallback((): void => {
		const at = feed.current;
		if (at) at.scrollTo({ top: at.scrollHeight });
	}, [feed]);

	const onScroll = useCallback((): void => {
		const at = feed.current;
		if (at) isAtEnd.current = at.scrollHeight - at.scrollTop - at.clientHeight < NEAR_END;
	}, [feed]);

	useEffect(() => {
		const at = feed.current;
		if (!at) return;
		const follow = (): void => {
			if (isAtEnd.current) toEnd();
		};
		// The feed's own height changes with the message box; what is in it, with each answer.
		const sizes = new ResizeObserver(follow);
		const watch = (): void => {
			sizes.observe(at);
			Array.from(at.children).forEach((child) => sizes.observe(child));
		};
		watch();
		const added = new MutationObserver(() => {
			watch();
			follow();
		});
		added.observe(at, { childList: true });
		return () => {
			sizes.disconnect();
			added.disconnect();
		};
	}, [feed, toEnd]);

	useEffect(() => {
		if (!waiting) return;
		isAtEnd.current = true;
		// After the card is drawn, and again once it has grown in.
		const frame = requestAnimationFrame(toEnd);
		const later = window.setTimeout(toEnd, 250);
		return () => {
			cancelAnimationFrame(frame);
			window.clearTimeout(later);
		};
	}, [waiting, toEnd]);

	return { isAtEnd, onScroll, toEnd };
}
