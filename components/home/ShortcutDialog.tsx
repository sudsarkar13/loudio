"use client";

import { Fragment, useEffect, useId, useState } from "react";
import clsx from "clsx";

import { useKeyCapture } from "@/components/home/useKeyCapture";
import { Dialog } from "@/components/work/Dialog";
import { checkShortcut } from "@/lib/tauri";
import type { CheckedShortcut, ShortcutKey } from "@/lib/tauri/types";

/** "left Ctrl", "left Ctrl and Space", "left Ctrl, left Shift and D". */
function inWords(keys: ShortcutKey[]): string {
	const names = keys.map((key) => key.label);
	const last = names.pop() ?? "";
	return names.length ? `${names.join(", ")} and ${last}` : last;
}

/**
 * The small window in which a shortcut is chosen: the keys pressed show up as
 * they go down, and the button at the top right takes them.
 */
export function ShortcutDialog({
	title,
	action,
	other,
	footnote,
	onSet,
	onClose,
}: {
	title: string;
	/** What the button at the top right says. */
	action: string;
	/** The other shortcut as it is saved, so that the two do not clash. */
	other: string;
	footnote?: string;
	onSet: (setting: string) => void;
	onClose: () => void;
}) {
	const { codes, held } = useKeyCapture(onClose);
	const [answer, setAnswer] = useState<CheckedShortcut | null>(null);
	const checked = codes.length > 0 ? answer : null;
	const hint = useId();

	useEffect(() => {
		if (codes.length === 0) return;
		let isCurrent = true;
		void checkShortcut(codes, other)
			.then((next) => {
				if (isCurrent) setAnswer(next);
			})
			.catch(() => undefined);
		return () => {
			isCurrent = false;
		};
	}, [codes, other]);

	const keys = checked?.keys ?? [];
	return (
		<Dialog
			title={title}
			describedBy={hint}
			onClose={onClose}
			action={
				<button
					type="button"
					className="btn btn-primary"
					disabled={!checked?.setting}
					onClick={() => {
						if (!checked?.setting) return;
						onSet(checked.setting);
						onClose();
					}}>
					{action}
				</button>
			}>
			<div className={clsx("shortcut-stage", keys.length === 0 && "is-waiting")}>
				{keys.length === 0 ?
					<span>Press the key, or two or three keys together</span>
				:	keys.map((key, index) => (
						<Fragment key={key.code}>
							{index > 0 ? <span aria-hidden="true">+</span> : null}
							<kbd className={clsx("key-chip shortcut-key", held.includes(key.code) && "key-chip-down")}>
								{key.label}
							</kbd>
						</Fragment>
					))
				}
			</div>
			<div className="shortcut-says" role="status">
				{checked?.problem ?
					<p className="setting-problem">{checked.problem}</p>
				: checked?.setting ?
					<p>
						<strong>{inWords(keys)}</strong> {keys.length > 1 ? "are" : "is"} selected.
						{checked.note ? ` ${checked.note}` : ""}
					</p>
				:	null}
			</div>
			<p id={hint} className="muted">
				Press the keys to use; press others to choose again. Esc, Enter and Tab cannot be used.
				{footnote ? ` ${footnote}` : ""}
			</p>
		</Dialog>
	);
}
