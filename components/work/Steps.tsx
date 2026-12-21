"use client";

import { useEffect, useState } from "react";
import {
	Brain,
	BrushCleaning,
	ChevronRight,
	CircleAlert,
	CircleCheck,
	Eye,
	FilePen,
	FileText,
	Globe,
	Monitor,
	OctagonX,
	Search,
	Undo2,
	X,
} from "lucide-react";

import { Counts, DiffCount, DiffView } from "@/components/work/DiffView";
import { RichText } from "@/components/work/RichText";
import { lasted } from "@/lib/dates";
import type { ChatStep } from "@/lib/tauri/types";

export interface StepActions {
	onUndo: (step: string) => void;
	onOpenFile: (path: string) => void;
}

const BROWSING = new Set(["open_page", "read_page", "click", "fill", "choose", "your_turn"]);
const MEMORY = new Set(["remember", "forget_note"]);
const CLEAN_LOUDIO = "clean_loudio_files";
const CLEAN_COMPUTER = "clean_computer";

/** A step that cleaned Loudio's files or the computer. */
export const isClean = (tool: string) => tool === CLEAN_LOUDIO || tool === CLEAN_COMPUTER;

export const STOP = "stop_program";

/** A step that changed the computer rather than a file or a note: shown under the answer, never undone. */
export const isSystemChange = (tool: string) => isClean(tool) || tool === STOP;

/** A done step that Undo can take back. */
export function canUndo(step: ChatStep): boolean {
	return step.status === "done" && Boolean(step.change || MEMORY.has(step.tool) || step.undo);
}

function StepIcon({ step }: { step: ChatStep }) {
	if (step.status === "failed") return <CircleAlert size={14} aria-hidden="true" />;
	if (step.status === "refused") return <X size={14} aria-hidden="true" />;
	if (step.change) return <FilePen size={14} aria-hidden="true" />;
	if (BROWSING.has(step.tool)) return <Globe size={14} aria-hidden="true" />;
	if (step.tool === "look_at_computer") return <Monitor size={14} aria-hidden="true" />;
	if (MEMORY.has(step.tool)) return <Brain size={14} aria-hidden="true" />;
	if (isClean(step.tool)) return <BrushCleaning size={14} aria-hidden="true" />;
	if (step.tool === STOP) return <OctagonX size={14} aria-hidden="true" />;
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
			{canUndo(step) ?
				<div className="step-actions">
					{step.change ?
						<button type="button" className="btn btn-ghost" onClick={() => actions.onOpenFile(step.change!.path)}>
							<Eye size={14} aria-hidden="true" /> Open
						</button>
					:	null}
					<button type="button" className="btn btn-ghost" disabled={isWorking} onClick={() => actions.onUndo(step.id)}>
						<Undo2 size={14} aria-hidden="true" /> Undo
					</button>
				</div>
			:	null}
		</details>
	);
}

const files = (count: number) => (count === 1 ? "a file" : `${count} files`);

