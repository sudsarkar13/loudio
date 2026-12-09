"use client";

import { useCallback, useEffect, useMemo, useState } from "react";

/** Choosing several rows of a list, to delete them together. */
export function useSelection(ids: string[]) {
	const [selecting, setSelecting] = useState<boolean>(false);
	const [selected, setSelected] = useState<Set<string>>(() => new Set());
	const key = ids.join("\n");

	// Rows that left the list are no longer chosen.
	useEffect(() => {
		const present = new Set(key ? key.split("\n") : []);
		setSelected((previous) => {
			const kept = [...previous].filter((id) => present.has(id));
			return kept.length === previous.size ? previous : new Set(kept);
		});
	}, [key]);

	// Only rows in the list can be chosen (not, say, a note being taken).
	const toggle = useCallback((id: string) => {
		if (!(key ? key.split("\n") : []).includes(id)) return;
		setSelected((previous) => {
			const next = new Set(previous);
			if (next.has(id)) next.delete(id);
			else next.add(id);
			return next;
		});
	}, [key]);

	const allChosen = ids.length > 0 && ids.every((id) => selected.has(id));
	const toggleAll = useCallback(() => {
		setSelected(allChosen ? new Set() : new Set(ids));
	}, [allChosen, ids]);

	const start = useCallback(() => setSelecting(true), []);
	const stop = useCallback(() => {
		setSelecting(false);
		setSelected(new Set());
	}, []);

	return useMemo(
		() => ({ selecting, selected, allChosen, toggle, toggleAll, start, stop }),
		[selecting, selected, allChosen, toggle, toggleAll, start, stop],
	);
}

export type Selection = ReturnType<typeof useSelection>;

/** The tick box at the start of a row while choosing; `thing` is "this note". */
export function SelectBox({ checked, onChange, thing }: { checked: boolean; onChange: () => void; thing: string }) {
	const label = `${checked ? "Unselect" : "Select"} ${thing}`;
	return (
		<label className="history-select-wrap" title={label}>
			<input type="checkbox" checked={checked} onChange={onChange} aria-label={label} />
		</label>
	);
}

/** Keeps a row lined up with its neighbours when it cannot be chosen. */
export function SelectSpace() {
	return <span className="history-select-wrap" aria-hidden="true" />;
}

/**
 * "Select", then "Select all", "Delete selected" (asked once more) and "Done".
 * `noun` names one row and many: ["note", "notes"].
 */
export function SelectionTools({
	selection,
	noun,
	onDelete,
}: {
	selection: Selection;
	noun: [string, string];
	onDelete: (ids: string[]) => Promise<void>;
}) {
	const [confirming, setConfirming] = useState<boolean>(false);
	const [deleting, setDeleting] = useState<boolean>(false);
	const count = selection.selected.size;
	const name = count === 1 ? noun[0] : noun[1];

	if (!selection.selecting) {
		return (
			<button type="button" className="btn btn-ghost" onClick={selection.start}>
				Select
			</button>
		);
	}
	if (confirming) {
		return (
			<span className="history-confirm">
				<button
					type="button"
					className="btn btn-danger"
					disabled={deleting || count === 0}
					onClick={() => {
						setDeleting(true);
						void onDelete([...selection.selected]).finally(() => {
							setDeleting(false);
							setConfirming(false);
							selection.stop();
						});
					}}>
					{deleting ? "Deleting…" : `Delete ${count} ${name}`}
				</button>
				<button type="button" className="btn btn-ghost" disabled={deleting} onClick={() => setConfirming(false)}>
					Keep
				</button>
			</span>
		);
	}
	return (
		<span className="history-confirm">
			<button type="button" className="btn btn-ghost" onClick={selection.toggleAll}>
				{selection.allChosen ? "Unselect all" : "Select all"}
			</button>
			<button
				type="button"
				className="btn btn-danger"
				disabled={count === 0}
				onClick={() => setConfirming(true)}>
				Delete selected{count > 0 ? ` (${count})` : ""}
			</button>
			<button type="button" className="btn btn-ghost" onClick={selection.stop}>
				Done
			</button>
		</span>
	);
}
