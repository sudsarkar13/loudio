"use client";

import { defaultWindowIcon, getVersion } from "@tauri-apps/api/app";
import { Image } from "@tauri-apps/api/image";
import { CheckMenuItem, Menu, Submenu } from "@tauri-apps/api/menu";

import {
	closeDesktopApp,
	isLinuxDesktop,
	isTauriRuntime,
	minimizeDesktopAppWindow,
} from "@/lib/tauri";
import { revealDiagnosticsLogs } from "@/lib/diagnostics";

let menuSetupQueue: Promise<void> = Promise.resolve();

/**
 * The actions the currently installed menu dispatches through.
 *
 * Menu item handlers are attached to native items once and never rebuilt, so
 * they must not capture an `actions` object directly — React hands us a new one
 * whenever a callback identity changes. Reading through this binding keeps the
 * installed menu wired to the latest callbacks without touching native state.
 */
let currentActions: DesktopMenuActions | null = null;

/** A menu plus the item whose checked state tracks app state. */
interface BuiltMenu {
	menu: Menu;
	autoCopyItem: CheckMenuItem;
}

let installedMenu: BuiltMenu | null = null;

/** Checked state currently shown by the installed items, to skip no-op IPC. */
let appliedAutoCopy: boolean | null = null;

export interface DesktopMenuActions {
	/** Picks an audio file and transcribes it into History. */
	transcribeFile: () => Promise<void>;
	openSettings: () => void;
	toggleAutoCopy: () => void;
	bootstrapRuntime: () => Promise<void>;
	openSystemReadiness: () => void;
	isAutoCopyEnabled: boolean;
}

type MenuIcon = InstanceType<typeof Image> | undefined;

async function loadIcon(path: string): Promise<MenuIcon> {
	try {
		const iconResponse = await fetch(path);
		if (iconResponse.ok) {
			const iconBytes = new Uint8Array(await iconResponse.arrayBuffer());
			return await Image.fromBytes(iconBytes);
		}
	} catch {
		// Fall through to the packaged window icon below.
	}

	try {
		return (await defaultWindowIcon()) ?? undefined;
	} catch {
		return undefined;
	}
}

/** Full-resolution mark, sized for the About dialog. */
function loadBrandIcon(): Promise<MenuIcon> {
	return loadIcon("/loudio-logo.png");
}

/**
 * Builds the window's menu bar: File, Edit, View, Window and Help.
 */
async function buildMenu(aboutIcon: MenuIcon): Promise<BuiltMenu> {
	// Read from the bundle, so the About box can never disagree with the build.
	const appVersion = await getVersion().catch(() => "");
	const autoCopyMenuItem = await CheckMenuItem.new({
		id: "view_toggle_auto_copy",
		text: "Auto Copy to Clipboard",
		checked: currentActions?.isAutoCopyEnabled ?? false,
		action: () => {
			currentActions?.toggleAutoCopy();
		},
	});

	const fileSubmenu = await Submenu.new({
		id: "file",
		text: "File",
		items: [
			{
				id: "file_settings",
				// ⌘, on macOS and Ctrl+, elsewhere: each platform's usual key.
				text: "Settings…",
				accelerator: "CmdOrCtrl+,",
				action: () => {
					currentActions?.openSettings();
				},
			},
			{ item: "Separator" },
			{
				id: "file_transcribe",
				text: "Transcribe Audio File…",
				accelerator: "CmdOrCtrl+O",
				action: () => {
					void currentActions?.transcribeFile();
				},
			},
			{
				item: "Separator",
			},
			// The predefined Quit item takes no accelerator — the type only
			// accepts `text` and `item` — and muda gives it none on Linux, so
			// Ctrl+Q did nothing there while Cmd+Q worked on macOS, where the
			// system supplies it. A custom item is the only way to bind it.
			isLinuxDesktop()
				? {
						id: "file_quit",
						text: "Quit",
						accelerator: "CmdOrCtrl+Q",
						action: () => {
							void closeDesktopApp();
						},
					}
				: { item: "Quit" as const },
		],
	});

	const editSubmenu = await Submenu.new({
		id: "edit",
		text: "Edit",
		items: [
			{ item: "Undo" },
			{ item: "Redo" },
			{ item: "Separator" },
			{ item: "Cut" },
			{ item: "Copy" },
			{ item: "Paste" },
			{ item: "SelectAll" },
		],
	});

	const viewSubmenu = await Submenu.new({
		id: "view",
		text: "View",
		items: [
			autoCopyMenuItem,
			{ item: "Separator" },
			{
				id: "view_reload",
				text: "Reload",
				accelerator: "CmdOrCtrl+R",
				action: () => {
					window.location.reload();
				},
			},
		],
	});

	const windowSubmenu = await Submenu.new({
		id: "window",
		text: "Window",
		items: [
			{
				id: "window_minimize",
				text: "Minimize",
				accelerator: "CmdOrCtrl+M",
				action: () => {
					void minimizeDesktopAppWindow();
				},
			},
			{ item: "Maximize" },
			{ item: "Fullscreen" },
			{ item: "Separator" },
			{ item: "CloseWindow" },
		],
	});

	const helpSubmenu = await Submenu.new({
		id: "help",
		text: "Help",
		items: [
			{
				text: "About Loudio",
				item: {
					About: {
						name: "Loudio",
						version: appVersion,
						shortVersion: appVersion,
						copyright: "© Sudeepta Sarkar",
						credits: "Developed by Sudeepta Sarkar",
						icon: aboutIcon,
					},
				},
			},
			{ item: "Separator" },
			{
				id: "help_system_readiness",
				text: "System Readiness…",
				action: () => {
					void currentActions?.openSystemReadiness();
				},
			},
			{
				id: "help_bootstrap_runtime",
				text: "Run Runtime Bootstrap",
				action: () => {
					void currentActions?.bootstrapRuntime();
				},
			},
			{
				id: "help_open_logs",
				text: "Open Diagnostic Logs…",
				action: () => {
					void revealDiagnosticsLogs();
				},
			},
		],
	});

	const menu = await Menu.new({
		items: [fileSubmenu, editSubmenu, viewSubmenu, windowSubmenu, helpSubmenu],
	});

	return {
		menu,
		autoCopyItem: autoCopyMenuItem,
	};
}

async function applyDesktopAppMenu(actions: DesktopMenuActions): Promise<void> {
	// Point the already-installed handlers at the newest callbacks first, so an
	// early return below still leaves the menu wired to current state.
	currentActions = actions;

	if (!installedMenu) {
		const built = await buildMenu(await loadBrandIcon());
		await built.menu.setAsAppMenu();
		installedMenu = built;
	} else if (appliedAutoCopy !== actions.isAutoCopyEnabled) {
		// The check mark is updated in place: `setAsAppMenu` re-shows the GTK
		// menu bar on Linux, so rebuilding on every state change made it flash.
		await installedMenu.autoCopyItem.setChecked(actions.isAutoCopyEnabled);
	}

	appliedAutoCopy = actions.isAutoCopyEnabled;
}

export async function setupDesktopAppMenu(
	actions: DesktopMenuActions,
): Promise<void> {
	if (!isTauriRuntime()) return;

	// React re-runs this effect on every settings change; serialising keeps
	// concurrent rebuilds from interleaving their native menu mutations.
	const pending = menuSetupQueue.then(
		() => applyDesktopAppMenu(actions),
		() => applyDesktopAppMenu(actions),
	);
	menuSetupQueue = pending.catch(() => {});

	return pending;
}
