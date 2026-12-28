import { howOften, noteState, noteTitle } from "@/components/home/hindsight/noteText";
import { ago } from "@/lib/dates";
import type { HindsightNote } from "@/lib/tauri/types";

export function NoteList({ notes, onOpen }: { notes: HindsightNote[]; onOpen: (id: string) => void }) {
	return (
		<ul className="list">
			{notes.map((note) => {
				const state = noteState(note);
				return (
					<li key={note.id} className="list-row notes-row">
						<button type="button" className="notes-row-open" onClick={() => onOpen(note.id)}>
							<span className="history-entry-text">{noteTitle(note)}</span>
							<span className="history-entry-meta muted">
								{note.featureName}
								{note.feedback ? "" : ` · ${howOften(note.times)}`} · {ago(note.lastMs)}
							</span>
						</button>
						{state ?
							<span className={state.className ? `chip ${state.className}` : "chip"}>{state.label}</span>
						:	null}
					</li>
				);
			})}
		</ul>
	);
}
