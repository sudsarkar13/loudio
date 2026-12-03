import {
	BookText,
	History,
	House,
	NotebookPen,
	Scissors,
	Settings,
	Type,
	type LucideIcon,
} from "lucide-react";

export type PageId =
	| "home"
	| "dictionary"
	| "snippets"
	| "tone"
	| "history"
	| "notes"
	| "settings"
	/** System setup: reached from "Action needed", Settings and the menu. */
	| "setup";

export interface NavItem {
	id: PageId;
	label: string;
	icon: LucideIcon;
}

/** Pages in sidebar order. Settings sits apart, at the bottom. */
export const MAIN_PAGES: NavItem[] = [
	{ id: "home", label: "Home", icon: House },
	{ id: "history", label: "History", icon: History },
	{ id: "notes", label: "Notes", icon: NotebookPen },
	{ id: "dictionary", label: "Dictionary", icon: BookText },
	{ id: "snippets", label: "Snippets", icon: Scissors },
	{ id: "tone", label: "Tone", icon: Type },
];

export const SETTINGS_PAGE: NavItem = {
	id: "settings",
	label: "Settings",
	icon: Settings,
};
