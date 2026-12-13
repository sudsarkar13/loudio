"use client";

import { defaultWindowIcon, getVersion } from "@tauri-apps/api/app";
import { Image } from "@tauri-apps/api/image";
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";

import { APP_MENUS, type AppCommand, type AppMenuItem, type SystemItem } from "@/lib/app-menu";
import { isLinuxDesktop, isTauriRuntime } from "@/lib/tauri";

export interface DesktopMenuActions {
	onCommand: (command: AppCommand) => void;
	isAutoCopyEnabled: boolean;
}

/**
 * What the installed menu does. Its items are made once and never again, so
 * they must not hold on to an `actions` of their own: React gives a new one
 * whenever a callback changes.
 */
let currentActions: DesktopMenuActions | null = null;

let autoCopyItem: CheckMenuItem | null = null;
/** The tick shown now, to leave the menu alone when nothing changed. */
let appliedAutoCopy: boolean | null = null;
let menuSetupQueue: Promise<void> = Promise.resolve();

type MenuIcon = InstanceType<typeof Image> | undefined;

/** The mark, sized for the About dialog. */
async function loadBrandIcon(): Promise<MenuIcon> {
	try {
		const answer = await fetch("/loudio-logo.png");
		if (answer.ok) return await Image.fromBytes(new Uint8Array(await answer.arrayBuffer()));
	} catch {
		// The window's own icon does.
	}
	return (await defaultWindowIcon().catch(() => null)) ?? undefined;
}

type NativeItem = MenuItem | CheckMenuItem | PredefinedMenuItem;

async function systemItem(item: SystemItem, version: string, icon: MenuIcon): Promise<NativeItem> {
	if (item !== "About") return PredefinedMenuItem.new({ item });
	return PredefinedMenuItem.new({
		text: "About Loudio",
		item: {
			About: {
				name: "Loudio",
				version,
				shortVersion: version,
				copyright: "© Sudeepta Sarkar",
				credits: "Developed by Sudeepta Sarkar",
				icon,
			},
		},
	});
}

async function nativeItem(item: AppMenuItem, version: string, icon: MenuIcon): Promise<NativeItem | null> {
	if (item === "line") return PredefinedMenuItem.new({ item: "Separator" });
	// One a system does not have is left out.
	if ("system" in item) return systemItem(item.system, version, icon).catch(() => null);
	const options = {
		id: item.command,
		text: item.label,
		accelerator: item.keys?.replace("Mod", "CmdOrCtrl"),
		action: () => currentActions?.onCommand(item.command),
	};
	if (item.command !== "auto-copy") return MenuItem.new(options);
	autoCopyItem = await CheckMenuItem.new({ ...options, checked: currentActions?.isAutoCopyEnabled ?? false });
	return autoCopyItem;
}

async function installMenu(): Promise<void> {
	const isMac = /mac/i.test(navigator.userAgent);
	// Read from the bundle, so the About box can never disagree with the build.
	const [version, icon] = await Promise.all([getVersion().catch(() => ""), loadBrandIcon()]);
	const menus: Submenu[] = [];
	for (const menu of APP_MENUS.filter((one) => isMac || !one.onlyMac)) {
		// Elsewhere there is no menu named after the app: its own go in File.
		const items: AppMenuItem[] =
			!isMac && menu.title === "File" ?
				[...menu.items, "line", { command: "settings", label: "Settings…", keys: "Mod+," }, { system: "Quit" }]
			:	menu.items;
		const native: NativeItem[] = [];
		for (const item of items) {
			const made = await nativeItem(item, version, icon);
			if (made) native.push(made);
		}
		menus.push(await Submenu.new({ id: menu.title.toLowerCase(), text: menu.title, items: native }));
	}
	await (await Menu.new({ items: menus })).setAsAppMenu();
}

async function applyDesktopAppMenu(actions: DesktopMenuActions): Promise<void> {
	// First, so that the installed menu always does what the app does now.
	currentActions = actions;
	if (!autoCopyItem) await installMenu();
	else if (appliedAutoCopy !== actions.isAutoCopyEnabled) await autoCopyItem.setChecked(actions.isAutoCopyEnabled);
	appliedAutoCopy = actions.isAutoCopyEnabled;
}

export async function setupDesktopAppMenu(actions: DesktopMenuActions): Promise<void> {
	// Linux has no menu bar: the shortcuts work in the window.
	if (!isTauriRuntime() || isLinuxDesktop()) return;

	// React runs this on every settings change; one after the other keeps two
	// from making the menu at once.
	const pending = menuSetupQueue.then(
		() => applyDesktopAppMenu(actions),
		() => applyDesktopAppMenu(actions),
	);
	menuSetupQueue = pending.catch(() => {});
	return pending;
}
