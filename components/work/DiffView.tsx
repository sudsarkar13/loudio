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

export function DiffCount({ change }: { change: FileChange }) {
	return (
		<span className="diff-count">
			<span className="diff-plus">+{change.diff.added}</span>
			{change.diff.removed > 0 ?
				<span className="diff-minus"> −{change.diff.removed}</span>
			:	null}
		</span>
	);
}
