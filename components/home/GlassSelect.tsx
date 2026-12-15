"use client";

import {
	Children,
	isValidElement,
	useEffect,
	useId,
	useLayoutEffect,
	useRef,
	useState,
	type CSSProperties,
	type KeyboardEvent,
	type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";
import clsx from "clsx";

interface Choice {
	value: string;
	label: string;
}

const MENU_MAX_HEIGHT = 320;
const MENU_GAP = 6;
const EDGE = 8;
/** Matches the closing animation in globals.css. */
const CLOSE_MS = 130;

/** Reads the `<option>` children a native select would have been given. */
function readChoices(children: ReactNode): Choice[] {
	const choices: Choice[] = [];
	Children.forEach(children, (child) => {
		if (!isValidElement<{ value?: string; children?: ReactNode }>(child)) return;
		const label = Children.toArray(child.props.children).join("");
		choices.push({ value: child.props.value ?? label, label });
	});
	return choices;
}

/**
 * A drop-down with a frosted-glass list that opens and closes smoothly, which
 * a desktop's own list does not. Takes the same `<option>` children as a `<select>`.
 */
export function GlassSelect({
	label,
	value,
	onChange,
	children,
}: {
	label: string;
	value: string;
	onChange: (value: string) => void;
	children: ReactNode;
}) {
	const choices = readChoices(children);
	const listId = useId();
	const triggerRef = useRef<HTMLButtonElement>(null);
	const menuRef = useRef<HTMLUListElement>(null);
	const [open, setOpen] = useState(false);
	// Still on screen while it fades away.
	const [isClosing, setIsClosing] = useState(false);
	const [active, setActive] = useState(0);
	const [menuStyle, setMenuStyle] = useState<CSSProperties>({});

	const selected = Math.max(
		choices.findIndex((choice) => choice.value === value),
		0,
	);

	function openMenu(): void {
		// Keys go to the button, so it has to hold focus however it was opened.
		triggerRef.current?.focus();
		setActive(selected);
		setIsClosing(false);
		setOpen(true);
	}

	function closeMenu(): void {
		setOpen(false);
		setIsClosing(true);
	}

	useEffect(() => {
		if (!isClosing) return;
		const timer = window.setTimeout(() => setIsClosing(false), CLOSE_MS);
		return () => window.clearTimeout(timer);
	}, [isClosing]);

	function choose(index: number): void {
		const choice = choices[index];
		if (choice) onChange(choice.value);
		closeMenu();
	}

	// Sits under the button, or above it when there is no room below.
	useLayoutEffect(() => {
		if (!open || !triggerRef.current) return;
		const rect = triggerRef.current.getBoundingClientRect();
		const below = window.innerHeight - rect.bottom - EDGE - MENU_GAP;
		const above = rect.top - EDGE - MENU_GAP;
		const wanted = Math.min(MENU_MAX_HEIGHT, choices.length * 34 + 12);
		const placeAbove = below < wanted && above > below;
		setMenuStyle({
			left: rect.left,
			minWidth: rect.width,
			maxHeight: Math.min(MENU_MAX_HEIGHT, placeAbove ? above : below),
			...(placeAbove ?
				{ bottom: window.innerHeight - rect.top + MENU_GAP }
			:	{ top: rect.bottom + MENU_GAP }),
		});
	}, [open, choices.length]);

	// A press elsewhere, a resize or a scroll outside the list closes it.
	useEffect(() => {
		if (!open) return;
		const close = (event: Event): void => {
			const target = event.target as Node;
			if (menuRef.current?.contains(target) || triggerRef.current?.contains(target)) return;
			closeMenu();
		};
		const closeOnResize = (): void => closeMenu();
		document.addEventListener("pointerdown", close);
		document.addEventListener("scroll", close, true);
		window.addEventListener("resize", closeOnResize);
		return () => {
			document.removeEventListener("pointerdown", close);
			document.removeEventListener("scroll", close, true);
			window.removeEventListener("resize", closeOnResize);
		};
	}, [open]);

	useEffect(() => {
		if (open) menuRef.current?.children[active]?.scrollIntoView({ block: "nearest" });
	}, [open, active]);

	function onKeyDown(event: KeyboardEvent<HTMLButtonElement>): void {
		const last = choices.length - 1;
		if (!open) {
			if (["ArrowDown", "ArrowUp", "Enter", " "].includes(event.key)) {
				event.preventDefault();
				openMenu();
			}
			return;
		}
		switch (event.key) {
			case "ArrowDown":
				setActive((index) => Math.min(index + 1, last));
				break;
			case "ArrowUp":
				setActive((index) => Math.max(index - 1, 0));
				break;
			case "Home":
				setActive(0);
				break;
			case "End":
				setActive(last);
				break;
			case "Enter":
			case " ":
				choose(active);
				break;
			case "Escape":
				// Only the list closes, not the Settings window behind it.
				event.stopPropagation();
				closeMenu();
				break;
			case "Tab":
				closeMenu();
				return;
			default: {
				if (event.key.length !== 1 || event.ctrlKey || event.metaKey) return;
				const typed = event.key.toLowerCase();
				const next = choices.findIndex(
					(choice, index) => index > active && choice.label.toLowerCase().startsWith(typed),
				);
				const first = choices.findIndex((choice) => choice.label.toLowerCase().startsWith(typed));
				const target = next >= 0 ? next : first;
				if (target >= 0) setActive(target);
			}
		}
		event.preventDefault();
	}

	return (
		<>
			<button
				ref={triggerRef}
				type="button"
				className="select glass-select-trigger"
				role="combobox"
				aria-label={label}
				aria-haspopup="listbox"
				aria-expanded={open}
				aria-controls={open ? listId : undefined}
				aria-activedescendant={open ? `${listId}-${active}` : undefined}
				onClick={() => (open ? closeMenu() : openMenu())}
				onKeyDown={onKeyDown}>
				<span>{choices[selected]?.label}</span>
				<ChevronDown size={14} aria-hidden="true" />
			</button>
			{open || isClosing ?
				createPortal(
					<ul
						ref={menuRef}
						id={listId}
						role="listbox"
						aria-label={label}
						className={clsx("glass-menu", isClosing && "is-closing", menuStyle.bottom !== undefined && "is-above")}
						style={menuStyle}>
						{choices.map((choice, index) => (
							<li
								key={`${choice.value}-${index}`}
								id={`${listId}-${index}`}
								role="option"
								aria-selected={index === selected}
								className={clsx("glass-option", index === active && "is-active")}
								onMouseEnter={() => setActive(index)}
								onMouseDown={(event) => event.preventDefault()}
								onClick={() => choose(index)}>
								<span>{choice.label}</span>
								{index === selected ?
									<Check size={14} aria-hidden="true" />
								:	null}
							</li>
						))}
					</ul>,
					document.body,
				)
			:	null}
		</>
	);
}
