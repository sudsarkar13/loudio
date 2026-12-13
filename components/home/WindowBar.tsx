"use client";

import { useEffect, useState } from "react";
import { ArrowLeft, ArrowRight, Code, MessageCircle, Mic, PanelLeft, type LucideIcon } from "lucide-react";

import {
	closeDesktopAppWindow,
	expandDesktopAppWindow,
	isLinuxDesktop,
	minimizeDesktopAppWindow,
	watchWindowFull,
} from "@/lib/tauri";

export type Area = "voice" | "chat" | "code";

const AREAS: Array<{ id: Area; label: string; icon: LucideIcon }> = [
	{ id: "voice", label: "Voice", icon: Mic },
	{ id: "chat", label: "Chat", icon: MessageCircle },
	{ id: "code", label: "Code", icon: Code },
];

interface WindowBarProps {
	area: Area;
	onArea: (area: Area) => void;
	hasSidebar: boolean;
	onToggleSidebar: () => void;
	canGoBack: boolean;
	canGoForward: boolean;
	onBack: () => void;
	onForward: () => void;
}

/** Close, minimise and expand, where macOS puts its own. On a Mac the system
 *  draws them; here the place is only kept free. */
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

/** The row at the top left of the window, the same on every desktop. */
export function WindowBar({
	area,
	onArea,
	hasSidebar,
	onToggleSidebar,
	canGoBack,
	canGoForward,
	onBack,
	onForward,
}: WindowBarProps) {
	return (
		<div className="window-bar" data-tauri-drag-region>
			<WindowButtons />
			<button
				type="button"
				className="bar-btn"
				data-tip={hasSidebar ? "Hide the sidebar" : "Show the sidebar"}
				aria-label={hasSidebar ? "Hide the sidebar" : "Show the sidebar"}
				onClick={onToggleSidebar}>
				<PanelLeft size={16} aria-hidden="true" />
			</button>
			<button type="button" className="bar-btn" data-tip="Back" aria-label="Back" disabled={!canGoBack} onClick={onBack}>
				<ArrowLeft size={16} aria-hidden="true" />
			</button>
			<button
				type="button"
				className="bar-btn"
				data-tip="Forward"
				aria-label="Forward"
				disabled={!canGoForward}
				onClick={onForward}>
				<ArrowRight size={16} aria-hidden="true" />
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
						<Icon size={16} aria-hidden="true" />
					</button>
				))}
			</div>
		</div>
	);
}
