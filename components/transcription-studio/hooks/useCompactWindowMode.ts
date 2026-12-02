import { useEffect, useRef, useState } from "react";
import {
	enterCompactWindowMode,
	exitCompactWindowMode,
	moveCompactWindowToAnchor,
	persistCompactWindowPosition,
	startCompactWindowDrag,
	type CompactWindowAnchor,
} from "@/lib/tauri";
import {
	COMPACT_ANCHOR_STORAGE_KEY,
	COMPACT_MODE_STORAGE_KEY,
} from "@/components/transcription-studio/constants";
import { logDiagnostic } from "@/lib/diagnostics";

export interface UseCompactWindowModeResult {
	isCompactMode: boolean;
	compactAnchor: CompactWindowAnchor;
	onToggleCompactMode: () => Promise<void>;
	onMoveCompactAnchor: (anchor: CompactWindowAnchor) => void;
	onStartCompactDrag: () => Promise<void>;
}

interface UseCompactWindowModeOptions {
	setStatus: (value: string) => void;
}

function readStoredCompactAnchor(): CompactWindowAnchor {
	if (typeof window === "undefined") return "bottom";
	const stored = window.localStorage.getItem(COMPACT_ANCHOR_STORAGE_KEY);
	return stored === "top" || stored === "bottom" ? stored : "bottom";
}

function persistCompactAnchor(anchor: CompactWindowAnchor): void {
	if (typeof window === "undefined") return;
	window.localStorage.setItem(COMPACT_ANCHOR_STORAGE_KEY, anchor);
}

/**
 * Compact mode lasts until it is switched off or the app quits; every start
 * opens the full window.
 *
 * The window is created at its configured size, so it is only resized when the
 * user switches mode. Resizing on start made the window open, then visibly
 * shrink and jump to the centre a moment later.
 */
export function useCompactWindowMode({
	setStatus,
}: UseCompactWindowModeOptions): UseCompactWindowModeResult {
	const [isCompactMode, setIsCompactMode] = useState<boolean>(false);
	const [compactAnchor, setCompactAnchor] =
		useState<CompactWindowAnchor>("bottom");

	/** Keeps the first commit from writing the default over a stored anchor. */
	const hasHydratedRef = useRef<boolean>(false);

	useEffect(() => {
		// Earlier versions reopened in compact mode; drop what they stored.
		window.localStorage.removeItem(COMPACT_MODE_STORAGE_KEY);
		setCompactAnchor(readStoredCompactAnchor());
		hasHydratedRef.current = true;
	}, []);

	useEffect(() => {
		if (typeof document === "undefined") return;

		document.documentElement.classList.toggle(
			"loudio-compact-window",
			isCompactMode,
		);
		document.body.classList.toggle("loudio-compact-window", isCompactMode);

		return () => {
			document.documentElement.classList.remove("loudio-compact-window");
			document.body.classList.remove("loudio-compact-window");
		};
	}, [isCompactMode]);

	useEffect(() => {
		if (!hasHydratedRef.current) return;
		persistCompactAnchor(compactAnchor);
	}, [compactAnchor]);

	async function onToggleCompactMode(): Promise<void> {
		const nextMode = !isCompactMode;

		// Stamped into the log so a microphone failure can be lined up against
		// the window transition that preceded it.
		logDiagnostic("info", "window", "Applying window mode", {
			mode: nextMode ? "compact" : "general",
		});

		try {
			if (nextMode) {
				await enterCompactWindowMode();
				await moveCompactWindowToAnchor(compactAnchor);
				setStatus("Compact mode enabled.");
			} else {
				await persistCompactWindowPosition();
				await exitCompactWindowMode();
				setStatus("General mode restored.");
			}

			setIsCompactMode(nextMode);
		} catch (error) {
			setStatus(`Failed to switch window mode: ${String(error)}`);
		}
	}

	async function onMoveCompactAnchor(
		anchor: CompactWindowAnchor,
	): Promise<void> {
		setCompactAnchor(anchor);

		if (!isCompactMode) return;

		try {
			await moveCompactWindowToAnchor(anchor);
			setStatus(
				anchor === "top" ?
					"Compact shell moved to top center."
				:	"Compact shell moved to bottom center.",
			);
		} catch (error) {
			setStatus(`Failed to move compact shell: ${String(error)}`);
		}
	}

	async function onStartCompactDrag(): Promise<void> {
		if (!isCompactMode) return;

		try {
			await startCompactWindowDrag();
			await persistCompactWindowPosition();
		} catch {
			// Dragging is best-effort; no UI interruption needed.
		}
	}

	return {
		isCompactMode,
		compactAnchor,
		onToggleCompactMode,
		onMoveCompactAnchor,
		onStartCompactDrag,
	};
}
