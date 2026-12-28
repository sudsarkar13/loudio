import type { WorkArea, WorkMode } from "@/lib/tauri/types";
import type { PageId } from "@/components/home/nav";

export const PROJECT_TABS = ["Tasks", "Files", "Instructions"] as const;
export type ProjectTab = (typeof PROJECT_TABS)[number];

/** What the window shows. */
export type Place =
	| { area: "voice"; page: PageId }
	| { area: "chat"; view: "new" | "documents" }
	| { area: "code"; view: "new"; project: string | null }
	| { area: "code"; view: "project"; project: string; tab?: ProjectTab }
	| { area: WorkArea; view: "chat"; id: string }
	| { area: WorkArea; view: "hindsight" };

/** Beside the sidebar of Chat and Code. */
export type SidebarPlace = Exclude<Place, { area: "voice" }>;

/** Shown by Chat and Code themselves. */
export type WorkPlace = Exclude<SidebarPlace, { view: "hindsight" }>;

export const MODES: Array<{ id: WorkMode; label: string; hint: string }> = [
	{ id: "every", label: "Ask every time", hint: "Before reading or changing anything" },
	{ id: "changes", label: "Ask before changes", hint: "Reads in this folder by itself" },
	{ id: "plan", label: "Plan first", hint: "Looks and proposes. Changes nothing" },
	{ id: "alone", label: "Work alone in this folder", hint: "Changes files by itself. You can undo each change" },
];

export const modeLabel = (mode: WorkMode): string => MODES.find((one) => one.id === mode)?.label ?? mode;
