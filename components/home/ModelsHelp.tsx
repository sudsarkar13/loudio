"use client";

import { useCallback, useEffect, useState } from "react";
import { Trash2 } from "lucide-react";

import { deleteModel, getModelsInfo, installModel } from "@/lib/tauri";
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

/** Download, download again, or delete one model. */
function ModelActions({ model, onChanged }: { model: ModelInfo; onChanged: () => void }) {
	const [busy, setBusy] = useState<"installing" | "deleting" | null>(null);
	const [confirming, setConfirming] = useState<boolean>(false);
	const [problem, setProblem] = useState<string | null>(null);

	const run = (kind: "installing" | "deleting", action: () => Promise<void>) => {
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
				{busy === "installing" ? "Downloading…" : "Deleting…"}
			</p>
		);
	}
	return (
		<>
			<div className="btn-row">
				{model.canInstall ?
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

/** The models on this computer, with Download, Download again and Delete. */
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
			<section className="setting-group">
				<h3>Models on this computer</h3>
				{models === null ?
					<p className="page-note">Looking…</p>
				:	<div className="help-models">
						{models.map((model) => (
							<article key={model.id} className="help-model">
								<header>
									<strong>{model.name}</strong>
									<span className="chip chip-quiet">{model.role}</span>
									{model.inUse ?
										<span className="chip">In use</span>
									:	null}
								</header>
								<p>{model.detail}</p>
								<p className="muted help-model-meta">
									{model.installed ?
										`Installed · ${formatBytes(model.bytes)}`
									:	`Not downloaded${model.bytes ? ` · ${formatBytes(model.bytes)} to download` : ""}`}
								</p>
								{model.location ?
									<code className="help-model-path">{model.location}</code>
								:	null}
								<ModelActions model={model} onChanged={refresh} />
							</article>
						))}
					</div>
				}
			</section>

			<section className="setting-group">
				<h3>Good to know</h3>
				<div className="setting-card help-notes">
					<p>
						Everything above runs on this computer. Nothing you say is uploaded, and
						there is no account. The internet is used only to download models and check
						for updates.
					</p>
					<p>
						Bigger speech models are more accurate and slower. Change the model in
						Speech; the new one downloads the first time it is used.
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
