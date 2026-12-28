import {
	BookText,
	CircleHelp,
	GraduationCap,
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
	| "models"
	| "help"
	| "settings"
	| "examples"
	/** Opened by the round button above Settings. */
	| "hindsight"
	/** System setup: reached from "Action needed", Settings and the menu. */
	| "setup";

export interface NavItem {
	id: PageId;
	label: string;
	icon: LucideIcon;
}

/** Pages in sidebar order, in groups like the Settings window's. Settings
 *  sits apart, at the bottom. */
export const NAV_GROUPS: Array<{ title: string; items: NavItem[] }> = [
	{
		title: "Loudio",
		items: [
			{ id: "home", label: "Home", icon: House },
			{ id: "history", label: "History", icon: History },
			{ id: "notes", label: "Notes", icon: NotebookPen },
		],
	},
	{
		title: "Your words",
		items: [
			{ id: "dictionary", label: "Dictionary", icon: BookText },
			{ id: "snippets", label: "Snippets", icon: Scissors },
			{ id: "tone", label: "Tone", icon: Type },
			{ id: "examples", label: "Training", icon: GraduationCap },
		],
	},
	{
		title: "Help",
		items: [
			{ id: "help", label: "Help", icon: CircleHelp },
		],
	},
];

export const MAIN_PAGES: NavItem[] = NAV_GROUPS.flatMap((group) => group.items);

export const SETTINGS_PAGE: NavItem = {
	id: "settings",
	label: "Settings",
	icon: Settings,
};
