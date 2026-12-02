"use client";

import { useEffect, useState } from "react";

import { getModelsInfo } from "@/lib/tauri";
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

/** What the models are, what they cost, and how a dictation uses them. */
export function ModelsHelp() {
	const [models, setModels] = useState<ModelInfo[] | null>(null);

	useEffect(() => {
		void getModelsInfo()
			.then(setModels)
			.catch(() => setModels([]));
	}, []);

	return (
		<div className="help">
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

			<section className="setting-group">
				<h3>Models on this computer</h3>
				{models === null ?
					<p className="page-note">Looking…</p>
				:	<div className="help-models">
						{models.map((model) => (
							<article key={model.name} className="help-model">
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
						A model can be deleted from its folder to free space; Loudio downloads it
						again when it is next needed.
					</p>
				</div>
			</section>
		</div>
	);
}
