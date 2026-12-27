"use client";

import { useEffect, useState, type PointerEvent } from "react";
import {
	ChevronLeft,
	ChevronRight,
	CodeXml,
	Copy,
	MessageCircle,
	Mic,
	Minus,
	PanelLeft,
	Square,
	X,
	type LucideIcon,
} from "lucide-react";

import { AppMenu } from "@/components/home/AppMenu";
import {
	closeDesktopAppWindow,
	expandDesktopAppWindow,
	isLinuxDesktop,
	isWindowsDesktop,
	minimizeDesktopAppWindow,
	resizeDesktopAppWindow,
	watchWindowFull,
} from "@/lib/tauri";

export type Area = "voice" | "chat" | "code";

const AREAS: Array<{ id: Area; label: string; icon: LucideIcon }> = [
	{ id: "voice", label: "Voice", icon: Mic },
	{ id: "chat", label: "Chat", icon: MessageCircle },
	{ id: "code", label: "Code", icon: CodeXml },
];

interface WindowBarProps {
	area: Area;
	onArea: (area: Area) => void;
	isAutoCopy: boolean;
	hasSidebar: boolean;
	onToggleSidebar: () => void;
	/** The hidden sidebar is shown for as long as the pointer is on it. */
	isPeeking: boolean;
	onSidebarEnter: (event: PointerEvent) => void;
	onSidebarLeave: () => void;
	canGoBack: boolean;
	canGoForward: boolean;
	onBack: () => void;
	onForward: () => void;
}

/** Linux: close, minimise and expand, where macOS puts its own. On a Mac the
 *  system draws them, and here the place is only kept free. Windows has them at
 *  the other side: `CaptionButtons`. */
function WindowButtons() {
	const [isDrawn, setIsDrawn] = useState<boolean>(false);
	useEffect(() => {
		if (!isLinuxDesktop()) return;
		setIsDrawn(true);
		// The page rounds the window's corners too, unless it fills the screen.
		const root = document.documentElement;
		root.classList.add("own-window");
		return watchWindowFull((isFull) => root.classList.toggle("window-full", isFull));
	}, []);
	if (!isDrawn) return <div className="window-lights" aria-hidden="true" />;
	return (
		<div className="window-lights">
			<button type="button" className="light light-close" aria-label="Close" onClick={() => void closeDesktopAppWindow()}>
				<span aria-hidden="true">×</span>
			</button>
			<button
				type="button"
				className="light light-minimise"
				aria-label="Minimise"
				onClick={() => void minimizeDesktopAppWindow()}>
				<span aria-hidden="true">−</span>
			</button>
			<button type="button" className="light light-expand" aria-label="Expand" onClick={() => void expandDesktopAppWindow()}>
				<span aria-hidden="true">+</span>
			</button>
		</div>
	);
}

/** Windows: minimise, maximise and close at the top right of the window. */
export function CaptionButtons() {
	const [isDrawn, setIsDrawn] = useState<boolean>(false);
	const [isFull, setIsFull] = useState<boolean>(false);
	useEffect(() => {
		if (!isWindowsDesktop()) return;
		setIsDrawn(true);
		document.documentElement.classList.add("caption-window");
		return watchWindowFull(setIsFull);
	}, []);
	if (!isDrawn) return null;
	const Expand = isFull ? Copy : Square;
	return (
		// As Windows' own: pressing one leaves the cursor in the text being written.
		<div className="caption-buttons" onMouseDown={(event) => event.preventDefault()}>
			<button type="button" aria-label="Minimise" onClick={() => void minimizeDesktopAppWindow()}>
				<Minus size={16} strokeWidth={1.2} aria-hidden="true" />
			</button>
			<button type="button" aria-label={isFull ? "Restore" : "Maximise"} onClick={() => void expandDesktopAppWindow()}>
				<Expand size={13} strokeWidth={1.4} className={isFull ? "caption-restore" : undefined} aria-hidden="true" />
			</button>
			<button type="button" className="caption-close" aria-label="Close" onClick={() => void closeDesktopAppWindow()}>
				<X size={17} strokeWidth={1.2} aria-hidden="true" />
			</button>
		</div>
	);
}

// The corners last, so that they lie over the sides.
const EDGES = ["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"] as const;

/** Where a window without a frame is resized. Shown by the styles on Linux only:
 *  on Windows the window itself has edges to pull. */
export function WindowEdges() {
	return EDGES.map((side) => (
		<div
			key={side}
			className={`window-edge window-edge-${side.toLowerCase()}`}
			onMouseDown={(event) => {
				if (event.button === 0) void resizeDesktopAppWindow(side);
			}}
		/>
	));
}

/** The row at the top left of the window, the same on every desktop. */
export function WindowBar({
	area,
	onArea,
	isAutoCopy,
	hasSidebar,
	onToggleSidebar,
	isPeeking,
	onSidebarEnter,
	onSidebarLeave,
	canGoBack,
	canGoForward,
	onBack,
	onForward,
}: WindowBarProps) {
	return (
		<div className="window-bar" data-tauri-drag-region>
			<WindowButtons />
			<AppMenu
				isAutoCopy={isAutoCopy}
				isOff={(command) =>
					(command === "back" && !canGoBack) ||
					(command === "forward" && !canGoForward) ||
					// The panels are beside a task.
					(command.startsWith("pane-") && area !== "code")
				}
			/>
			<button
				type="button"
				className="bar-btn"
				// Over the open sidebar the label would cover its first row.
				data-tip={isPeeking ? undefined : hasSidebar ? "Hide the sidebar" : "Show the sidebar"}
				aria-label={hasSidebar ? "Hide the sidebar" : "Show the sidebar"}
				onPointerEnter={onSidebarEnter}
				onPointerLeave={onSidebarLeave}
				onClick={onToggleSidebar}>
				<PanelLeft size={16} strokeWidth={1.6} aria-hidden="true" />
			</button>
			<button
				type="button"
				className="bar-btn bar-step"
				data-tip="Back"
				aria-label="Back"
				disabled={!canGoBack}
				onClick={onBack}>
				<ChevronLeft size={18} strokeWidth={1.6} aria-hidden="true" />
			</button>
			<button
				type="button"
				className="bar-btn bar-step"
				data-tip="Forward"
				aria-label="Forward"
				disabled={!canGoForward}
				onClick={onForward}>
				<ChevronRight size={18} strokeWidth={1.6} aria-hidden="true" />
			</button>
			<div className="window-areas" role="tablist" aria-label="Area">
				{AREAS.map(({ id, label, icon: Icon }) => (
					<button
						key={id}
						type="button"
						role="tab"
						className="bar-btn"
						data-tip={label}
						aria-label={label}
						aria-selected={area === id}
						onClick={() => onArea(id)}>
						<Icon size={16} strokeWidth={1.6} aria-hidden="true" />
					</button>
				))}
			</div>
		</div>
	);
}
