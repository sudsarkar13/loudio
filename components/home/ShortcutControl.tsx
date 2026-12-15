"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { Plus } from "lucide-react";

import { ShortcutDialog } from "@/components/home/ShortcutDialog";
import { getShortcutKeys } from "@/lib/tauri";

/** A shortcut in Settings: the keys it has, and the button that opens the window
 *  to choose them. */
export function ShortcutControl({
	title,
	setting,
	other,
	desktopKey,
	isDown = false,
	footnote,
	onSet,
	onRemove,
}: {
	title: string;
	/** As it is saved. */
	setting: string;
	other: string;
	/** Linux: the keys as the desktop, which keeps them, writes them. */
	desktopKey?: string;
	isDown?: boolean;
	footnote?: string;
	onSet: (setting: string) => void;
	onRemove?: () => void;
}) {
	const [isOpen, setIsOpen] = useState(false);
	const [saved, setSaved] = useState<{ setting: string; label: string } | null>(null);
	const choose = useRef<HTMLButtonElement>(null);
	const close = useCallback(() => setIsOpen(false), []);
	const isKeptByDesktop = desktopKey !== undefined;

	useEffect(() => {
		if (isKeptByDesktop) return;
		let isCurrent = true;
		void getShortcutKeys(setting)
			.then((keys) => {
				if (isCurrent) setSaved({ setting, label: keys.map((key) => key.label).join(" + ") });
			})
			.catch(() => undefined);
		return () => {
			isCurrent = false;
		};
	}, [setting, isKeptByDesktop]);

	const label = desktopKey ?? saved?.label ?? "";
	return (
		<div className="key-control">
			{label ?
				<kbd className={isDown ? "key-chip key-chip-down" : "key-chip"}>{label}</kbd>
			:	null}
			<button
				ref={choose}
				type="button"
				className="btn btn-ghost"
				aria-label={label ? `Change ${title}` : `Add a shortcut key: ${title}`}
				onClick={() => setIsOpen(true)}>
				{label ?
					"Change"
				:	<>
						<Plus size={14} aria-hidden="true" /> Add a shortcut key
					</>
				}
			</button>
			{label && onRemove ?
				<button
					type="button"
					className="btn btn-ghost"
					aria-label={`Remove ${title}`}
					onClick={() => {
						// This button goes away with the shortcut.
						choose.current?.focus();
						onRemove();
					}}>
					Remove
				</button>
			:	null}
			{isOpen ?
				<ShortcutDialog
					title={title}
					action={label ? "Set this" : "Add this"}
					other={isKeptByDesktop ? "none" : other}
					footnote={footnote}
					onSet={onSet}
					onClose={close}
				/>
			:	null}
		</div>
	);
}
