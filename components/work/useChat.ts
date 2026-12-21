"use client";

import { useCallback, useEffect, useRef, useState } from "react";

import { getChat, listenChatsChanged, listenChatText } from "@/lib/tauri";
import type { OpenedChat } from "@/lib/tauri/types";

/** One chat, with the answer being written. */
export function useChat(id: string | null) {
	const [opened, setOpened] = useState<OpenedChat | null>(null);
	const [live, setLive] = useState<string>("");
	/** What the model thinks before it answers, as it is written. */
	const [liveThought, setLiveThought] = useState<string>("");
	const [error, setError] = useState<string>("");
	const current = useRef<string | null>(id);
	current.current = id;

	const show = useCallback((next: OpenedChat): void => {
		if (next.chat.id !== current.current) return;
		// What was written is in the chat now, or the answer ended.
		setLive("");
		setLiveThought("");
		setOpened(next);
	}, []);

	/** Runs something that gives the chat back, and says what went wrong. */
	const act = useCallback(
		async (doing: () => Promise<OpenedChat>): Promise<void> => {
			setError("");
			try {
				show(await doing());
			} catch (failure) {
				setError(String(failure));
			}
		},
		[show],
	);

	useEffect(() => {
		setOpened(null);
		setLive("");
		setLiveThought("");
		setError("");
		if (!id) return;
		let disposed = false;
		const stops: Array<() => void> = [];
		const keep = (stop: () => void) => {
			if (disposed) stop();
			else stops.push(stop);
		};
		const load = () =>
			getChat(id)
				.then((next) => {
					if (!disposed) show(next);
				})
				.catch((failure) => {
					if (!disposed) setError(String(failure));
				});
		void load();
		void listenChatsChanged((changed) => {
			if (changed === id) void load();
		}).then(keep);
		void listenChatText((from, text, thought) => {
			if (from !== id || disposed) return;
			if (thought) setLiveThought((now) => now + text);
			else setLive((now) => now + text);
		}).then(keep);
		return () => {
			disposed = true;
			for (const stop of stops) stop();
		};
	}, [id, show]);

	return { opened, live, liveThought, error, setError, act };
}
