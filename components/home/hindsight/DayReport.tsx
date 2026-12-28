"use client";

import { useState } from "react";

import { NoteList } from "@/components/home/hindsight/NoteList";
import { EmptyState } from "@/components/home/parts";
import type { HindsightLook } from "@/lib/tauri/types";

/** Rows shown under a day. */
const MOST_ROWS = 5;

/** "Today, 28 December", "Sunday, 27 December". */
function dayName(day: string, isToday: boolean): string {
	// At noon: a date alone would be read as midnight elsewhere.
	const at = new Date(`${day}T12:00:00`);
	const date = at.toLocaleDateString(undefined, { day: "numeric", month: "long" });
	return `${isToday ? "Today" : at.toLocaleDateString(undefined, { weekday: "long" })}, ${date}`;
}

/** What a day was like: today, or an earlier one that is chosen. */
export function DayReport({
	look,
	day,
	onOpen,
	onDay,
}: {
	look: HindsightLook;
	/** The day chosen, or null for today. */
	day: string | null;
	onOpen: (id: string) => void;
	/** Another day is shown, above the list it was chosen from. */
	onDay: (day: string) => void;
}) {
	const [isWhole, setIsWhole] = useState<boolean>(false);
	const today = look.reports[0];
	const report = look.reports.find((one) => one.day === day) ?? today;
	if (!report) return null;
	const others = look.reports.filter((one) => one !== report);
	const notes = report.notes
		.map((id) => look.notes.find((note) => note.id === id))
		.filter((note) => note !== undefined);

	return (
		<>
			{!report.uses && notes.length === 0 ?
				<EmptyState title="Nothing to tell yet">
					What fails, what is slow, and what you ask for that Loudio cannot do shows up here.
				</EmptyState>
			:	<section className="hero-card">
					<h2>{dayName(report.day, report === today)}</h2>
					<p className="hindsight-day">{report.text}</p>
					{report.uses ?
						<p className="history-entry-meta">{report.uses}</p>
					:	null}
				</section>
			}
			{notes.length > 0 ?
				<section>
					<div className="section-heading">
						<h2>{report === today ? "From today" : "From that day"}</h2>
						{notes.length > MOST_ROWS && !isWhole ?
							<button type="button" className="btn btn-ghost" onClick={() => setIsWhole(true)}>
								See all {notes.length}
							</button>
						:	null}
					</div>
					<NoteList notes={isWhole ? notes : notes.slice(0, MOST_ROWS)} onOpen={onOpen} isOfOneDay />
				</section>
			:	null}
			{others.length > 0 ?
				<section>
					<div className="section-heading">
						<h2>{report === today ? "Earlier days" : "Other days"}</h2>
					</div>
					<ul className="list">
						{others.map((one) => (
							<li key={one.day} className="list-row notes-row">
								<button
									type="button"
									className="notes-row-open"
									onClick={() => {
										setIsWhole(false);
										onDay(one.day);
									}}>
									<span className="history-entry-text">{dayName(one.day, one === today)}</span>
									{one.uses ?
										<span className="history-entry-meta muted">{one.uses}</span>
									:	null}
								</button>
							</li>
						))}
					</ul>
				</section>
			:	null}
		</>
	);
}
