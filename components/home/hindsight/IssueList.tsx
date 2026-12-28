import { ago } from "@/lib/dates";
import type { HindsightIssue } from "@/lib/tauri/types";

function Rows({ title, issues, onOpen }: { title: string; issues: HindsightIssue[]; onOpen: (id: string) => void }) {
	if (issues.length === 0) return null;
	return (
		<section>
			<div className="section-heading">
				<h2>{title}</h2>
			</div>
			<ul className="list">
				{issues.map((issue) => (
					<li key={issue.id} className="list-row notes-row">
						<button type="button" className="notes-row-open" onClick={() => onOpen(issue.id)}>
							<span className="history-entry-text">{issue.title}</span>
							<span className="history-entry-meta muted">
								{issue.isWish ? "Wish" : "Problem"}
								{issue.pictures.length > 0 ?
									` · ${issue.pictures.length === 1 ? "1 picture" : `${issue.pictures.length} pictures`}`
								:	""}{" "}
								· {ago(issue.lastMs)}
							</span>
						</button>
					</li>
				))}
			</ul>
		</section>
	);
}

/** What is ready for GitHub, once the person has looked at it. */
export function IssueList({ issues, onOpen }: { issues: HindsightIssue[]; onOpen: (id: string) => void }) {
	return (
		<>
			<Rows title="To look at" issues={issues.filter((issue) => issue.state === "draft")} onOpen={onOpen} />
			<Rows title="Approved, not posted yet" issues={issues.filter((issue) => issue.state === "approved")} onOpen={onOpen} />
			<Rows title="On GitHub" issues={issues.filter((issue) => issue.state === "posted")} onOpen={onOpen} />
		</>
	);
}
