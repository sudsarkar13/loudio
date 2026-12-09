"use client";

import { useCallback, useEffect, useState, type Dispatch, type SetStateAction } from "react";

import { PageHeader } from "@/components/home/parts";
import type { UseHistoryResult } from "@/components/home/useHistory";
import { useRewrite, type UseRewriteResult } from "@/components/home/useRewrite";
import { previewTones } from "@/lib/tauri";
import type { RewriteProgress, ToneAttempt, TonePreview } from "@/lib/tauri/types";
import type { AppSettings, CleanupLevel } from "@/lib/types";

interface TonePageProps {
	settings: AppSettings;
	setSettings: Dispatch<SetStateAction<AppSettings>>;
	history: UseHistoryResult;
	hasDictation: boolean;
}

interface Level {
	id: CleanupLevel;
	title: string;
	summary: string;
	rewrites: boolean;
}

const LEVELS: Level[] = [
	{ id: "exact", title: "Exact", summary: "What the speech engine heard, word for word.", rewrites: false },
	{
		id: "light",
		title: "Light",
		summary: "Takes out “um”, “uh” and repeated words. Rewords nothing.",
		rewrites: false,
	},
	{
		id: "clearer",
		title: "Clearer",
		summary: "Fixes grammar, applies your “no wait” corrections, splits run-ons.",
		rewrites: true,
	},
	{
		id: "shorter",
		title: "Shorter",
		summary: "Says the same thing in fewer words.",
		rewrites: true,
	},
];

/** A real dictation's habits: filler, a repeat, a correction, a time and a name. */
const SAMPLE =
	"um so can you send me the the report by uh friday afternoon, no wait, thursday morning at 10, and copy priya on it thanks";

function resultFor(preview: TonePreview | null, id: CleanupLevel): ToneAttempt | null {
	if (!preview) return null;
	switch (id) {
		case "exact":
			return { outcome: "ok", text: preview.exact, millis: 0 };
		case "light":
			return { outcome: "ok", text: preview.light, millis: 0 };
		case "clearer":
			return preview.clearer;
		case "shorter":
			return preview.shorter;
	}
}

function noteFor(attempt: ToneAttempt, isReady: boolean): string {
	switch (attempt.outcome) {
		case "ok":
			return attempt.millis > 0 ? `Rewritten in ${(attempt.millis / 1000).toFixed(1)} s` : "Instant";
		case "rejected":
			return "The model's answer strayed from what was said, so Light's text would be typed instead.";
		case "short":
			return "Too short to rewrite; Light's text would be typed.";
		case "unavailable":
			return isReady ? "The rewrite model did not answer." : "Set up the rewrite model below to see this.";
	}
}

export function TonePage({ settings, setSettings, history, hasDictation }: TonePageProps) {
	const rewrite = useRewrite();
	const [text, setText] = useState<string>(SAMPLE);
	const [preview, setPreview] = useState<TonePreview | null>(null);
	const [isComparing, setIsComparing] = useState<boolean>(false);

	const compare = useCallback(async (words: string): Promise<void> => {
		if (!words.trim()) return;
		setIsComparing(true);
		try {
			setPreview(await previewTones(words));
		} finally {
			setIsComparing(false);
		}
	}, []);

	// The cards show real results for the sample as soon as the page opens.
	useEffect(() => {
		void compare(SAMPLE);
	}, [compare, rewrite.isReady]);

	const choose = (id: CleanupLevel) =>
		setSettings((prev) => ({ ...prev, cleanupLevel: id }));
	const latest = history.entries[0]?.text;

	return (
		<div className="app-page">
			<PageHeader title="Tone" />
			<p className="page-lead">
				{hasDictation ?
					"How Loudio tidies what you say before typing it, everywhere you dictate."
				:	"How Loudio tidies the text of the files you transcribe."}{" "}
				Every example below is real output from this computer.
			</p>

			<div className="level-grid" role="radiogroup" aria-label="Tone">
				{LEVELS.map((level) => {
					const available = !level.rewrites || rewrite.isReady;
					const selected = settings.cleanupLevel === level.id;
					const result = resultFor(preview, level.id);
					return (
						<button
							key={level.id}
							type="button"
							role="radio"
							aria-checked={selected}
							disabled={!available}
							className={selected ? "level-card level-card-selected" : "level-card"}
							onClick={() => choose(level.id)}>
							<span className="level-card-title">
								{level.title}
								{selected ?
									<span className="chip level-card-chosen">In use</span>
								:	null}
								{level.rewrites ?
									<span className="chip chip-quiet">
										{available ? "Local model" : "Needs the rewrite model"}
									</span>
								:	null}
							</span>
							<span className="level-card-summary">{level.summary}</span>
							<span className="level-card-example">
								{isComparing && !result ?
									<span className="muted">Working…</span>
								: result?.text ?
									result.text
								: result ?
									<span className="muted">{noteFor(result, rewrite.isReady)}</span>
								:	null}
							</span>
						</button>
					);
				})}
			</div>

			{rewrite.isReady ? null : <RewriteSetup rewrite={rewrite} />}

			<section className="tone-compare">
				<div className="section-heading">
					<h2>Compare on your own words</h2>
					<div className="tone-compare-actions">
						{latest ?
							<button type="button" className="btn btn-ghost" onClick={() => setText(latest)}>
								{hasDictation ? "Use my last dictation" : "Use my latest text"}
							</button>
						:	null}
						<button
							type="button"
							className="btn btn-primary"
							disabled={isComparing || !text.trim()}
							onClick={() => void compare(text)}>
							{isComparing ? "Comparing…" : "Compare"}
						</button>
					</div>
				</div>
				<textarea
					className="textarea field tone-compare-input"
					rows={3}
					value={text}
					aria-label="Words to compare"
					onChange={(event) => setText(event.target.value)}
				/>
				{preview ?
					<div className="tone-compare-grid">
						{LEVELS.map((level) => {
							const result = resultFor(preview, level.id);
							if (!result) return null;
							return (
								<article key={level.id} className="tone-result">
									<header>
										<strong>{level.title}</strong>
										<span className="muted">{noteFor(result, rewrite.isReady)}</span>
									</header>
									<p>{result.text ?? "—"}</p>
								</article>
							);
						})}
					</div>
				:	null}
				<p className="page-note">
					Clearer and Shorter run a small language model on this computer. Nothing is
					uploaded. Each rewrite is checked against what you said, and if it adds,
					drops or changes too much, Light&apos;s text is {hasDictation ? "typed" : "used"} instead.
				</p>
			</section>
		</div>
	);
}

