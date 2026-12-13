"use client";

import { useState } from "react";
import {
	ChevronRight,
	CircleAlert,
	Copy,
	Eye,
	FilePen,
	FileText,
	Globe,
	Hand,
	Search,
	ShieldQuestion,
	Undo2,
	X,
} from "lucide-react";

import { DiffCount, DiffView } from "@/components/work/DiffView";
import { RichText } from "@/components/work/RichText";
import { copyToClipboard } from "@/lib/tauri";
import type { Chat, ChatMessage, ChatStep } from "@/lib/tauri/types";

interface StepActions {
	onAnswer: (step: string, allow: boolean, always?: boolean) => void;
	onUndo: (step: string) => void;
	onOpenFile: (path: string) => void;
}

const isStep = (message: ChatMessage): message is ChatStep => message.kind === "step";

const BROWSING = new Set(["open_page", "read_page", "click", "fill", "choose", "your_turn"]);

function StepIcon({ step }: { step: ChatStep }) {
	if (step.status === "failed") return <CircleAlert size={14} aria-hidden="true" />;
	if (step.status === "refused") return <X size={14} aria-hidden="true" />;
	if (step.change) return <FilePen size={14} aria-hidden="true" />;
	if (BROWSING.has(step.tool)) return <Globe size={14} aria-hidden="true" />;
	return step.tool.startsWith("search") ? <Search size={14} aria-hidden="true" /> : <FileText size={14} aria-hidden="true" />;
}

const ENDED: Partial<Record<ChatStep["status"], string>> = { refused: "Not allowed", undone: "Undone", failed: "Did not work" };

/** A step that is over: one line, with its details a click away. */
function EndedStep({ step, actions, isWorking }: { step: ChatStep; actions: StepActions; isWorking: boolean }) {
	return (
		<details className="step">
			<summary>
				<StepIcon step={step} />
				<span>{step.label}</span>
				{step.change && step.status === "done" ?
					<DiffCount change={step.change} />
				:	null}
				{ENDED[step.status] ?
					<em>{ENDED[step.status]}</em>
				:	null}
				<ChevronRight size={13} className="step-arrow" aria-hidden="true" />
			</summary>
			{step.change ?
				<DiffView change={step.change} />
			:	<pre className="step-result">{step.result}</pre>}
			{step.change && step.status === "done" ?
				<div className="step-actions">
					<button type="button" className="btn btn-ghost" onClick={() => actions.onOpenFile(step.change!.path)}>
						<Eye size={14} aria-hidden="true" /> Open
					</button>
					<button type="button" className="btn btn-ghost" disabled={isWorking} onClick={() => actions.onUndo(step.id)}>
						<Undo2 size={14} aria-hidden="true" /> Undo
					</button>
				</div>
			:	null}
		</details>
	);
}

function WaitingStep({ step, area, actions }: { step: ChatStep; area: Chat["area"]; actions: StepActions }) {
	if (step.turn) {
		return (
			<section className="ask-card turn-card" aria-label="Your turn">
				<h3>
					<Hand size={16} aria-hidden="true" />
					Your turn
				</h3>
				<p>In the browser, {step.turn}.</p>
				<div className="step-actions">
					<button type="button" className="btn btn-primary" onClick={() => actions.onAnswer(step.id, true)}>
						Done, go on
					</button>
					<button type="button" className="btn btn-ghost" onClick={() => actions.onAnswer(step.id, false)}>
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
				{step.label}?
				{step.change ?
					<DiffCount change={step.change} />
				:	null}
			</h3>
			{step.change ?
				<DiffView change={step.change} />
			:	null}
			<div className="step-actions">
				<button type="button" className="btn btn-primary" onClick={() => actions.onAnswer(step.id, true)}>
					{step.change ? (step.change.isNew ? "Make it" : "Change it") : "Allow"}
				</button>
				{area === "code" && step.change ?
					<button type="button" className="btn" onClick={() => actions.onAnswer(step.id, true, true)}>
						Always in this task
					</button>
				:	null}
				<button type="button" className="btn btn-ghost" onClick={() => actions.onAnswer(step.id, false)}>
					Don&rsquo;t
				</button>
			</div>
		</section>
	);
}

function UserMessage({ message }: { message: Extract<ChatMessage, { kind: "user" }> }) {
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

export function Messages({
	chat,
	live,
	isWorking,
	onShowSummary,
	...actions
}: {
	chat: Chat;
	/** The answer as it is being written. */
	live: string;
	isWorking: boolean;
	onShowSummary: () => void;
} & StepActions) {
	return (
		<div className="talk-column">
			{chat.messages.map((message, index) => (
				<div key={isStep(message) ? message.id : index} className="talk-item">
					{index === chat.summarized && chat.summary ?
						<div className="talk-cut">
							Older messages are shortened for the model
							<button type="button" className="link-btn" onClick={onShowSummary}>
								See how
							</button>
						</div>
					:	null}
					{message.kind === "user" ?
						<UserMessage message={message} />
					: message.kind === "assistant" ?
						<RichText text={message.text} />
					: message.kind === "problem" ?
						<p className="app-status app-status-error" role="alert">
							{message.text}
						</p>
					: message.status === "waiting" ?
						<WaitingStep step={message} area={chat.area} actions={actions} />
					:	<EndedStep step={message} actions={actions} isWorking={isWorking} />}
				</div>
			))}
			{live ?
				<RichText text={live} />
			:	null}
			{isWorking ?
				<p className="talk-busy" role="status">
					<span className="state-dot state-working" aria-hidden="true" />
					{live ? "Writing…" : "Reading and thinking…"}
				</p>
			:	null}
		</div>
	);
}
