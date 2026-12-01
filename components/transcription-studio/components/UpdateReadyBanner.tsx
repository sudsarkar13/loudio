import { useState } from "react";
import { ArrowUpCircle, X } from "lucide-react";

import type { AutoUpdateStage } from "@/components/transcription-studio/hooks/useAutoUpdate";
import { UPDATE_DISMISS_STORAGE_KEY } from "@/components/transcription-studio/constants";

interface UpdateReadyBannerProps {
	stage: AutoUpdateStage;
	version: string;
	/** A task is running: restarting now would throw that work away. */
	isBusy: boolean;
	/** The on-screen transcript lives in memory and does not survive a restart. */
	hasTranscript: boolean;
	onInstall: () => void;
}

export function UpdateReadyBanner({
	stage,
	version,
	isBusy,
	hasTranscript,
	onInstall,
}: UpdateReadyBannerProps) {
	// Kept for the session so switching compact mode does not bring it back.
	const [dismissedVersion, setDismissedVersion] = useState<string>(() =>
		typeof window === "undefined" ? "" : (
			(window.sessionStorage.getItem(UPDATE_DISMISS_STORAGE_KEY) ?? "")
		),
	);

	if (stage === "idle" || dismissedVersion === version) return null;

	const onDismiss = (): void => {
		setDismissedVersion(version);
		window.sessionStorage.setItem(UPDATE_DISMISS_STORAGE_KEY, version);
	};

	const message =
		stage === "failed" ?
			`Could not install Loudio ${version}. Try again from System Readiness.`
		: isBusy ?
			`Loudio ${version} is ready. Finish the current task first.`
		: hasTranscript ?
			`Loudio ${version} is ready. Restarting clears the transcript on screen.`
		: stage === "installed" ?
			`Loudio ${version} is installed. Restart to start using it.`
		:	`Loudio ${version} is ready to install.`;

	return (
		<div className="readiness-drift-banner" role="status" aria-live="polite">
			<div className="readiness-drift-content">
				<ArrowUpCircle size={16} />
				<span>{message}</span>
			</div>
			<div className="readiness-drift-actions">
				{stage === "failed" ? null : (
					<button
						type="button"
						className="btn btn-primary readiness-drift-btn"
						disabled={isBusy || stage === "installing"}
						onClick={onInstall}>
						{stage === "installing" ?
							"Installing…"
						: stage === "installed" ?
							"Restart now"
						:	"Restart to update"}
					</button>
				)}
				<button
					type="button"
					className="btn btn-ghost readiness-drift-dismiss"
					aria-label="Dismiss for this session"
					onClick={onDismiss}>
					<X size={14} />
				</button>
			</div>
		</div>
	);
}
