import type { FileChange } from "@/lib/tauri/types";

const CLASS = { "+": "diff-in", "-": "diff-out", " ": "", "…": "diff-gap" } as const;

/** The lines a change touches, with a few around them. */
export function DiffView({ change }: { change: FileChange }) {
	return (
		<pre className="diff" tabIndex={0} aria-label={`Changes in ${change.path}`}>
			{change.diff.lines.map((line, index) => (
				<span key={index} className={CLASS[line.sign]}>
					<i>{line.sign === "…" ? "" : line.number}</i>
					{line.sign === "…" ? "…" : `${line.sign} ${line.text}`}
				</span>
			))}
		</pre>
	);
}

/** Lines added and taken out, over one change or several. */
export function Counts({ diffs }: { diffs: Array<Pick<FileChange["diff"], "added" | "removed">> }) {
	const added = diffs.reduce((sum, diff) => sum + diff.added, 0);
	const removed = diffs.reduce((sum, diff) => sum + diff.removed, 0);
	return (
		<span className="diff-count">
			<span className="diff-plus">+{added}</span>
			{removed > 0 ?
				<span className="diff-minus"> −{removed}</span>
			:	null}
		</span>
	);
}

export function DiffCount({ change }: { change: FileChange }) {
	return <Counts diffs={[change.diff]} />;
}
