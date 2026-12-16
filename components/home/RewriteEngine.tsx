import type { UseRewriteResult } from "@/components/home/useRewrite";
import type { RewriteProgress, RewriteStatus } from "@/lib/tauri/types";

export function ProgressLine({ progress }: { progress: RewriteProgress | null }) {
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

/** Where Loudio downloads the engine itself, it comes along with the model. */
export function comesWithModel(status: RewriteStatus): boolean {
	return Boolean(status.engineDownloadBytes) && !status.engineReady && !status.engineBroken && !status.modelReady;
}

/** The engine that runs the rewrite model: whether it is there, and the button
 *  that gets it. */
export function RewriteEngineRow({ rewrite }: { rewrite: UseRewriteResult }) {
	const status = rewrite.status;
	if (!status || comesWithModel(status)) return null;
	const downloadMb =
		status.engineDownloadBytes ? Math.round(status.engineDownloadBytes / 1e6) : null;

	return (
		<div className="setting-row">
			<div>
				<strong>Rewrite engine (llama.cpp)</strong>
				<p className="muted">
					{status.engineReady ?
						"Installed and working."
					: status.engineBroken ?
						"Installed, but it no longer starts. Reinstalling fixes this."
					: status.canInstallEngine ?
						downloadMb ?
							`Runs the rewrite model. A one-time ${downloadMb} MB download.`
						:	"Runs the rewrite model. Installed with your package manager."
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
					{rewrite.isInstalling ?
						"Installing…"
					: status.engineBroken ?
						"Repair"
					: downloadMb ?
						`Download ${downloadMb} MB`
					:	"Install"}
				</button>
			:	null}
		</div>
	);
}
