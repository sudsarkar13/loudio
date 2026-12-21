"use client";

import { useState, type ClipboardEvent } from "react";
import { Copy, FileText, Hand, ShieldQuestion } from "lucide-react";

import { AnswerTools } from "@/components/work/AnswerTools";
import { ChangedFiles } from "@/components/work/ChangedFiles";
import { DiffCount, DiffView } from "@/components/work/DiffView";
import { RichText } from "@/components/work/RichText";
import { canUndo, FoldedSteps, isClean, isSystemChange, LiveSteps, STOP, ThoughtLine, type StepActions } from "@/components/work/Steps";
import { shownText } from "@/lib/shown-text";
import { copyToClipboard } from "@/lib/tauri";
import type { Chat, ChatMessage, ChatStep } from "@/lib/tauri/types";

type UserMessage = Extract<ChatMessage, { kind: "user" }>;
type Answer = Extract<ChatMessage, { kind: "assistant" }>;

/** A message, or steps that followed each other; `at` is the place of the first. */
type Part = { at: number; message: ChatMessage; steps?: undefined } | { at: number; steps: ChatStep[]; message?: undefined };

/** What was said, and all that Loudio did for it. */
interface Turn {
	parts: Part[];
	changes: ChatStep[];
	asked: UserMessage | null;
	answer: { at: number; message: Answer } | null;
	isWaiting: boolean;
}

/** A card's words as a question. One that says more after its question, like
 * "Close Firefox. Each is asked to close…", reads as it is. */
const asking = (label: string) => (label.includes(". ") ? `${label}.` : `${label}?`);

function turnsOf({ messages, summarized }: Chat): Turn[] {
	const turns: Turn[] = [];
	messages.forEach((message, at) => {
		if (message.kind === "user" || turns.length === 0) {
			turns.push({ parts: [], changes: [], asked: message.kind === "user" ? message : null, answer: null, isWaiting: false });
		}
		const turn = turns[turns.length - 1];
		const last = turn.parts.at(-1);
		if (message.kind === "step" && message.status !== "waiting") {
			// The line about shortened messages goes between two parts.
			if (last?.steps && at !== summarized) last.steps.push(message);
			else turn.parts.push({ at, steps: [message] });
			if (canUndo(message) || (isSystemChange(message.tool) && message.status === "done")) turn.changes.push(message);
			return;
		}
		turn.parts.push({ at, message });
		if (message.kind === "assistant") turn.answer = { at, message };
		if (message.kind === "step") turn.isWaiting = true;
	});
	return turns;
}

function WaitingStep({ step, area, onAnswer }: { step: ChatStep; area: Chat["area"]; onAnswer: MessagesProps["onAnswer"] }) {
	const [showsCommand, setShowsCommand] = useState<boolean>(false);
	if (step.turn) {
		return (
			<section className="ask-card turn-card" aria-label="Your turn">
				<h3>
					<Hand size={16} aria-hidden="true" />
					Your turn
				</h3>
				<p>In the browser, {step.turn}.</p>
				<div className="step-actions">
					<button type="button" className="btn btn-primary" onClick={() => onAnswer(step.id, true)}>
						Done, go on
					</button>
					<button type="button" className="btn btn-ghost" onClick={() => onAnswer(step.id, false)}>
						Stop here
					</button>
				</div>
			</section>
		);
	}
	return (
		<section className="ask-card" aria-label={step.label}>
			<h3>
				<ShieldQuestion size={16} aria-hidden="true" />
				{asking(step.label)}
				{step.change ?
					<DiffCount change={step.change} />
				:	null}
			</h3>
			{step.change ?
				<DiffView change={step.change} />
			:	null}
			<div className="step-actions">
				<button type="button" className="btn btn-primary" onClick={() => onAnswer(step.id, true)}>
					{step.change ?
						step.change.isNew ? "Make it" : "Change it"
					: step.tool === "remember" ?
						step.label.startsWith("Change") ? "Change" : "Remember"
					: step.tool === "forget_note" ?
						"Forget"
					: isClean(step.tool) ?
						"Clean"
					: step.tool === STOP ?
						step.label.startsWith("Force quit") ? "Force quit" : "Close"
					:	"Allow"}
				</button>
				{area === "code" && step.change ?
					<button type="button" className="btn" onClick={() => onAnswer(step.id, true, true)}>
						Always in this task
					</button>
				:	null}
				<button type="button" className="btn btn-ghost" onClick={() => onAnswer(step.id, false)}>
					Don&rsquo;t
				</button>
				{step.command ?
					<button type="button" className="btn btn-ghost" aria-expanded={showsCommand} onClick={() => setShowsCommand(!showsCommand)}>
						Run it yourself
					</button>
				:	null}
			</div>
			{step.command && showsCommand ?
				<ByHand command={step.command} />
			:	null}
		</section>
	);
}

/** The commands of a card, for a person who would rather run them. */
function ByHand({ command }: { command: string }) {
	const [isCopied, setIsCopied] = useState<boolean>(false);
	return (
		<div className="by-hand">
			<pre>{command}</pre>
			<div className="by-hand-foot">
				<span>Paste this into a terminal. Loudio won&rsquo;t run it.</span>
				<button type="button" className="btn" onClick={() => void copyToClipboard(command).then(() => setIsCopied(true))}>
					{isCopied ? "Copied" : "Copy"}
				</button>
			</div>
		</div>
	);
}

