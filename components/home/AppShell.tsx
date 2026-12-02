import type { ReactNode } from "react";

import {
	MAIN_PAGES,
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
}: {
	item: NavItem;
	active: boolean;
	onNavigate: (page: PageId) => void;
}) {
	const Icon = item.icon;
	return (
		<button
			type="button"
			className={active ? "app-nav-item app-nav-item-active" : "app-nav-item"}
			aria-current={active ? "page" : undefined}
			onClick={() => onNavigate(item.id)}>
			<Icon size={17} aria-hidden="true" />
			<span>{item.label}</span>
		</button>
	);
}

export function AppShell({
	page,
	onNavigate,
	notice,
	sidebarFoot,
	fullBleed = false,
	children,
}: AppShellProps) {
	return (
		<div className="app-root">
			<nav className="app-sidebar" aria-label="Loudio">
				<div className="app-brand">Loudio</div>
				<div className="app-nav">
					{MAIN_PAGES.map((item) => (
						<NavButton
							key={item.id}
							item={item}
							active={page === item.id}
							onNavigate={onNavigate}
						/>
					))}
				</div>
				<div className="app-nav-foot">
					{sidebarFoot}
					<NavButton
						item={SETTINGS_PAGE}
						active={page === SETTINGS_PAGE.id}
						onNavigate={onNavigate}
					/>
				</div>
			</nav>
			<main className={fullBleed ? "app-content app-content-bleed" : "app-content"}>
				{notice}
				{children}
			</main>
		</div>
	);
}
