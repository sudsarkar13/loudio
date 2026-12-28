import type { HindsightNote } from "@/lib/tauri/types";

/** Uses without the failure after which it is likely gone. */
const ENOUGH_USES = 20;

export const howOften = (times: number): string =>
	times === 1 ? "once"
	: times === 2 ? "twice"
	: `${times} times`;

/** The title, and the reason that tells it from others with the same title. */
export function noteTitle(note: HindsightNote): string {
	return note.detail && note.kind !== "hardToFind" ? `${note.title}: ${note.detail}` : note.title;
}

export function noteState(note: HindsightNote): { label: string; className?: string } | null {
	if (note.feedback) return null;
	switch (note.kind) {
		case "outside":
			return { label: "Not Loudio's" };
		case "hardToFind":
			return { label: "Hard to find" };
		case "known":
			return { label: "Not on this system yet" };
		case "toSort":
			return { label: "From a chat" };
		case "missing":
		case "wish":
			return null;
		case "problem":
			if (note.workedSince >= ENOUGH_USES) {
				return { label: `Not seen in ${note.workedSince} uses`, className: "model-fit-good" };
			}
			return new Date(note.firstMs).toDateString() === new Date().toDateString() ? { label: "New" } : null;
	}
}
