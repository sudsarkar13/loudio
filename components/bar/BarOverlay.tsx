"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ClipboardPaste, Mic, NotebookPen, Square, X } from "lucide-react";

type BarState = "idle" | "listening" | "working" | "learning" | "done" | "error";

interface BarPayload {
	state: BarState;
	locked: boolean;
	message: string | null;
}

/** A fix just learned, with the dictation it was made in. */
interface LearnedCard {
	heard: string;
	intended: string;
	/** Seen once; used after the same fix is made again. */
	noted: boolean;
	text: string;
	/** The same mistake, or a close spelling, still in the text. */
	leftovers: Array<{ from: string; to: string; count: number }>;
}

const BAR_COUNT = 9;

/** The dictation, with the fixed word and what is left to fix marked. */
function MarkedText({ card }: { card: LearnedCard }) {
	const words = [card.intended, ...card.leftovers.map((left) => left.from)]
		.filter((word) => word.trim().length > 0)
		.sort((a, b) => b.length - a.length)
		.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
	if (words.length === 0) return <>{card.text}</>;
	const pattern = new RegExp(`(?<![\\p{L}\\p{N}])(${words.join("|")})(?![\\p{L}\\p{N}])`, "giu");
	const good = card.intended.toLowerCase();
	return (
		<>
			{card.text.split(pattern).map((part, index) =>
				index % 2 === 1 ?
					<mark
						key={index}
						className={part.toLowerCase() === good ? "bar-learned-good" : "bar-learned-left"}>
						{part}
					</mark>
				:	part,
			)}
		</>
	);
}

/** What was learned, the text it was learned in, and what is left to fix. */
function LearnedFix({
	card,
	onClose,
	onFix,
}: {
	card: LearnedCard;
	onClose: () => void;
	onFix: () => void;
}) {
	const left = card.leftovers.reduce((sum, item) => sum + item.count, 0);
	return (
		<div className="bar-tip bar-learned">
			<div className="bar-learned-head" role="status">
				<span className={card.noted ? "bar-learned-title bar-learned-title-noted" : "bar-learned-title"}>
					{card.noted ? "Noted" : "Learned"}
				</span>
				<span className="bar-learned-fix">
					<s>{card.heard}</s> → <strong>{card.intended}</strong>
				</span>
				<button type="button" className="bar-tip-close" aria-label="Close fix" onClick={onClose}>
					<X size={13} />
				</button>
			</div>
			<p className="bar-learned-text">
				<MarkedText card={card} />
			</p>
			{left > 0 ?
				<p className="bar-learned-note">
					Still here:{" "}
					{card.leftovers.map((item, index) => (
						<span key={item.from}>
							{index > 0 ? ", " : ""}
							<mark className="bar-learned-left">{item.from}</mark>
							{item.count > 1 ? ` ×${item.count}` : ""}
						</span>
					))}
				</p>
			:	null}
			<p className="bar-learned-note">
				{card.noted ? "Fix it once more and Loudio will use it. " : ""}
				Select any text and say “fix {card.intended}”, or “fix spelling” for every learned word.
			</p>
			{left > 0 ?
				<button type="button" className="bar-learned-action" onClick={onFix}>
					Fix {left === 1 ? "it" : `all ${left}`}
				</button>
			:	null}
		</div>
	);
}

/** The level, 0 to 1, shaped so quiet speech still moves the bars. */
function shape(level: number): number {
	return Math.min(1, Math.sqrt(Math.max(0, level)) * 1.4);
}

/**
 * What dictation is doing, in a small window that never takes focus.
 *
 * Idle, it is a thin dash at the bottom of the screen; pointed at, it opens to
 * offer a microphone button and the last dictation. The app tells it when the
 * pointer is over it, since a window that never takes focus is not told.
 */
