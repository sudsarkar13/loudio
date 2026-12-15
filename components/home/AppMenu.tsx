"use client";

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronRight, Menu } from "lucide-react";

import { useCover } from "@/components/home/useCover";
import { sendCommand } from "@/components/home/windowCommands";
import { APP_MENUS, type AppCommand, type AppMenuItem, type SystemItem } from "@/lib/app-menu";
import {
	closeDesktopApp,
	closeDesktopAppWindow,
	editText,
	expandDesktopAppWindow,
	hasOwnWindowFrame,
	minimizeDesktopAppWindow,
	toggleDesktopAppFullscreen,
} from "@/lib/tauri";

interface Row {
	label: string;
	keys?: string;
	run: () => void;
	isOff?: boolean;
	isChecked?: boolean;
}

/** What the system does on a Mac. One that is missing here is left out. */
const SYSTEM_ROWS: Partial<Record<SystemItem, Row>> = {
	About: { label: "About Loudio", run: () => sendCommand("about") },
	Quit: { label: "Quit", keys: "Ctrl+Q", run: () => void closeDesktopApp() },
	CloseWindow: { label: "Close Window", run: () => void closeDesktopAppWindow() },
	Undo: { label: "Undo", keys: "Ctrl+Z", run: () => void editText("Undo") },
	Redo: { label: "Redo", keys: "Ctrl+Shift+Z", run: () => void editText("Redo") },
	Cut: { label: "Cut", keys: "Ctrl+X", run: () => void editText("Cut") },
	Copy: { label: "Copy", keys: "Ctrl+C", run: () => void editText("Copy") },
	Paste: { label: "Paste", keys: "Ctrl+V", run: () => void editText("Paste") },
	SelectAll: { label: "Select All", keys: "Ctrl+A", run: () => void editText("SelectAll") },
	Minimize: { label: "Minimize", run: () => void minimizeDesktopAppWindow() },
	Maximize: { label: "Maximize", run: () => void expandDesktopAppWindow() },
	Fullscreen: { label: "Full Screen", run: () => void toggleDesktopAppFullscreen() },
};

const MENUS = APP_MENUS.filter((menu) => !menu.onlyMac);
/** On a Mac in the menu named after the app; here at the foot of the list. */
const OWN_ITEMS = APP_MENUS.filter((menu) => menu.onlyMac).flatMap((menu) => menu.items.filter((item) => item !== "line"));

/** Long enough to cross other rows on the way to an open menu. */
const HOVER_MS = 150;
const EDGE = 8;

interface AppMenuProps {
	isAutoCopy: boolean;
	isOff: (command: AppCommand) => boolean;
}

/** The app's menus behind one button, where no menu bar shows them. */
export function AppMenu(props: AppMenuProps) {
	const [isShown, setIsShown] = useState<boolean>(false);
	useEffect(() => setIsShown(hasOwnWindowFrame()), []);
	const [isOpen, setIsOpen] = useState<boolean>(false);
	const button = useRef<HTMLButtonElement>(null);
	// Where the cursor was, for Cut, Copy and Paste.
	const before = useRef<HTMLElement | null>(null);
	if (!isShown) return null;

	return (
		<>
			<button
				ref={button}
				type="button"
				className="bar-btn"
				data-tip={isOpen ? undefined : "Menu"}
				aria-label="Menu"
				aria-haspopup="menu"
				aria-expanded={isOpen}
				// Keeps the cursor and the selected text where they are.
				onMouseDown={(event) => event.preventDefault()}
				onClick={() => {
					if (!isOpen) before.current = document.activeElement as HTMLElement | null;
					setIsOpen(!isOpen);
				}}>
				<Menu size={16} strokeWidth={1.6} aria-hidden="true" />
			</button>
			{isOpen && button.current ?
				<MenuPanel
					{...props}
					anchor={button.current}
					onClose={() => {
						setIsOpen(false);
						before.current?.focus();
					}}
				/>
			:	null}
		</>
	);
}

