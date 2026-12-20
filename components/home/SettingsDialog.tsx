"use client";

import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";

import { useCover } from "@/components/home/useCover";

/** Matches the closing animation in globals.css. */
const CLOSE_MS = 150;

interface SettingsDialogProps {
	onClose: () => void;
	children: (close: () => void) => ReactNode;
}

/**
 * Settings as a panel over the app, the way desktop apps show preferences: the
 * page behind stays where it was, dimmed, and comes back when the panel closes.
 *
 * Escape, the close button and a click outside all close it, after a short
 * animation. Focus moves into the panel and back to where it was.
 */
export function SettingsDialog({ onClose, children }: SettingsDialogProps) {
	useCover();
	const [isClosing, setIsClosing] = useState<boolean>(false);
	const panelRef = useRef<HTMLDivElement>(null);

	const close = useCallback((): void => {
		setIsClosing(true);
		window.setTimeout(onClose, CLOSE_MS);
	}, [onClose]);

	useEffect(() => {
		const previous = document.activeElement as HTMLElement | null;
		panelRef.current?.focus();

		const onKey = (event: KeyboardEvent): void => {
			if (event.key === "Escape") {
				event.preventDefault();
				close();
			}
		};
		window.addEventListener("keydown", onKey);
		return () => {
			window.removeEventListener("keydown", onKey);
			previous?.focus?.();
		};
	}, [close]);

	return (
		<div
			className={isClosing ? "settings-overlay settings-full is-closing" : "settings-overlay settings-full"}
			onMouseDown={(event) => {
				// Only a press that starts on the backdrop closes it, so dragging
				// a slider out of the panel does not.
				if (event.target === event.currentTarget) close();
			}}>
			<div
				ref={panelRef}
				className="settings-dialog"
				role="dialog"
				aria-modal="true"
				aria-label="Settings"
				tabIndex={-1}>
				{children(close)}
			</div>
		</div>
	);
}
