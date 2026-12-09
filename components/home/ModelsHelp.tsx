"use client";

import { useCallback, useEffect, useState } from "react";
import { Trash2 } from "lucide-react";

import { deleteModel, getModelsInfo, installModel, useModel } from "@/lib/tauri";
import type { ModelInfo } from "@/lib/tauri/types";

function formatBytes(bytes: number | null): string {
	if (bytes === null || bytes <= 0) return "";
	if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
	return `${Math.round(bytes / 1e6)} MB`;
}

/** The steps every dictation goes through, in order. */
const STEPS: Array<{ title: string; detail: string }> = [
	{
		title: "Listen",
		detail: "Your microphone is recorded while you hold the key, at 16 kHz, on this computer.",
	},
	{
		title: "Split into phrases",
		detail: "With Auto Detect, the recording is cut at your pauses, so each phrase keeps its own language.",
	},
	{
		title: "Speech to text",
		detail: "A Whisper model turns each phrase into words. Your Dictionary is given to it as a hint, so names come out right.",
	},
	{
		title: "Corrections",
		detail: "Words you have taught Loudio are replaced, and labels such as [BLANK_AUDIO] are removed.",
	},
	{
		title: "Tone",
		detail: "Light removes “um” and repeats; Clearer and Shorter use the rewrite model, checked against your words.",
	},
	{
		title: "Snippets, then typing",
		detail: "Saved snippets are expanded, and the text is typed where your cursor is, with a space if needed.",
	},
];

/** What deleting a model means, said before it is deleted. */
function deleteLabel(model: ModelInfo): string {
	if (model.id.startsWith("whisper:") && model.inUse) return "Delete (downloads again when you dictate)";
	return "Delete from this computer";
}

/** How a model suits this computer, in words. */
const FIT: Record<ModelInfo["fit"], string | null> = {
	good: "Runs well here",
	slow: "May be slow here",
	"too-big": "Too big for this computer",
	"no-space": "Not enough disk space",
	unknown: null,
};

/** Use this, download, download again, or delete one model. */
function ModelActions({ model, onChanged }: { model: ModelInfo; onChanged: () => void }) {
	const [busy, setBusy] = useState<"installing" | "deleting" | "switching" | null>(null);
	const [confirming, setConfirming] = useState<boolean>(false);
	const [problem, setProblem] = useState<string | null>(null);

	const run = (kind: "installing" | "deleting" | "switching", action: () => Promise<void>) => {
		setBusy(kind);
		setProblem(null);
		void action()
			.catch((failure) => setProblem(String(failure)))
			.finally(() => {
				setBusy(null);
				setConfirming(false);
				onChanged();
			});
	};

	if (busy) {
		return (
			<p className="muted help-model-meta">
				{busy === "installing" ? "Downloading…"
				: busy === "switching" ? "Downloading and switching…"
				: "Deleting…"}
			</p>
		);
	}
	return (
		<>
			<div className="btn-row">
				{model.canUse && !model.inUse ?
					<button
						type="button"
						className="btn btn-primary"
						disabled={!model.installed && (model.fit === "no-space" || !model.canInstall)}
						onClick={() =>
							run("switching", async () => {
								// Downloaded first, so the switch never leaves Loudio without a model.
								if (!model.installed) await installModel(model.id);
								await useModel(model.id);
							})
						}>
						Use this
					</button>
				:	null}
				{model.canInstall && !(model.canUse && !model.installed) ?
					<button
						type="button"
						className="btn btn-ghost"
						onClick={() =>
							run("installing", async () => {
								// Again: delete first, so a damaged file is replaced.
								if (model.installed) await deleteModel(model.id);
								await installModel(model.id);
							})
						}>
						{model.installed ? "Download again" : "Download"}
					</button>
				:	null}
				{model.installed ?
					confirming ?
						<>
							<button
								type="button"
								className="btn btn-danger"
								onClick={() => run("deleting", () => deleteModel(model.id))}>
								{deleteLabel(model)}
							</button>
							<button type="button" className="btn btn-ghost" onClick={() => setConfirming(false)}>
								Keep
							</button>
						</>
					:	<button type="button" className="btn btn-ghost" onClick={() => setConfirming(true)}>
							<Trash2 size={14} aria-hidden="true" /> Delete
						</button>

				:	null}
			</div>
			{problem ?
				<p className="muted help-model-meta" role="alert">
					{problem}
				</p>
			:	null}
		</>
	);
}