/** "Read 3 files, changed a file" */
function inShort(steps: ChatStep[]): string {
	const done = steps.filter((step) => step.status === "done");
	const count = (is: (step: ChatStep) => boolean) => done.filter(is).length;
	const read = count((step) => step.tool === "read_file");
	const searched = count((step) => step.tool.startsWith("search"));
	const made = count((step) => step.change?.isNew === true);
	const changed = count((step) => step.change?.isNew === false);
	const browsed = count((step) => BROWSING.has(step.tool));
	const looked = count((step) => step.tool === "look_at_computer");
	const remembered = count((step) => MEMORY.has(step.tool));
	const cleanedLoudio = count((step) => step.tool === CLEAN_LOUDIO);
	const cleanedComputer = count((step) => step.tool === CLEAN_COMPUTER);
	const closed = count((step) => step.tool === STOP);
	const other = done.length - read - searched - made - changed - browsed - looked - remembered - cleanedLoudio - cleanedComputer - closed;
	const undone = steps.filter((step) => step.status === "undone").length;
	const missed = steps.length - done.length - undone;
	const parts = [
		read && `read ${files(read)}`,
		searched && (searched === 1 ? "searched" : `searched ${searched} times`),
		made && `made ${files(made)}`,
		changed && `changed ${files(changed)}`,
		browsed && "used the browser",
		looked && "looked at the computer",
		remembered && "changed the memory",
		cleanedLoudio && "cleaned Loudio's files",
		cleanedComputer && "cleaned the computer",
		closed && (closed === 1 ? "closed a program" : "closed programs"),
		other && (other === 1 ? "took a step" : `took ${other} steps`),
		undone && `${undone} undone`,
		missed && `${missed} did not go through`,
	].filter(Boolean);
	const text = parts.join(", ");
	return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Steps that followed each other: one line, or each of them when opened. */
export function FoldedSteps({ steps, actions, isWorking }: { steps: ChatStep[]; actions: StepActions; isWorking: boolean }) {
	const [isOpen, setIsOpen] = useState<boolean>(false);
	if (steps.length === 1) return <EndedStep step={steps[0]} actions={actions} isWorking={isWorking} />;
	const changes = steps.flatMap((step) => (step.change && step.status === "done" ? [step.change.diff] : []));
	return (
		<div className="steps">
			<button type="button" className="steps-line" aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)}>
				<span>{inShort(steps)}</span>
				{changes.length > 0 ?
					<Counts diffs={changes} />
				:	null}
				<ChevronRight size={13} className="step-arrow" aria-hidden="true" />
			</button>
			{isOpen ?
				<div className="steps-all">
					{steps.map((step) => (
						<EndedStep key={step.id} step={step} actions={actions} isWorking={isWorking} />
					))}
				</div>
			:	null}
		</div>
	);
}

/** What the model thought before it answered: one line that opens to read it.
 *  `since` while it is still thinking. */
export function ThoughtLine({ text, ms, since }: { text: string; ms?: number; since?: number }) {
	const [isOpen, setIsOpen] = useState<boolean>(false);
	const [now, setNow] = useState<number>(() => Date.now());
	useEffect(() => {
		if (since === undefined) return;
		const timer = window.setInterval(() => setNow(Date.now()), 1000);
		return () => window.clearInterval(timer);
	}, [since]);
	return (
		<div className="steps">
			<button type="button" className="steps-line" aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)}>
				{since === undefined ?
					<span>{ms === undefined ? "Thought" : `Thought for ${lasted(ms)}`}</span>
				:	<>
						<span className="busy-ring" aria-hidden="true" />
						<span role="status">Thinking…</span>
						<span className="busy-time" aria-hidden="true">
							{lasted(now - since)}
						</span>
					</>
				}
				<ChevronRight size={13} className="step-arrow" aria-hidden="true" />
			</button>
			{isOpen ?
				<div className="thought">
					<RichText text={text} />
				</div>
			:	null}
		</div>
	);
}

/** What was done so far for the message being answered, and what is going on. */
export function LiveSteps({ steps, doing, since }: { steps: ChatStep[]; doing: string; since: number }) {
	const [now, setNow] = useState<number>(() => Date.now());
	useEffect(() => {
		const timer = window.setInterval(() => setNow(Date.now()), 1000);
		return () => window.clearInterval(timer);
	}, []);

	const busy = (
		<p className="talk-busy" role="status">
			<span className="busy-ring" aria-hidden="true" />
			{doing}
			<span className="busy-time" aria-hidden="true">
				{lasted(now - since)}
			</span>
		</p>
	);
	if (steps.length === 0) return busy;
	return (
		<section className="live-steps" aria-label="Progress">
			<ul>
				{steps.map((step) => (
					<li key={step.id}>
						{step.status === "done" ?
							<CircleCheck size={15} aria-hidden="true" />
						:	<StepIcon step={step} />}
						<span>{step.label}</span>
						{step.change && step.status === "done" ?
							<DiffCount change={step.change} />
						:	null}
						{ENDED[step.status] ?
							<em>{ENDED[step.status]}</em>
						:	null}
					</li>
				))}
			</ul>
			{busy}
		</section>
	);
}
