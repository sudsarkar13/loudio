"use client";

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";

import { CaptionButtons, WindowBar, WindowEdges, type Area } from "@/components/home/WindowBar";
import { SidebarGrip } from "@/components/home/SidebarGrip";
import { useSidebarPeek } from "@/components/home/useSidebarPeek";
import { useCommand } from "@/components/home/windowCommands";
import { fillDesktopAppWindow } from "@/lib/tauri";

import {
	NAV_GROUPS,
	SETTINGS_PAGE,
	type NavItem,
	type PageId,
} from "@/components/home/nav";

interface AppShellProps {
	page: PageId;
	onNavigate: (page: PageId) => void;
	area: Area;
	onArea: (area: Area) => void;
	/** A page is shown for a moment only: the window keeps its size. */
	isPassing?: boolean;
	/** Ticked in the menu. */
	isAutoCopy: boolean;
	/** The back and forward buttons. */
	trail: { canGoBack: boolean; canGoForward: boolean; back: () => void; forward: () => void };
	/** In place of Loudio's pages, in Chat and Code. */
	sidebar?: ReactNode;
	/** Shown above the page, for notices that belong to the whole app. */
	notice?: ReactNode;
	/** A round button in the sidebar's corner, above the line over Settings. */
	sidebarCorner?: ReactNode;
	/** Shown at the foot of the sidebar, above Settings. */
	sidebarFoot?: ReactNode;
	/** The page lays itself out edge to edge, with its own scrolling. */
	fullBleed?: boolean;
	children: ReactNode;
}

function NavButton({
	item,
	active,
	onNavigate,
	shortcut,
}: {
	item: NavItem;
	active: boolean;
	onNavigate: (page: PageId) => void;
	/** Shown at the end of the row, as the platform writes it. */
	shortcut?: { label: string; aria: string };
}) {
	const Icon = item.icon;
	return (
		<button
			type="button"
			className={active ? "app-nav-item app-nav-item-active" : "app-nav-item"}
			aria-current={active ? "page" : undefined}
			aria-keyshortcuts={shortcut?.aria}
			onClick={() => onNavigate(item.id)}>
			<Icon size={17} aria-hidden="true" />
			<span>{item.label}</span>
			{shortcut ?
				<kbd className="app-nav-shortcut">{shortcut.label}</kbd>
			:	null}
		</button>
	);
}

/** ⌘ + , on a Mac, Ctrl + , elsewhere; known only once running in the window. */
function useSettingsShortcut(): { label: string; aria: string } | undefined {
	const [shortcut, setShortcut] = useState<{ label: string; aria: string }>();
	useEffect(() => {
		setShortcut(
			/mac/i.test(navigator.userAgent) ?
				{ label: "⌘ + ,", aria: "Meta+Comma" }
			:	{ label: "Ctrl + ,", aria: "Control+Comma" },
		);
	}, []);
	return shortcut;
}

const SIDEBAR_KEY = "loudio:sidebar";

export function AppShell({
	page,
	onNavigate,
	area,
	onArea,
	isPassing = false,
	isAutoCopy,
	trail,
	sidebar,
	notice,
	sidebarCorner,
	sidebarFoot,
	fullBleed = false,
	children,
}: AppShellProps) {
	const settingsShortcut = useSettingsShortcut();
	// The scrolling area stays while the page in it changes.
	const content = useRef<HTMLElement>(null);
	useLayoutEffect(() => {
		content.current?.scrollTo(0, 0);
	}, [page]);

	const [hasSidebar, setHasSidebar] = useState<boolean>(true);
	const [isStill, setIsStill] = useState<boolean>(true);
	useEffect(() => setHasSidebar(window.localStorage.getItem(SIDEBAR_KEY) !== "hidden"), []);
	const toggleSidebar = () => {
		window.localStorage.setItem(SIDEBAR_KEY, hasSidebar ? "hidden" : "shown");
		setHasSidebar(!hasSidebar);
		setIsStill(false);
	};

	const peek = useSidebarPeek(!hasSidebar);
	useEffect(() => {
		if (peek.isPeeking) setIsStill(false);
	}, [peek.isPeeking]);

	// Chat and Code open filling the screen. After that the size is the person's:
	// neither going between the two nor back to Voice changes it.
	const isWork = area !== "voice" && !isPassing;
	useEffect(() => {
		if (isWork) void fillDesktopAppWindow().catch(() => undefined);
	}, [isWork]);

	// A smaller window can narrow the sidebar; hidden, it must not slide for that.
	useEffect(() => {
		const hold = () => setIsStill(true);
		window.addEventListener("resize", hold);
		return () => window.removeEventListener("resize", hold);
	}, []);

	useCommand((command) => {
		if (command === "sidebar") toggleSidebar();
	});

	return (
		<div className={`app-root${hasSidebar ? "" : " app-root-wide"}${peek.isPeeking ? " app-root-peek" : ""}${isStill && !peek.isPeeking ? " app-root-still" : ""}`}>
			<WindowEdges />
			<CaptionButtons />
			<WindowBar
				area={area}
				onArea={onArea}
				isAutoCopy={isAutoCopy}
				hasSidebar={hasSidebar}
				onToggleSidebar={toggleSidebar}
				isPeeking={peek.isPeeking}
				onSidebarEnter={peek.onButtonEnter}
				onSidebarLeave={peek.onButtonLeave}
				canGoBack={trail.canGoBack}
				canGoForward={trail.canGoForward}
				onBack={trail.back}
				onForward={trail.forward}
			/>
			<nav className="app-sidebar" aria-label="Loudio">
				<div className="side-top" data-tauri-drag-region />
				{sidebar ?? (
				<div className="app-nav">
					{NAV_GROUPS.map((group, index) => (
						<div key={group.title} className="app-nav-group" role="group" aria-label={group.title}>
							<span
								className={index === 0 ? "app-nav-group-title app-brand" : "app-nav-group-title"}
								aria-hidden="true">
								{index === 0 ?
									// eslint-disable-next-line @next/next/no-img-element
									<img src="/loudio-logo-mono-light.png" alt="" width={40} height={40} />
								:	null}
								{group.title}
							</span>
							{group.items.map((item) => (
								<NavButton
									key={item.id}
									item={item}
									active={page === item.id}
									onNavigate={onNavigate}
								/>
							))}
						</div>
					))}
				</div>
				)}
				{sidebarCorner}
				<div className="app-nav-foot">
					{sidebarFoot}
					<NavButton
						item={SETTINGS_PAGE}
						active={page === SETTINGS_PAGE.id}
						onNavigate={onNavigate}
						shortcut={settingsShortcut}
					/>
				</div>
				<SidebarGrip />
			</nav>
			<div className="app-main">
				{sidebar ? null : <div className="window-strip" data-tauri-drag-region />}
				<main
					ref={content}
					className={
						sidebar ? "app-content app-content-work"
						: fullBleed ? "app-content app-content-bleed"
						: "app-content"
					}>
					{notice}
					{children}
				</main>
			</div>
		</div>
	);
}
