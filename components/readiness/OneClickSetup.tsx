"use client";

import { useRef, useState } from "react";
import { CheckCircle2, Download, Loader2 } from "lucide-react";

import type { SystemReadinessWizard } from "@/components/transcription-studio/hooks/useSystemReadinessWizard";
import type { SetupOffer } from "@/lib/tauri/types";

/** What each part is for, in a few words. */
const PURPOSE: Record<string, string> = {
	"whisper-cpp": "Turns speech into text",
	ffmpeg: "Reads every kind of audio file",
	"speech-model": "Knows the words and languages",
};

const megabytes = (bytes: number): string => `${Math.round(bytes / 1e6)} MB`;

interface OneClickSetupProps {
	wizard: SystemReadinessWizard;
	offer: SetupOffer;
	onNotNow: () => void;
}

/** Gets everything Loudio needs with one button, on a computer that has none of it. */
export function OneClickSetup({ wizard, offer, onNotNow }: OneClickSetupProps) {
	const { report, stage, installingId, progressById, setupIds, setUp } = wizard;
	const [chosen, setChosen] = useState<string | null>(null);
	const heading = useRef<HTMLHeadingElement>(null);

	const isRunning = setupIds.length > 0;
	const model = chosen ?? offer.model;
	const modelBytes = offer.models.find((one) => one.id === model)?.bytes ?? 0;
	const bytesOf = (id: string): number =>
		id === "speech-model" ? modelBytes : (offer.tools[id] ?? 0);
	const required = (report?.items ?? []).filter((item) => item.severity === "required");
	const isReady = (id: string): boolean =>
		required.some((item) => item.id === id && item.state === "installed");

	// While it runs: every part of this setup, those already done included.
	const parts = isRunning ? setupIds : required.map((item) => item.id).filter((id) => !isReady(id));
	const total = parts.reduce((sum, id) => sum + bytesOf(id), 0);
	const arrived = parts.reduce((sum, id) => {
		if (isReady(id)) return sum + bytesOf(id);
		const progress = id === installingId ? progressById[id] : undefined;
		return progress ? sum + (bytesOf(id) * progress.percent) / 100 : sum;
	}, 0);
	const percent = total > 0 ? Math.min(99, Math.floor((arrived / total) * 100)) : 0;
	const now = installingId ? required.find((item) => item.id === installingId) : undefined;
	const problem = isRunning ? undefined : parts.map((id) => progressById[id]).find((one) => one?.error);
	const needsModel = required.some((item) => item.id === "speech-model" && item.state !== "installed");

	const start = (): void => {
		// The button that was pressed goes away.
		heading.current?.focus();
		void setUp(parts, needsModel ? model : null);
	};

	return (
		<section className="setting-card setup-card">
			<h2 ref={heading} tabIndex={-1}>{isRunning ? "Setting up Loudio" : "Set up Loudio"}</h2>
			<p className="muted">
				{isRunning ?
					"Loudio opens by itself when this is done."
				:	"One click gets what Loudio needs and turns dictation on. It all goes into Loudio's own folder, and nothing else on this computer changes."}
			</p>

			<ul className="setup-parts">
				{parts.map((id) => (
					<li key={id}>
						{isReady(id) ?
							<CheckCircle2 size={16} className="setup-part-done" aria-label="Done" />
						: id === installingId ?
							<Loader2 size={16} className="rw-spin" aria-label="In progress" />
						:	<Download size={16} aria-hidden="true" />}
						<span>
							<strong>{required.find((item) => item.id === id)?.name ?? id}</strong>
							<span className="muted"> · {PURPOSE[id]}</span>
						</span>
						<span className="muted">{megabytes(bytesOf(id))}</span>
					</li>
				))}
			</ul>

			{needsModel && !isRunning ?
				<div className="level-grid setup-models" role="radiogroup" aria-label="Speech model">
					{offer.models.map((one) => (
						<button
							key={one.id}
							type="button"
							role="radio"
							aria-checked={one.id === model}
							className={one.id === model ? "level-card level-card-selected" : "level-card"}
							onClick={() => setChosen(one.id)}>
							<span className="level-card-title">
								{one.id.charAt(0).toUpperCase() + one.id.slice(1)}
								{one.id === offer.model ?
									<span className="chip level-card-chosen">Suggested</span>
								:	null}
							</span>
							<span className="level-card-summary">
								{megabytes(one.bytes)}. {one.detail}
							</span>
						</button>
					))}
				</div>
			:	null}

			{isRunning ?
				<div className="readiness-progress" aria-live="polite">
					<div className="readiness-progress-track">
						<div className="readiness-progress-bar" style={{ width: `${percent}%` }} />
						<span className="readiness-progress-shimmer" aria-hidden="true" />
					</div>
					<span className="readiness-progress-text">
						<span className="readiness-progress-percent">{percent}%</span>
						<span className="readiness-progress-message">
							{now ? `${now.name}: ${progressById[now.id]?.message ?? "Starting…"}` : "Checking…"}
						</span>
					</span>
				</div>
			:	<>
					{problem ?
						<p className="readiness-card-error" role="alert">
							{problem.message}
						</p>
					:	null}
					<div className="setup-actions">
						<button type="button" className="btn btn-primary" autoFocus disabled={stage === "detecting"} onClick={start}>
							{problem ? "Try again" : `Set up Loudio (${megabytes(total)})`}
						</button>
						<button type="button" className="btn btn-ghost" onClick={onNotNow}>
							Not now
						</button>
					</div>
					{needsModel ?
						<p className="muted">You can add other models at any time, on the Models page.</p>
					:	null}
				</>
			}
		</section>
	);
}