function MenuPanel({ anchor, isAutoCopy, isOff, onClose }: AppMenuProps & { anchor: HTMLElement; onClose: () => void }) {
	useCover();
	const [openTitle, setOpenTitle] = useState<string | null>(null);
	const panel = useRef<HTMLDivElement>(null);
	const list = useRef<HTMLDivElement>(null);
	const sub = useRef<HTMLDivElement>(null);
	const hover = useRef<number>(0);
	const latestClose = useRef(onClose);
	useEffect(() => {
		latestClose.current = onClose;
	});

	useEffect(() => {
		list.current?.querySelector("button")?.focus();
		const onPress = (event: MouseEvent) => {
			const target = event.target as Node;
			if (!panel.current?.contains(target) && !anchor.contains(target)) latestClose.current();
		};
		document.addEventListener("mousedown", onPress);
		return () => {
			document.removeEventListener("mousedown", onPress);
			window.clearTimeout(hover.current);
		};
	}, [anchor]);

	// Beside its row, and inside the window.
	useLayoutEffect(() => {
		const menu = sub.current;
		const row = list.current?.querySelector('[aria-expanded="true"]');
		if (!menu || !row) return;
		const top = Math.min(row.getBoundingClientRect().top - 6, window.innerHeight - menu.offsetHeight - EDGE);
		menu.style.top = `${Math.max(EDGE, top)}px`;
		menu.style.left = `${(list.current as HTMLElement).getBoundingClientRect().right + 4}px`;
	}, [openTitle]);

	const openSoon = (title: string | null) => {
		window.clearTimeout(hover.current);
		hover.current = window.setTimeout(() => setOpenTitle(title), HOVER_MS);
	};
	const openNow = (title: string) => {
		window.clearTimeout(hover.current);
		setOpenTitle(title);
	};

	const onKeyDown = (event: React.KeyboardEvent) => {
		const focused = document.activeElement as HTMLButtonElement;
		const inSub = sub.current?.contains(focused) ?? false;
		const rows = [...((inSub ? sub : list).current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
		const at = rows.indexOf(focused);
		if (event.key === "ArrowDown") rows[(at + 1) % rows.length]?.focus();
		else if (event.key === "ArrowUp") rows[(Math.max(at, 0) - 1 + rows.length) % rows.length]?.focus();
		else if (event.key === "ArrowRight" && !inSub && focused.dataset.title) {
			openNow(focused.dataset.title);
			window.setTimeout(() => sub.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus(), 0);
		} else if (event.key === "ArrowLeft" && inSub) {
			list.current?.querySelector<HTMLButtonElement>('[aria-expanded="true"]')?.focus();
			setOpenTitle(null);
		} else if (event.key === "Escape" || event.key === "Tab") onClose();
		else return;
		event.preventDefault();
		event.stopPropagation();
	};

	const rowFor = (item: Exclude<AppMenuItem, "line">): Row | undefined =>
		"system" in item ?
			SYSTEM_ROWS[item.system]
		:	{
				label: item.label,
				keys: item.keys?.replace("Mod", "Ctrl"),
				run: () => sendCommand(item.command),
				isOff: isOff(item.command),
				isChecked: item.command === "auto-copy" && isAutoCopy,
			};
	const draw = (item: AppMenuItem, index: number) => {
		if (item === "line") return <hr key={index} />;
		const row = rowFor(item);
		if (!row) return null;
		return (
			<button
				key={index}
				type="button"
				role="menuitem"
				disabled={row.isOff}
				onClick={() => {
					onClose();
					row.run();
				}}>
				<span>{row.label}</span>
				{row.isChecked ?
					<Check size={14} className="work-menu-check" aria-label="On" />
				:	null}
				{row.keys ?
					<kbd>{row.keys}</kbd>
				:	null}
			</button>
		);
	};

	const box = anchor.getBoundingClientRect();
	const opened = MENUS.find((menu) => menu.title === openTitle);
	return createPortal(
		<div
			ref={panel}
			onKeyDown={onKeyDown}
			onMouseDown={(event) => event.preventDefault()}
			// One row is lit, whether by the mouse or the keys.
			onMouseOver={(event) => (event.target as Element).closest("button")?.focus()}>
			<div ref={list} className="work-menu app-menu" role="menu" aria-label="Menu" style={{ left: box.left, top: box.bottom + 6 }}>
				{MENUS.map(({ title }) => (
					<button
						key={title}
						type="button"
						role="menuitem"
						aria-haspopup="menu"
						aria-expanded={title === openTitle}
						data-title={title}
						onMouseEnter={() => openSoon(title)}
						onClick={() => openNow(title)}>
						<span>{title}</span>
						<ChevronRight size={14} aria-hidden="true" />
					</button>
				))}
				<hr />
				<div onMouseEnter={() => openSoon(null)}>{OWN_ITEMS.map(draw)}</div>
			</div>
			{opened ?
				<div
					ref={sub}
					className="work-menu app-menu"
					role="menu"
					aria-label={opened.title}
					onMouseEnter={() => window.clearTimeout(hover.current)}>
					{opened.items.map(draw)}
				</div>
			:	null}
		</div>,
		document.body,
	);
}
