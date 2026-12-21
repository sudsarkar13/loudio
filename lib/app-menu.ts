/**
 * The app's menus, as one list for every system. macOS shows it at the top of
 * the screen ([desktop-menu.ts]), Linux and Windows behind a button
 * ([AppMenu.tsx]), where the shortcuts work in the window ([useDesktopMenuBindings.ts]).
 */

export type AppCommand =
	| "settings"
	| "about"
	| "updates"
	| "new-chat"
	| "new-task"
	| "open-folder"
	| "transcribe"
	| "import"
	| "area-voice"
	| "area-chat"
	| "area-code"
	| "sidebar"
	| "pane-browser"
	| "pane-files"
	| "pane-changes"
	| "auto-copy"
	| "back"
	| "forward"
	| "home"
	| "history"
	| "notes"
	| "documents"
	| "dictionary"
	| "snippets"
	| "tone"
	| "training"
	| "models"
	| "engine"
	| "logs"
	| "reload"
	| "help"
	| "readiness"
	| "website";

/** What the system does by itself. */
export type SystemItem =
	| "About"
	| "Services"
	| "Hide"
	| "HideOthers"
	| "ShowAll"
	| "Quit"
	| "CloseWindow"
	| "Undo"
	| "Redo"
	| "Cut"
	| "Copy"
	| "Paste"
	| "SelectAll"
	| "Minimize"
	| "Maximize"
	| "Fullscreen";

export type AppMenuItem =
	| "line"
	| { system: SystemItem }
	| {
			command: AppCommand;
			label: string;
			/** "Mod" is ⌘ on a Mac and Ctrl elsewhere. */
			keys?: string;
	  };

export interface AppMenu {
	title: string;
	/** Only where macOS shows a menu named after the app. */
	onlyMac?: boolean;
	items: AppMenuItem[];
}

export const APP_MENUS: AppMenu[] = [
	{
		title: "Loudio",
		onlyMac: true,
		items: [
			{ system: "About" },
			{ command: "updates", label: "Check for Updates…" },
			"line",
			{ command: "settings", label: "Settings…", keys: "Mod+," },
			"line",
			{ system: "Services" },
			"line",
			{ system: "Hide" },
			{ system: "HideOthers" },
			{ system: "ShowAll" },
			"line",
			{ system: "Quit" },
		],
	},
	{
		title: "File",
		items: [
			{ command: "new-chat", label: "New Chat", keys: "Mod+N" },
			{ command: "new-task", label: "New Task", keys: "Mod+Shift+N" },
			{ command: "open-folder", label: "Open Project Folder…", keys: "Mod+Shift+O" },
			"line",
			{ command: "transcribe", label: "Transcribe Audio File…", keys: "Mod+O" },
			{ command: "import", label: "Import a Recording into Notes…" },
			"line",
			{ system: "CloseWindow" },
		],
	},
	{
		title: "Edit",
		items: [
			{ system: "Undo" },
			{ system: "Redo" },
			"line",
			{ system: "Cut" },
			{ system: "Copy" },
			{ system: "Paste" },
			{ system: "SelectAll" },
		],
	},
	{
		title: "View",
		items: [
			{ command: "area-voice", label: "Voice", keys: "Mod+1" },
			{ command: "area-chat", label: "Chat", keys: "Mod+2" },
			{ command: "area-code", label: "Code", keys: "Mod+3" },
			"line",
			{ command: "sidebar", label: "Show or Hide Sidebar", keys: "Mod+B" },
			{ command: "pane-browser", label: "Browser", keys: "Mod+Shift+B" },
			{ command: "pane-files", label: "Files", keys: "Mod+Shift+F" },
			{ command: "pane-changes", label: "Changes", keys: "Mod+Shift+D" },
			"line",
			{ command: "auto-copy", label: "Copy Results Automatically" },
			"line",
			{ system: "Fullscreen" },
		],
	},
	{
		title: "Go",
		items: [
			{ command: "back", label: "Back", keys: "Mod+[" },
			{ command: "forward", label: "Forward", keys: "Mod+]" },
			"line",
			{ command: "home", label: "Home", keys: "Mod+Shift+H" },
			{ command: "history", label: "History" },
			{ command: "notes", label: "Notes" },
			{ command: "documents", label: "Your library" },
			"line",
			{ command: "dictionary", label: "Dictionary" },
			{ command: "snippets", label: "Snippets" },
			{ command: "tone", label: "Tone" },
			{ command: "training", label: "Training" },
			{ command: "models", label: "Models" },
		],
	},
	{
		title: "Developer",
		items: [
			{ command: "reload", label: "Reload the Window", keys: "Mod+R" },
			{ command: "logs", label: "Open Diagnostic Logs…" },
			{ command: "engine", label: "Check the Speech Engine Again" },
		],
	},
	{
		title: "Window",
		items: [{ system: "Minimize" }, { system: "Maximize" }],
	},
	{
		title: "Help",
		items: [
			{ command: "help", label: "Loudio Help" },
			{ command: "readiness", label: "System Readiness…" },
			"line",
			{ command: "website", label: "Loudio on GitHub" },
		],
	},
];

/** The command a key press stands for, if any. */
export function commandFor(
	event: Pick<KeyboardEvent, "key" | "shiftKey" | "altKey" | "metaKey" | "ctrlKey">,
	isMac: boolean,
): AppCommand | null {
	if (!(isMac ? event.metaKey : event.ctrlKey) || event.altKey) return null;
	const pressed = `Mod+${event.shiftKey ? "Shift+" : ""}${event.key.toUpperCase()}`;
	for (const menu of APP_MENUS) {
		for (const item of menu.items) {
			if (item !== "line" && "command" in item && item.keys?.toUpperCase() === pressed.toUpperCase()) return item.command;
		}
	}
	return null;
}
