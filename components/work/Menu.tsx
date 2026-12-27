"use client";

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Check, type LucideIcon } from "lucide-react";

import { useCover } from "@/components/home/useCover";

export interface MenuItem {
	label: string;
	hint?: string;
	icon?: LucideIcon;
	checked?: boolean;
	onPick: () => void;
}

const EDGE = 8;

/** A list of choices beside `anchor`, kept inside the window. */
export function MenuList({
	anchor,
	items,
	onClose,
	keepFocus = false,
}: {
	anchor: HTMLElement;
	items: Array<MenuItem | "line">;
	onClose: () => void;
	/** While typing: the arrow keys reach the list, the text box keeps the cursor. */
	keepFocus?: boolean;
}) {
	useCover();
	const list = useRef<HTMLDivElement>(null);
	const [at, setAt] = useState<{ left: number; top: number } | null>(null);

	useLayoutEffect(() => {
		const menu = list.current;
		if (!menu) return;
		const box = anchor.getBoundingClientRect();
		const below = box.bottom + 6;
		const fitsBelow = below + menu.offsetHeight + EDGE <= window.innerHeight;
		setAt({
			left: Math.max(EDGE, Math.min(box.left, window.innerWidth - menu.offsetWidth - EDGE)),
			top: fitsBelow ? below : Math.max(EDGE, box.top - menu.offsetHeight - 6),
		});
	}, [anchor, items.length]);

	// Once placed: while hidden to be measured, the list cannot take the focus,
	// and Enter then went to the button, which closed the list again.
	const isPlaced = at !== null;
	useEffect(() => {
		if (!keepFocus && isPlaced) list.current?.querySelector("button")?.focus();
	}, [keepFocus, isPlaced]);

	useEffect(() => {
		const onPress = (event: MouseEvent) => {
			const target = event.target as Node;
			if (!list.current?.contains(target) && !anchor.contains(target)) onClose();
		};
		const onKey = (event: KeyboardEvent) => {
			const buttons = [...(list.current?.querySelectorAll("button") ?? [])];
			if (event.key === "Escape") {
				event.preventDefault();
				event.stopPropagation();
				onClose();
				anchor.focus();
			} else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
				event.preventDefault();
				const now = buttons.indexOf(document.activeElement as HTMLButtonElement);
				const step = event.key === "ArrowDown" ? 1 : -1;
				const next = now < 0 ? (step > 0 ? 0 : buttons.length - 1) : now + step;
				buttons[(next + buttons.length) % buttons.length]?.focus();
			}
		};
		document.addEventListener("mousedown", onPress);
		document.addEventListener("keydown", onKey, true);
		return () => {
			document.removeEventListener("mousedown", onPress);
			document.removeEventListener("keydown", onKey, true);
		};
	}, [anchor, onClose]);

	return createPortal(
		<div
			ref={list}
			className="work-menu"
			role="menu"
			style={at ? { left: at.left, top: at.top } : { left: 0, top: 0, visibility: "hidden" }}>
			{items.map((item, index) =>
				item === "line" ?
					<hr key={`line-${index}`} />
				:	<button
						key={`${item.label}-${index}`}
						type="button"
						role="menuitem"
						onClick={() => {
							onClose();
							item.onPick();
						}}>
						{item.icon ?
							<item.icon size={15} aria-hidden="true" />
						:	null}
						<span>
							{item.label}
							{item.hint ?
								<small>{item.hint}</small>
							:	null}
						</span>
						{item.checked ?
							<Check size={14} className="work-menu-check" aria-label="Chosen" />
						:	null}
					</button>,
			)}
		</div>,
		document.body,
	);
}

/** A button that opens a list of choices. */
export function MenuButton({
	label,
	className = "work-icon",
	tip,
	items,
	children,
}: {
	label: string;
	className?: string;
	tip?: string;
	items: Array<MenuItem | "line">;
	children: ReactNode;
}) {
	const [anchor, setAnchor] = useState<HTMLElement | null>(null);
	return (
		<>
			<button
				type="button"
				className={className}
				data-tip={anchor ? undefined : tip}
				aria-label={label}
				aria-haspopup="menu"
				aria-expanded={anchor !== null}
				onClick={(event) => setAnchor(anchor ? null : event.currentTarget)}>
				{children}
			</button>
			{anchor ?
				<MenuList anchor={anchor} items={items} onClose={() => setAnchor(null)} />
			:	null}
		</>
	);
}
