"use client";

import { useCallback, useEffect, useState, type ReactNode } from "react";
import { ChevronRight, Eye, Mic, Trash2, Type, type LucideIcon } from "lucide-react";

import { openAllowedLink } from "@/components/home/AboutLoudio";
import { ModelScoreboard } from "@/components/home/ModelScoreboard";
import { ReadAloudVoices } from "@/components/home/ReadAloudVoices";
import { comesWithModel, ProgressLine, RewriteEngineRow } from "@/components/home/RewriteEngine";
import { useDownloads } from "@/components/home/useDownloads";
import { useRewrite } from "@/components/home/useRewrite";
import {
	cancelModelDownload,
	deleteModel,
	getDeviceInfo,
	getModelsInfo,
	installModel,
	pauseModelDownload,
	useModel,
} from "@/lib/tauri";
import type { DeviceInfo, ModelCapability, ModelDownload, ModelInfo } from "@/lib/tauri/types";

function formatBytes(bytes: number | null): string {
	if (bytes === null || bytes <= 0) return "";
	if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
	return `${Math.round(bytes / 1e6)} MB`;
}

/** Memory as the computer's maker counts it: 8 GB is 8 × 1024³ bytes. */
function formatMemory(bytes: number | null): string {
	if (bytes === null || bytes <= 0) return "";
	const gib = bytes / 1024 ** 3;
	if (gib >= 1) return `${gib >= 10 ? Math.round(gib) : gib.toFixed(1).replace(/\.0$/, "")} GB`;
	return `${Math.round(bytes / 1024 ** 2)} MB`;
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

/** The same for a transcribed file, where Loudio cannot type into other apps:
 *  only the first and last steps differ. */
const FILE_STEPS: typeof STEPS = [
	{ title: "Read the file", detail: "Its sound is converted to 16 kHz, on this computer." },
	...STEPS.slice(1, -1),
	{ title: "Snippets, then History", detail: "Saved snippets are expanded, and the text is saved in History." },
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

function percentOf(download: ModelDownload, model: ModelInfo): number {
	const total = download.total || model.bytes || 0;
	return total ? Math.min(99, Math.floor((download.received * 100) / total)) : 0;
}

/** Throws away what a download has received, after asking. */
function DiscardDownload({ id, label }: { id: string; label: string }) {
	const [confirming, setConfirming] = useState<boolean>(false);
	const [problem, setProblem] = useState<string | null>(null);

	if (!confirming) {
		return (
			<button type="button" className="btn btn-ghost" onClick={() => setConfirming(true)}>
				{label}
			</button>
		);
	}
	return (
		<>
			<button
				type="button"
				className="btn btn-danger"
				onClick={() => {
					setProblem(null);
					void cancelModelDownload(id)
						.catch((failure) => setProblem(String(failure)))
						.finally(() => setConfirming(false));
				}}>
				Discard
			</button>
			<button type="button" className="btn btn-ghost" onClick={() => setConfirming(false)}>
				Keep
			</button>
			{problem ?
				<p className="help-model-meta model-error" role="alert">
					{problem}
				</p>
			:	null}
		</>
	);
}

/** A running download: how far it has got, Pause and Cancel. */
function Downloading({ download, model }: { download: ModelDownload; model: ModelInfo }) {
	const total = download.total || model.bytes;
	return (
		<div className="model-download">
			<ProgressLine
				progress={{
					message: `${formatBytes(download.received) || "0 MB"} of ${formatBytes(total)}`,
					percent: percentOf(download, model),
					done: false,
					error: false,
				}}
			/>
			<button
				type="button"
				className="btn btn-ghost"
				onClick={() => void pauseModelDownload(download.id)}>
				Pause
			</button>
			<DiscardDownload id={download.id} label="Cancel" />
		</div>
	);
}

/** Download, Pause, Resume, Use this, Download again or Delete for one model. Use
 *  this only picks a model that is already here. */
function ModelActions({
	model,
	download,
	onChanged,
}: {
	model: ModelInfo;
	download: ModelDownload | undefined;
	onChanged: () => void;
}) {
	const [busy, setBusy] = useState<"installing" | "deleting" | "switching" | null>(null);
	const [confirming, setConfirming] = useState<boolean>(false);
	const [problem, setProblem] = useState<string | null>(null);

	const run = (kind: "installing" | "deleting" | "switching", action: () => Promise<void>) => {
		setBusy(kind);
		setProblem(null);
		void action()
			.catch((failure) => {
				// Pausing ends the download, but nothing went wrong.
				if (!String(failure).includes("Paused.")) setProblem(String(failure));
			})
			.finally(() => {
				setBusy(null);
				setConfirming(false);
				onChanged();
			});
	};

	if (download?.running) return <Downloading download={download} model={model} />;
	const paused = download !== undefined;

	if (busy) {
		return (
			<p className="muted help-model-meta">
				{busy === "installing" ? "Downloading…"
				: busy === "switching" ? "Switching…"
				: "Deleting…"}
			</p>
		);
	}
	return (
		<>
			<div className="btn-row">
				{paused ?
					<button
						type="button"
						className="btn btn-primary"
						onClick={() => run("installing", () => installModel(model.id))}>
						Resume download
					</button>
				:	null}
				{paused ? <DiscardDownload id={download.id} label="Remove download" /> : null}
				{!paused && model.canInstall && !model.installed ?
					<button
						type="button"
						className="btn btn-primary"
						disabled={model.fit === "no-space"}
						onClick={() => run("installing", () => installModel(model.id))}>
						Download
					</button>
				:	null}
				{!paused && model.installed && model.canUse && !model.inUse ?
					<button
						type="button"
						className="btn btn-primary"
						onClick={() => run("switching", () => useModel(model.id))}>
						Use this
					</button>
				:	null}
				{!paused && model.installed && model.canInstall ?
					<button
						type="button"
						className="btn btn-ghost"
						onClick={() =>
							run("installing", async () => {
								// Delete first, so a damaged file is replaced.
								await deleteModel(model.id);
								await installModel(model.id);
							})
						}>
						Download again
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
				<p className="help-model-meta model-error" role="alert">
					{problem}
				</p>
			:	null}
		</>
	);
}

/** The steps every dictation goes through, as a numbered list. */
export function DictationSteps({ hasDictation }: { hasDictation: boolean }) {
	return (
		<section className="setting-group">
			<h3>How {hasDictation ? "a dictation" : "a file"} becomes text</h3>
			<ol className="setting-card help-steps">
				{(hasDictation ? STEPS : FILE_STEPS).map((step) => (
					<li key={step.title}>
						<strong>{step.title}</strong>
						<span className="muted">{step.detail}</span>
					</li>
				))}
			</ol>
		</section>
	);
}

/** One fact in a model's details, when it is known. */
/** What a model can take in, in the order they are listed. Add one here when a model that does it is added. */
const CAPABILITIES: Array<{ id: ModelCapability; label: string; hint: string; Icon: LucideIcon }> = [
	{ id: "audio", label: "Speech", hint: "Hears spoken audio", Icon: Mic },
	{ id: "text", label: "Text", hint: "Reads and writes text", Icon: Type },
	{ id: "vision", label: "Vision", hint: "Reads images", Icon: Eye },
];

function Capabilities({ supported }: { supported: ModelCapability[] }) {
	return (
		<span className="model-capabilities">
			{CAPABILITIES.filter(({ id }) => supported.includes(id)).map(({ id, label, hint, Icon }) => (
				<span key={id} className={`capability capability-${id}`} title={hint}>
					<Icon size={13} aria-hidden="true" />
					{label}
				</span>
			))}
		</span>
	);
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
	if (children === null || children === "") return null;
	return (
		<div>
			<dt>{label}</dt>
			<dd>{children}</dd>
		</div>
	);
}

/** A model's row in the table, and its details below it when opened. */
function ModelRow({
	model,
	download,
	open,
	onToggle,
	onChanged,
}: {
	model: ModelInfo;
	download: ModelDownload | undefined;
	open: boolean;
	onToggle: () => void;
	onChanged: () => void;
}) {
	const fit = FIT[model.fit];
	return (
		<>
			<tr className={open ? "model-row model-row-open" : "model-row"} onClick={onToggle}>
				<td>
					<button
						type="button"
						className="model-row-name"
						aria-expanded={open}
						onClick={(event) => {
							event.stopPropagation();
							onToggle();
						}}>
						<ChevronRight size={14} className="model-row-chevron" aria-hidden="true" />
						<strong>{model.name}</strong>
					</button>
					<span className="model-row-chips">
						{model.inUse ?
							<span className="chip">In use</span>
						:	null}
						{model.recommended ?
							<span className="chip chip-quiet model-fit-good">Suggested</span>
						:	null}
					</span>
				</td>
				<td>
					<Capabilities supported={model.facts.capabilities} />
				</td>
				<td>{formatBytes(model.bytes) || "—"}</td>
				<td>{formatMemory(model.memoryNeeded) || "—"}</td>
				<td>
					{fit && model.canUse ?
						<span className={`model-fit model-fit-${model.fit}`}>{fit}</span>
					:	<span className="muted">—</span>}
				</td>
				<td className="muted">
					{download ?
						`${download.running ? "Downloading" : "Paused at"} ${percentOf(download, model)}%`
					: model.installed ?
						"Downloaded"
					:	"Not downloaded"}
				</td>
			</tr>
			{open ?
				<tr className="model-details">
					<td colSpan={6}>
						<p>{model.detail}</p>
						<dl className="help-terms model-facts">
							<Fact label="Parameters">{model.facts.parameters}</Fact>
							<Fact label="Stored as">{model.facts.quantization}</Fact>
							<Fact label="Languages">{model.facts.languages}</Fact>
							<Fact label="Download">{formatBytes(model.bytes)}</Fact>
							<Fact label="Memory in use">
								{model.memoryNeeded ? `About ${formatMemory(model.memoryNeeded)}` : null}
							</Fact>
							<Fact label="Licence">{model.facts.licence}</Fact>
							<Fact label="Source">
								{model.facts.source ?
									<button
										type="button"
										className="link-btn"
										onClick={() => openAllowedLink(model.facts.source as string)}>
										{model.facts.source.replace("https://", "")}
									</button>
								:	null}
							</Fact>
							<Fact label="On this computer">
								{model.location ?
									<code className="help-model-path">{model.location}</code>
								:	null}
							</Fact>
						</dl>
						<ModelActions model={model} download={download} onChanged={onChanged} />
					</td>
				</tr>
			:	null}
		</>
	);
}

/** One kind of model, as a table. */
function ModelTable({
	models,
	downloads,
	onChanged,
}: {
	models: ModelInfo[];
	downloads: ModelDownload[];
	onChanged: () => void;
}) {
	const [open, setOpen] = useState<string | null>(null);
	return (
		<div className="setting-card help-commands model-table">
			<table>
				<thead>
					<tr>
						<th scope="col">Model</th>
						<th scope="col">Understands</th>
						<th scope="col">Size</th>
						<th scope="col">Memory</th>
						<th scope="col">Fits this computer</th>
						<th scope="col">Status</th>
					</tr>
				</thead>
				<tbody>
					{models.map((model) => (
						<ModelRow
							key={model.id}
							model={model}
							download={downloads.find((download) => download.id === model.id)}
							open={open === model.id}
							onToggle={() => setOpen((current) => (current === model.id ? null : model.id))}
							onChanged={onChanged}
						/>
					))}
				</tbody>
			</table>
		</div>
	);
}

/** This computer, and the models suggested for it. */
function DeviceSummary({ device, models }: { device: DeviceInfo | null; models: ModelInfo[] }) {
	const suggested = models.filter((model) => model.recommended).map((model) => model.name);
	return (
		<div className="setting-card help-notes">
			<p>
				<strong>This computer:</strong>{" "}
				{device?.memory ? `${formatMemory(device.memory)} of memory` : "memory unknown"}
				{device?.freeDisk ? ` · ${formatBytes(device.freeDisk)} free on disk` : ""}.
				{suggested.length > 0 ? ` Suggested: ${suggested.join(" and ")}.` : ""}
			</p>
			<p className="muted">
				Suggestions go by memory. Speech: base below 6 GB, small up to 16 GB, compressed
				large-v3-turbo from 16 GB. Rewriting: Qwen2.5 1.5B below 12 GB, Gemma 4 E2B from 12
				GB. A model in use takes about its size again in memory, except Gemma, half of which
				stays on disk. That is compared here with this computer’s memory and free disk. Click
				a model for its details, and to use it.
			</p>
		</div>
	);
}

const TABS = ["Speech to text", "Rewriting", "Read aloud", "Scores", "Other models"] as const;
type Tab = (typeof TABS)[number];

/** The models each tab lists as a table, with what to know about them. */
const TABLES: Partial<Record<Tab, { kind: ModelInfo["kind"][]; note: string }>> = {
	"Speech to text": {
		kind: ["speech"],
		note: "One is used at a time. Bigger is more accurate and slower; “.en” models are for English only.",
	},
	Rewriting: {
		kind: ["rewrite"],
		note: "One is used at a time, for Clearer, Shorter, punctuation, editing by voice and summaries. Those with Vision can read pictures as well; nothing in Loudio uses that yet.",
	},
	"Other models": { kind: ["speakers", "translation"], note: "Used only by the features named." },
};

/** Above the rewriting models, while the engine that runs them is missing. */
function MissingEngine() {
	const rewrite = useRewrite();
	const status = rewrite.status;
	// Stays after installing, to say that it worked.
	if (!status || comesWithModel(status) || (status.engineReady && !rewrite.engineProgress)) return null;
	return (
		<>
			{status.engineReady ? null : (
				<p className="page-note">
					<strong>Needed first:</strong> the models below cannot run without the rewrite
					engine.
				</p>
			)}
			<div className="setting-card tone-setup models-engine">
				<RewriteEngineRow rewrite={rewrite} />
			</div>
		</>
	);
}

interface ModelsHelpProps {
	/** The read-aloud voice in use, by its id. */
	readAloudVoice: string;
	onReadAloudVoice: (voice: string) => void;
}

/** Every model on offer, a tab for each kind: how each suits this computer,
 *  and Use this, Download, Download again and Delete. */
export function ModelsHelp({ readAloudVoice, onReadAloudVoice }: ModelsHelpProps) {
	const [models, setModels] = useState<ModelInfo[] | null>(null);
	const [device, setDevice] = useState<DeviceInfo | null>(null);
	const [tab, setTab] = useState<Tab>("Speech to text");

	const refresh = useCallback(() => {
		void getModelsInfo()
			.then(setModels)
			.catch(() => setModels([]));
		void getDeviceInfo()
			.then(setDevice)
			.catch(() => setDevice(null));
	}, []);
	const downloads = useDownloads();
	// Also when a download starts or ends, even one begun on another page.
	const running = downloads.filter((download) => download.running).map((download) => download.id);
	const runningKey = running.join();
	useEffect(refresh, [refresh, runningKey]);

	const table = TABLES[tab];
	const shown = models?.filter((model) => table?.kind.includes(model.kind)) ?? [];

	return (
		<div className="help">
			{models === null ?
				<p className="page-note">Looking…</p>
			:	<section className="setting-group">
					<DeviceSummary device={device} models={models} />
				</section>
			}
			<div className="work-tabs models-tabs" role="tablist" aria-label="Kinds of model">
				{TABS.map((one) => (
					<button key={one} type="button" role="tab" aria-selected={tab === one} onClick={() => setTab(one)}>
						{one}
					</button>
				))}
			</div>
			{tab === "Read aloud" ?
				<ReadAloudVoices value={readAloudVoice} onChange={onReadAloudVoice} />
			: tab === "Scores" ?
				models === null ? null
				: <ModelScoreboard models={models.filter((model) => model.kind === "rewrite")} />
			: table && models !== null && shown.length > 0 ?
				<section className="setting-group">
					<p className="page-note">{table.note}</p>
					{/* Not on a Mac, where the engine is installed from Tone. */}
					{tab === "Rewriting" && !/mac/i.test(navigator.userAgent) ?
						<MissingEngine />
					:	null}
					<ModelTable models={shown} downloads={downloads} onChanged={refresh} />
				</section>
			:	null}

			<section className="setting-group">
				<h3>Good to know</h3>
				<div className="setting-card help-notes">
					<p>
						Everything above runs on this computer. Nothing you say is uploaded, and
						no account is needed. The internet is used only to download models, to check
						for updates, and to post an issue on GitHub that you approved.
					</p>
					<p>
						Models come from Hugging Face over HTTPS, the speech models from the
						whisper.cpp project’s page and the rewriting models from each maker’s page
						(linked in a model’s details), and the read-aloud voices from the sherpa-onnx project’s page on GitHub. Loudio first checks there is room, downloads
						to a partial file that resumes if the connection drops, and uses it only once
						its size matches exactly; then it is renamed into place.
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