function ProgressLine({ progress }: { progress: RewriteProgress | null }) {
	if (!progress) return null;
	return (
		<div
			className={
				progress.percent === null || progress.done ?
					"readiness-progress readiness-progress-ongoing"
				:	"readiness-progress"
			}
			aria-live="polite">
			{progress.done ? null : (
				<div className="readiness-progress-track">
					<div
						className="readiness-progress-bar"
						style={{ width: `${progress.percent ?? 0}%` }}
					/>
					<span className="readiness-progress-shimmer" aria-hidden="true" />
				</div>
			)}
			<span className="readiness-progress-text">
				{progress.percent !== null && !progress.done ?
					<span className="readiness-progress-percent">{progress.percent}%</span>
				:	null}
				<span className={progress.error ? "readiness-progress-message setting-problem" : "readiness-progress-message"}>
					{progress.message}
				</span>
			</span>
		</div>
	);
}

function RewriteSetup({ rewrite }: { rewrite: UseRewriteResult }) {
	const status = rewrite.status;
	if (!status) return null;
	const sizeGb = (status.modelBytes / 1e9).toFixed(1);

	return (
		<section className="setting-card tone-setup">
			<div className="setting-row">
				<div>
					<strong>Rewrite engine (llama.cpp)</strong>
					<p className="muted">
						{status.engineReady ?
							"Installed and working."
						: status.engineBroken ?
							"Installed, but it no longer starts. Reinstalling fixes this."
						: status.canInstallEngine ?
							"Runs the rewrite model. Installed with your package manager."
						:	status.manualCommand}
					</p>
					<ProgressLine progress={rewrite.engineProgress} />
				</div>
				{!status.engineReady && status.canInstallEngine ?
					<button
						type="button"
						className="btn btn-primary"
						disabled={rewrite.isInstalling}
						onClick={() => void rewrite.installEngine()}>
						{rewrite.isInstalling ? "Installing…" : status.engineBroken ? "Repair" : "Install"}
					</button>
				:	null}
			</div>
			<div className="setting-row">
				<div>
					<strong>Rewrite model (Qwen2.5 1.5B)</strong>
					<p className="muted">
						{status.modelReady ?
							"Downloaded."
						:	`A one-time ${sizeGb} GB download. It adds one to three seconds to a dictation and uses about 1.2 GB of memory while a rewriting tone is chosen.`}
					</p>
					<ProgressLine progress={rewrite.modelProgress} />
				</div>
				{status.modelReady ? null : (
					<button
						type="button"
						className="btn btn-primary"
						disabled={rewrite.isDownloading}
						onClick={() => void rewrite.downloadModel()}>
						{rewrite.isDownloading ? "Downloading…" : `Download ${sizeGb} GB`}
					</button>
				)}
			</div>
		</section>
	);
}
