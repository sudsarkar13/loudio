"use client";

import { useEffect, useRef, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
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
		(panel.current?.querySelector<HTMLElement>("[data-first], input, textarea") ?? panel.current)?.focus();
		// First, so that Settings behind it stays open.
		const onKey = (event: KeyboardEvent) => {
			if (event.key !== "Escape") return;
			// An open list in it closes first, by itself.
			if (panel.current?.querySelector('[aria-haspopup="listbox"][aria-expanded="true"]')) return;
			event.stopPropagation();
			onClose();
		};
		window.addEventListener("keydown", onKey, true);
		return () => {
			window.removeEventListener("keydown", onKey, true);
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

/** Cancel and Delete, for the keyboard too. Cancel is chosen first, so Enter alone
 *  deletes nothing. The arrow keys move between them; Delete (⌫ on a Mac) deletes. */
function DeleteActions({ remove, onClose, onDelete }: { remove: string; onClose: () => void; onDelete: () => void }) {
	const actions = useRef<HTMLDivElement>(null);
	const doDelete = useRef(() => {});
	doDelete.current = () => {
		onClose();
		onDelete();
	};
	useEffect(() => {
		const onKey = (event: KeyboardEvent) => {
			if (event.key !== "Delete" && event.key !== "Backspace") return;
			event.preventDefault();
			event.stopPropagation();
			// Held down since it opened this window, it is not a second press.
			if (!event.repeat) doDelete.current();
		};
		window.addEventListener("keydown", onKey, true);
		return () => window.removeEventListener("keydown", onKey, true);
	}, []);
	const move = (event: ReactKeyboardEvent) => {
		const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
		if (!step) return;
		event.preventDefault();
		const buttons = [...(actions.current?.querySelectorAll("button") ?? [])];
		const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
		buttons[(at + step + buttons.length) % buttons.length]?.focus();
	};
	return (
		<div ref={actions} className="work-dialog-actions delete-actions" onKeyDown={move}>
			<button type="button" className="btn btn-ghost" data-first onClick={onClose}>
				Cancel
			</button>
			<button type="button" className="btn btn-danger" onClick={() => doDelete.current()}>
				{remove}
			</button>
		</div>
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
			<DeleteActions remove="Delete" onClose={onClose} onDelete={onDelete} />
		</Dialog>
	);
}

/** Asks before every chat, or every task, is deleted. */
export function DeleteAllDialog({
	area,
	count,
	onDelete,
	onClose,
}: {
	area: WorkArea;
	count: number;
	onDelete: () => void;
	onClose: () => void;
}) {
	const what = area === "chat" ? (count === 1 ? "chat" : "chats") : count === 1 ? "task" : "tasks";
	return (
		<Dialog title={area === "chat" ? "Delete all chats?" : "Delete all tasks?"} onClose={onClose}>
			<p>
				{count === 1 ? `The 1 ${what}` : `All ${count} ${what}`} go for good; one being answered now stays.{" "}
				{area === "chat" ? "Documents they made go to the Bin." : "Files in projects stay as they are."}
			</p>
			<DeleteActions remove="Delete all" onClose={onClose} onDelete={onDelete} />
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
