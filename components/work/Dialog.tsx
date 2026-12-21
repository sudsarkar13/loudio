"use client";

import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

import { useCover } from "@/components/home/useCover";
import type { WorkArea } from "@/lib/tauri/types";

/** A small panel over the window. Escape, × and a click outside close it.
 *  `action` is a button beside the ×. */
export function Dialog({
	title,
	describedBy,
	action,
	onClose,
	children,
}: {
	title: string;
	/** The id of what is read out with the title when it opens. */
	describedBy?: string;
	action?: ReactNode;
	onClose: () => void;
	children: ReactNode;
}) {
	useCover();
	const panel = useRef<HTMLDivElement>(null);
	useEffect(() => {
		const before = document.activeElement as HTMLElement | null;
		(panel.current?.querySelector<HTMLElement>("input, textarea") ?? panel.current)?.focus();
		const onKey = (event: KeyboardEvent) => {
			if (event.key !== "Escape") return;
			event.stopPropagation();
			onClose();
		};
		window.addEventListener("keydown", onKey);
		return () => {
			window.removeEventListener("keydown", onKey);
			before?.focus?.();
		};
	}, [onClose]);
	return createPortal(
		<div
			className="settings-overlay"
			onMouseDown={(event) => {
				if (event.target === event.currentTarget) onClose();
			}}>
			<div
				ref={panel}
				className="work-dialog"
				role="dialog"
				aria-modal="true"
				aria-label={title}
				aria-describedby={describedBy}
				tabIndex={-1}>
				<header>
					<h2>{title}</h2>
					{action}
					<button type="button" className="work-icon" aria-label="Close" onClick={onClose}>
						<X size={16} aria-hidden="true" />
					</button>
				</header>
				{children}
			</div>
		</div>,
		document.body,
	);
}

/** Asks before a chat or task is deleted. */
export function DeleteChatDialog({
	title,
	area,
	onDelete,
	onClose,
}: {
	title: string;
	area: WorkArea;
	onDelete: () => void;
	onClose: () => void;
}) {
	return (
		<Dialog title="Delete this?" onClose={onClose}>
			<p>
				“{title}” goes for good.{" "}
				{area === "chat" ? "Documents it made go to the Bin." : "Files in the project stay as they are."}
			</p>
			<div className="work-dialog-actions">
				<button type="button" className="btn btn-ghost" onClick={onClose}>
					Keep it
				</button>
				<button
					type="button"
					className="btn btn-danger"
					onClick={() => {
						onClose();
						onDelete();
					}}>
					Delete
				</button>
			</div>
		</Dialog>
	);
}

/** Asks for one name. */
export function NameDialog({
	title,
	action,
	initial = "",
	placeholder,
	onName,
	onClose,
}: {
	title: string;
	action: string;
	initial?: string;
	placeholder?: string;
	onName: (name: string) => void;
	onClose: () => void;
}) {
	const input = useRef<HTMLInputElement>(null);
	useEffect(() => input.current?.select(), []);
	return (
		<Dialog title={title} onClose={onClose}>
			<form
				onSubmit={(event) => {
					event.preventDefault();
					const name = input.current?.value.trim();
					if (!name) return input.current?.focus();
					onClose();
					onName(name);
				}}>
				<input ref={input} className="field" aria-label={title} defaultValue={initial} placeholder={placeholder} maxLength={120} />
				<div className="work-dialog-actions">
					<button type="button" className="btn btn-ghost" onClick={onClose}>
						Cancel
					</button>
					<button type="submit" className="btn btn-primary">
						{action}
					</button>
				</div>
			</form>
		</Dialog>
	);
}
