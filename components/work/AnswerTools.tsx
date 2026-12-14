"use client";

import { useEffect, useRef, useState, type ReactNode } from "react";
import { Check, Copy, CornerDownLeft, MessageCirclePlus, Pin, PinOff, Square, Volume2 } from "lucide-react";

import { ago } from "@/lib/dates";
import { copyToClipboard, readAloud, stopReading } from "@/lib/tauri";

const COPIED_FOR_MS = 1500;

function Tool({ label, isOn, isOff, onPick, children }: { label: string; isOn?: boolean; isOff?: boolean; onPick: () => void; children: ReactNode }) {
	return (
		<button type="button" className="work-icon" data-tip={label} aria-label={label} aria-pressed={isOn} disabled={isOff} onClick={onPick}>
			{children}
		</button>
	);
}

/** What can be done with an answer, in a row under it. */
export function AnswerTools({
	text,
	atMs,
	isPinned,
	isWorking,
	onPin,
	onQuote,
	onSideChat,
	onProblem,
}: {
	/** The answer as it is seen. */
	text: () => string;
	atMs: number;
	isPinned: boolean;
	isWorking: boolean;
	onPin: () => void;
	onQuote: (text: string) => void;
	/** None inside a side chat. */
	onSideChat?: (text: string) => void;
	onProblem: (text: string) => void;
}) {
	const [isCopied, setIsCopied] = useState<boolean>(false);
	const [isReading, setIsReading] = useState<boolean>(false);
	const reading = useRef<boolean>(false);

	useEffect(() => {
		if (!isCopied) return;
		const timer = window.setTimeout(() => setIsCopied(false), COPIED_FOR_MS);
		return () => window.clearTimeout(timer);
	}, [isCopied]);

	const read = (on: boolean) => {
		reading.current = on;
		setIsReading(on);
	};
	// Leaving the chat ends the reading.
	useEffect(
		() => () => {
			if (reading.current) void stopReading().catch(() => undefined);
		},
		[],
	);
	const toggleReading = () => {
		if (isReading) {
			void stopReading().catch(() => undefined);
			return read(false);
		}
		read(true);
		void readAloud(text())
			.catch((failure) => onProblem(String(failure)))
			.finally(() => read(false));
	};

	return (
		<div className="answer-tools">
			<Tool label={isCopied ? "Copied" : "Copy"} onPick={() => void copyToClipboard(text()).then(() => setIsCopied(true))}>
				{isCopied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
			</Tool>
			<Tool label="Put in the message box" onPick={() => onQuote(text())}>
				<CornerDownLeft size={14} aria-hidden="true" />
			</Tool>
			<Tool label={isPinned ? "Take the chapter off" : "Pin as chapter"} isOn={isPinned} isOff={isWorking} onPick={onPin}>
				{isPinned ? <PinOff size={14} aria-hidden="true" /> : <Pin size={14} aria-hidden="true" />}
			</Tool>
			<Tool label={isReading ? "Stop reading" : "Read aloud"} isOn={isReading} onPick={toggleReading}>
				{isReading ? <Square size={12} aria-hidden="true" /> : <Volume2 size={14} aria-hidden="true" />}
			</Tool>
			{onSideChat ?
				<Tool label="Ask in side chat" onPick={() => onSideChat(text())}>
					<MessageCirclePlus size={14} aria-hidden="true" />
				</Tool>
			:	null}
			<time dateTime={new Date(atMs).toISOString()}>{ago(atMs)}</time>
		</div>
	);
}