function Said({ message }: { message: UserMessage }) {
	const [isCopied, setIsCopied] = useState<boolean>(false);
	return (
		<div className="said">
			<div className="said-text">{message.text}</div>
			<div className="said-foot">
				{message.files.map((path) => (
					<span key={path} className="work-tag">
						<FileText size={12} aria-hidden="true" />
						{path}
					</span>
				))}
				<button
					type="button"
					className="work-icon said-copy"
					aria-label={isCopied ? "Copied" : "Copy"}
					onClick={() => void copyToClipboard(message.text).then(() => setIsCopied(true))}>
					<Copy size={13} aria-hidden="true" />
				</button>
			</div>
		</div>
	);
}

/** Lists keep their numbers and dots when what is chosen is copied. */
function copyAsShown(event: ClipboardEvent): void {
	const chosen = window.getSelection();
	if (!chosen || chosen.isCollapsed || chosen.rangeCount === 0) return;
	const part = document.createElement("div");
	part.append(chosen.getRangeAt(0).cloneContents());
	event.clipboardData.setData("text/plain", shownText(part));
	event.clipboardData.setData("text/html", part.innerHTML);
	event.preventDefault();
}

export interface MessagesProps extends StepActions {
	chat: Chat;
	/** The answer as it is being written. */
	live: string;
	/** What the model thinks before it answers, as it is written. */
	liveThought: string;
	isWorking: boolean;
	onShowSummary: () => void;
	onAnswer: (step: string, allow: boolean, always?: boolean) => void;
	onUndoAll: (steps: string[]) => void;
	/** None where there is no list of changes. */
	onViewChanges?: () => void;
	onPin: (message: number) => void;
	/** Puts an answer in the message box. */
	onQuote: (text: string) => void;
	/** None inside a side chat. */
	onSideChat?: (text: string) => void;
	onProblem: (text: string) => void;
}

export function Messages(props: MessagesProps) {
	const { chat, live, liveThought, isWorking } = props;
	const turns = turnsOf(chat);

	const drawPart = ({ at, message, steps }: Part) =>
		steps ? <FoldedSteps steps={steps} actions={props} isWorking={isWorking} />
		: message.kind === "user" ? <Said message={message} />
		: message.kind === "assistant" ?
			<>
				{message.thought ?
					<ThoughtLine text={message.thought.text} ms={message.thought.ms} />
				:	null}
				<div data-message={at}>
					<RichText text={message.text} />
				</div>
			</>
		: message.kind === "problem" ?
			<p className="app-status app-status-error" role="alert">
				{message.text}
			</p>
		:	<WaitingStep step={message} area={chat.area} onAnswer={props.onAnswer} />;

	return (
		<div className="talk-column" data-chat={chat.id} onCopy={copyAsShown}>
			{turns.map((turn, index) => {
				const isLast = index === turns.length - 1;
				const isBusy = isLast && isWorking;
				// Steps still going on are shown as a list, and fold when it has ended.
				const going = isBusy ? turn.parts.at(-1)?.steps : undefined;
				const parts = going ? turn.parts.slice(0, -1) : turn.parts;
				const { answer } = turn;
				return (
					<section key={turn.parts[0].at} className={isLast ? "turn turn-last" : "turn"}>
						{parts.map((part) => (
							<div key={part.at} className="talk-item">
								{part.at === chat.summarized && chat.summary ?
									<div className="talk-cut">
										Older messages are shortened for the model
										<button type="button" className="link-btn" onClick={props.onShowSummary}>
											See how
										</button>
									</div>
								:	null}
								{drawPart(part)}
							</div>
						))}
						{isBusy && liveThought ?
							<ThoughtLine
								text={liveThought}
								since={live ? undefined : (turn.asked?.atMs ?? chat.messages[turn.parts[0].at].atMs)}
							/>
						:	null}
						{isBusy && live ?
							<RichText text={live} />
						:	null}
						{isBusy && !(liveThought && !live && !going) ?
							<LiveSteps
								steps={going ?? []}
								doing={live ? "Writing…" : "Reading and thinking…"}
								since={turn.asked?.atMs ?? chat.messages[turn.parts[0].at].atMs}
							/>
						:	null}
						{!isBusy && turn.changes.length > 0 ?
							<ChangedFiles
								steps={turn.changes}
								isWorking={isWorking}
								onOpenFile={props.onOpenFile}
								onUndo={props.onUndoAll}
								onViewChanges={props.onViewChanges}
							/>
						:	null}
						{!isBusy && !turn.isWaiting && answer ?
							<AnswerTools
								text={() => {
									const shown = document.querySelector(`[data-chat="${chat.id}"] [data-message="${answer.at}"]`);
									return shown ? shownText(shown) : answer.message.text;
								}}
								atMs={answer.message.atMs}
								isPinned={chat.chapters.includes(answer.at)}
								isWorking={isWorking}
								onPin={() => props.onPin(answer.at)}
								onQuote={props.onQuote}
								onSideChat={props.onSideChat}
								onProblem={props.onProblem}
							/>
						:	null}
					</section>
				);
			})}
		</div>
	);
}
