"use client";

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";

import {
	NAV_GROUPS,
	SETTINGS_PAGE,
	type NavItem,
	type PageId,
} from "@/components/home/nav";

interface AppShellProps {
	page: PageId;
	onNavigate: (page: PageId) => void;
	/** Shown above the page, for notices that belong to the whole app. */
	notice?: ReactNode;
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

export function AppShell({
	page,
	onNavigate,
	notice,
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
	return (
		<div className="app-root">
			<nav className="app-sidebar" aria-label="Loudio">
				<div className="app-brand">
					{/* eslint-disable-next-line @next/next/no-img-element */}
					<img src="/loudio-logo.png" alt="" width={28} height={28} className="app-brand-logo" />
					Loudio
				</div>
				<div className="app-nav">
					{NAV_GROUPS.map((group) => (
						<div key={group.title} className="app-nav-group" role="group" aria-label={group.title}>
							<span className="app-nav-group-title" aria-hidden="true">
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
				<div className="app-nav-foot">
					{sidebarFoot}
					<NavButton
						item={SETTINGS_PAGE}
						active={page === SETTINGS_PAGE.id}
						onNavigate={onNavigate}
						shortcut={settingsShortcut}
					/>
				</div>
			</nav>
			<main
				ref={content}
				className={fullBleed ? "app-content app-content-bleed" : "app-content"}>
				{notice}
				{children}
			</main>
		</div>
	);
}
