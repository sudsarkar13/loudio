"use client";

import { useEffect, useRef, useState } from "react";
import { ArrowUp, Square } from "lucide-react";

import { Messages } from "@/components/work/Messages";
import { useChat } from "@/components/work/useChat";
import { useFollowEnd, waitingIds } from "@/components/work/useFollowEnd";
import { answerStep, pinAnswer, sendMessage, stopChat, undoStep } from "@/lib/tauri";

/** An answer longer than this is cut: the question needs room as well. */
const MOST_QUOTED = 6000;

/** A small chat beside another, about one of its answers. It is kept in Chat. */
export function SideChat({ about, onOpenChat }: { about: string; onOpenChat: (id: string) => void }) {
	const [id, setId] = useState<string | null>(null);
	const { opened, live, liveThought, error, setError, act } = useChat(id);
	const [text, setText] = useState<string>("");
	const [isSending, setIsSending] = useState<boolean>(false);
	const field = useRef<HTMLTextAreaElement>(null);
	const feed = useRef<HTMLDivElement>(null);
	const isWorking = opened?.working ?? false;

	const { isAtEnd, onScroll, toEnd } = useFollowEnd(feed, waitingIds(opened?.chat.messages ?? []));

	useEffect(() => field.current?.focus(), []);
	useEffect(() => {
		if (isAtEnd.current) toEnd();
	}, [opened, live, liveThought, isAtEnd, toEnd]);

	const send = async () => {
		const asked = text.trim();
		if (!asked || isSending || isWorking) return;
		setIsSending(true);
		setError("");
		try {
			const next = await sendMessage({
				id,
				area: "chat",
				project: null,
				mode: "plan",
				text: id ? asked : `${asked}\n\nAbout this answer:\n${about.slice(0, MOST_QUOTED)}`,
				files: [],
				autoFiles: false,
				browser: false,
			});
			if (id) await act(async () => next);
			else setId(next.chat.id);
			setText("");
		} catch (failure) {
			setError(String(failure));
		}
		setIsSending(false);
		field.current?.focus();
	};

	return (
		<div className="side-chat">
			<div ref={feed} className="pane-scroll" onScroll={onScroll}>
				{opened && id ?
					<Messages
						chat={opened.chat}
						live={live}
						liveThought={liveThought}
						isWorking={isWorking}
						onShowSummary={() => onOpenChat(id)}
						onAnswer={(step, allow, always) => void act(() => answerStep(id, step, allow, always))}
						onUndo={(step) => void act(() => undoStep(id, step))}
						onUndoAll={() => onOpenChat(id)}
						onOpenFile={() => onOpenChat(id)}
						onPin={(message) => void act(() => pinAnswer(id, message))}
						onQuote={setText}
						onProblem={setError}
					/>
				:	<blockquote className="side-about">{about}</blockquote>}
			</div>
			{error ?
				<p className="app-status app-status-error" role="alert">
					{error}
				</p>
			:	null}
			<div className="composer-box side-ask">
				<textarea
					ref={field}
					rows={1}
					aria-label="Ask about this answer"
					placeholder="Ask about this answer"
					value={text}
					onChange={(event) => setText(event.target.value)}
					onKeyDown={(event) => {
						if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
						event.preventDefault();
						void send();
					}}
				/>
				<div className="composer-row">
					{id ?
						<button type="button" className="work-chip" onClick={() => onOpenChat(id)}>
							Open in Chat
						</button>
					:	null}
					<span className="work-space" />
					{isWorking && id ?
						<button type="button" className="send-btn send-btn-stop" aria-label="Stop" onClick={() => void stopChat(id)}>
							<Square size={13} aria-hidden="true" />
						</button>
					:	<button type="button" className="send-btn" aria-label="Send" disabled={isSending} onClick={() => void send()}>
							<ArrowUp size={17} aria-hidden="true" />
						</button>
					}
				</div>
			</div>
		</div>
	);
}