/** The steps every dictation goes through, as a numbered list. */
export function DictationSteps() {
	return (
		<section className="setting-group">
			<h3>How a dictation becomes text</h3>
			<ol className="setting-card help-steps">
				{STEPS.map((step) => (
					<li key={step.title}>
						<strong>{step.title}</strong>
						<span className="muted">{step.detail}</span>
					</li>
				))}
			</ol>
		</section>
	);
}

/** One model's card. */
function ModelCard({ model, onChanged }: { model: ModelInfo; onChanged: () => void }) {
	const fit = FIT[model.fit];
	return (
		<article className="help-model">
			<header>
				<strong>{model.name}</strong>
				{model.inUse ?
					<span className="chip">In use</span>
				:	null}
				{fit && model.canUse ?
					<span className={`chip chip-quiet model-fit model-fit-${model.fit}`}>{fit}</span>
				:	null}
			</header>
			<p>{model.detail}</p>
			<p className="muted help-model-meta">
				{model.installed ?
					`On this computer · ${formatBytes(model.bytes)}`
				:	`Not downloaded${model.bytes ? ` · ${formatBytes(model.bytes)} to download` : ""}`}
			</p>
			{model.location ?
				<code className="help-model-path">{model.location}</code>
			:	null}
			<ModelActions model={model} onChanged={onChanged} />
		</article>
	);
}

const GROUPS: Array<{ kind: ModelInfo["kind"][]; title: string; note: string }> = [
	{
		kind: ["speech"],
		title: "Speech to text",
		note: "One is used at a time. Bigger is more accurate and slower; “.en” models are for English only.",
	},
	{
		kind: ["rewrite"],
		title: "Rewriting",
		note: "One is used at a time, for Clearer, Shorter, punctuation, editing by voice and summaries.",
	},
	{ kind: ["speakers", "translation"], title: "Other models", note: "Used only by the features named." },
];

/** Every model on offer: how each suits this computer, and Use this,
 *  Download, Download again and Delete. */
export function ModelsHelp() {
	const [models, setModels] = useState<ModelInfo[] | null>(null);

	const refresh = useCallback(() => {
		void getModelsInfo()
			.then(setModels)
			.catch(() => setModels([]));
	}, []);
	useEffect(refresh, [refresh]);

	return (
		<div className="help">
			{models === null ?
				<p className="page-note">Looking…</p>
			:	GROUPS.map((group) => {
					const shown = models.filter((model) => group.kind.includes(model.kind));
					if (shown.length === 0) return null;
					return (
						<section key={group.title} className="setting-group">
							<h3>{group.title}</h3>
							<p className="page-note">{group.note}</p>
							<div className="help-models">
								{shown.map((model) => (
									<ModelCard key={model.id} model={model} onChanged={refresh} />
								))}
							</div>
						</section>
					);
				})
			}

			<section className="setting-group">
				<h3>Good to know</h3>
				<div className="setting-card help-notes">
					<p>
						Everything above runs on this computer. Nothing you say is uploaded, and
						there is no account. The internet is used only to download models and check
						for updates.
					</p>
					<p>
						“Runs well”, “May be slow” and “Too big” compare each model with this
						computer’s memory; a model in use takes about its size again in memory.
					</p>
					<p>
						Delete a model to free space when you are not using Loudio. The speech model
						downloads again by itself the next time you dictate; the others can be
						downloaded again here.
					</p>
				</div>
			</section>
		</div>
	);
}