export function BarOverlay() {
	const [payload, setPayload] = useState<BarPayload | null>(null);
	const [hovered, setHovered] = useState<boolean>(false);
	const [tip, setTip] = useState<string | null>(null);
	const [offer, setOffer] = useState<string | null>(null);
	const [learned, setLearned] = useState<LearnedCard | null>(null);
	// A tip just closed with the pointer still on it: stay a dash until the
	// pointer leaves, so the buttons do not jump up under it.
	const [justClosed, setJustClosed] = useState<boolean>(false);
	// Which of these an event has set already: the load-time snapshot must not
	// bring back something an event has since changed or cleared.
	const heard = useRef({ state: false, tip: false, offer: false, learned: false, hovered: false });
	// Tells the app how big the opened Bar is, so only that part of the window
	// takes the mouse and the app below still gets clicks around it.
	const watcher = useRef<ResizeObserver | null>(null);
	const measure = useCallback((node: HTMLDivElement | null) => {
		watcher.current?.disconnect();
		watcher.current = null;
		if (!node) {
			void invoke("bar_box", { width: 0, height: 0 }).catch(() => undefined);
			return;
		}
		// Layout size: the opening animation scales it, which this ignores.
		const report = () =>
			void invoke("bar_box", { width: node.offsetWidth, height: node.offsetHeight }).catch(
				() => undefined,
			);
		watcher.current = new ResizeObserver(report);
		watcher.current.observe(node);
		report();
	}, []);
	const [takingNotes, setTakingNotes] = useState<boolean>(false);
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
			heard.current.state = true;
			setPayload(event.payload);
			if (event.payload.state !== "listening") {
				setHeights(Array.from({ length: BAR_COUNT }, () => 0.12));
			}
		}).then(keep);

		void listen<boolean>("bar://hover", (event) => {
			heard.current.hovered = true;
			setHovered(event.payload);
			if (!event.payload) setJustClosed(false);
		}).then(keep);

		void listen<string | null>("bar://tip", (event) => {
			heard.current.tip = true;
			setTip(event.payload);
		}).then(keep);

		void listen<string | null>("bar://offer", (event) => {
			heard.current.offer = true;
			setOffer(event.payload);
		}).then(keep);

		void listen<LearnedCard | null>("bar://learned", (event) => {
			heard.current.learned = true;
			setLearned(event.payload);
		}).then(keep);

		void listen<unknown>("notes://recording", (event) => {
			setTakingNotes(event.payload !== null);
		}).then(keep);
		void invoke<unknown>("notes_current")
			.then((recording) => setTakingNotes(recording !== null))
			.catch(() => undefined);

		// What the Bar shows already: a state sent before this page was ready to
		// hear it would otherwise leave the Bar blank until the next one.
		void invoke<{
			state: BarPayload | null;
			tip: string | null;
			offer: string | null;
			learned: LearnedCard | null;
			hovered: boolean;
		} | null>("bar_snapshot")
			.then((now) => {
				if (!now || disposed) return;
				if (!heard.current.state && now.state) setPayload(now.state);
				if (!heard.current.tip) setTip(now.tip);
				if (!heard.current.offer) setOffer(now.offer);
				if (!heard.current.learned) setLearned(now.learned);
				if (!heard.current.hovered) setHovered(now.hovered);
			})
			.catch(() => undefined);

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

	if (payload.state === "idle") {
		const key = payload.message || (/windows/i.test(navigator.userAgent) ? "right Ctrl" : "fn");
		const tipCard =
			learned ?
				<LearnedFix
					card={learned}
					onClose={() => {
						setLearned(null);
						setJustClosed(true);
						void invoke("dismiss_learned").catch(() => undefined);
					}}
					onFix={() => {
						setLearned(null);
						setJustClosed(true);
						void invoke("bar_fix_learned").catch(() => undefined);
					}}
				/>
			: offer ?
				<div className="bar-tip" role="status">
					<span>{offer}</span>
					<button
						type="button"
						className="bar-button bar-button-notes-on"
						aria-label="Take notes"
						title="Take notes"
						onClick={() => {
							setOffer(null);
							setJustClosed(true);
							void invoke("notes_take_offered").catch(() => undefined);
						}}>
						<NotebookPen size={14} />
					</button>
					<button
						type="button"
						className="bar-tip-close"
						aria-label="Not now"
						onClick={() => {
							setOffer(null);
							setJustClosed(true);
							void invoke("dismiss_tip");
						}}>
						<X size={13} />
					</button>
				</div>
			: tip ?
				<div className="bar-tip" role="status">
					<span>{tip}</span>
					<button
						type="button"
						className="bar-tip-close"
						aria-label="Close tip"
						onClick={() => {
							setTip(null);
							setJustClosed(true);
							void invoke("dismiss_tip");
						}}>
						<X size={13} />
					</button>
				</div>
			:	null;
		// A tip stays where it is when pointed at, and fades on its own; the
		// buttons open on hover only when no tip is showing.
		const open = hovered && !tipCard && !justClosed;
		return (
			<div className={open ? "bar-stage bar-stage-open" : "bar-stage"}>
				{open ?
					<div className="bar-open" ref={measure}>
						<div className="bar-hint">
							Click or hold <kbd>{key}</kbd> to dictate
						</div>
						<div className="bar-actions">
							<button
								type="button"
								className="bar-button bar-button-mic"
								aria-label="Start dictating"
								onClick={() => void invoke("dictation_toggle")}>
								<Mic size={18} />
							</button>
							<button
								type="button"
								className={takingNotes ? "bar-button bar-button-notes-on" : "bar-button"}
								aria-label={takingNotes ? "Stop taking notes" : "Take notes"}
								title={takingNotes ? "Stop taking notes" : "Take notes"}
								onClick={() => void invoke("notes_toggle").catch(() => undefined)}>
								{takingNotes ? <Square size={14} /> : <NotebookPen size={16} />}
							</button>
							<button
								type="button"
								className="bar-button"
								aria-label="Paste the last dictation"
								title="Paste the last dictation"
								onClick={() => void invoke("paste_last_dictation").catch(() => undefined)}>
								<ClipboardPaste size={16} />
							</button>
						</div>
					</div>
				: tipCard ?
					<div className="bar-open" ref={measure}>
						{tipCard}
						<div
							className={takingNotes ? "bar-dash bar-dash-notes" : "bar-dash"}
							aria-label={takingNotes ? "Taking notes" : "Loudio is ready"}
						/>
					</div>
				:	<div
							className={takingNotes ? "bar-dash bar-dash-notes" : "bar-dash"}
							aria-label={takingNotes ? "Taking notes" : "Loudio is ready"}
						/>}
			</div>
		);
	}

	const text =
		payload.state === "done" ? (payload.message ?? "Typed")
		: payload.state === "error" ? (payload.message ?? "Something went wrong")
		: payload.state === "working" ? (payload.message ?? "Working…")
		: payload.state === "learning" ? (payload.message ?? "Learning your fix…")
		: payload.locked ? "Listening · click to finish"
		: "Listening";

	return (
		<div className="bar-stage" aria-live="polite">
			<div
				className={`bar-pill bar-${payload.state}${payload.locked ? " bar-pill-stoppable" : ""}`}
				onClick={payload.locked ? () => void invoke("dictation_toggle") : undefined}>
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
				: payload.state === "working" || payload.state === "learning" ?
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
