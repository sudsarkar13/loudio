import { useEffect, useState, type ChangeEvent, type ReactNode } from "react";
import { Info, X } from "lucide-react";

import { GlassSelect } from "@/components/home/GlassSelect";
import { isAndroidRuntime } from "@/lib/tauri";

export function PageHeader({
	title,
	children,
}: {
	title: string;
	children?: ReactNode;
}) {
	return (
		<header className="page-head">
			<h1 data-own-words>{title}</h1>
			<div className="page-head-actions">{children}</div>
		</header>
	);
}

/** Hidden or shown, a page's intro hint, shared by the hint and its ⓘ button. */
const INTRO_EVENT = "loudio:intro-change";

function useIntroHidden(storageKey: string): [boolean, (hidden: boolean) => void] {
	// Hidden until the ⓘ is pressed: a description always on screen gets in the way.
	const read = () => typeof window === "undefined" || window.localStorage.getItem(storageKey) !== "false";
	const [hidden, setHidden] = useState<boolean>(read);
	useEffect(() => {
		const sync = () => setHidden(read());
		window.addEventListener(INTRO_EVENT, sync);
		return () => window.removeEventListener(INTRO_EVENT, sync);
		// eslint-disable-next-line react-hooks/exhaustive-deps
	}, [storageKey]);
	const change = (value: boolean) => {
		window.localStorage.setItem(storageKey, value ? "true" : "false");
		setHidden(value);
		window.dispatchEvent(new Event(INTRO_EVENT));
	};
	return [hidden, change];
}

/**
 * A short explanation at the top of a page. Closed, it stays out of the way;
 * the page's ⓘ button (`IntroInfo`) brings it back.
 */
export function IntroBanner({
	storageKey,
	title,
	children,
	examples,
}: {
	storageKey: string;
	title: string;
	children: ReactNode;
	examples?: ReactNode;
}) {
	const [hidden, setHidden] = useIntroHidden(storageKey);
	if (hidden) return null;

	return (
		<section className="intro-banner">
			<button
				type="button"
				className="intro-banner-close"
				aria-label="Dismiss"
				onClick={() => setHidden(true)}>
				<X size={14} />
			</button>
			<h2>{title}</h2>
			<p>{children}</p>
			{examples ?
				<div className="intro-banner-examples">{examples}</div>
			:	null}
		</section>
	);
}

/** The ⓘ in a page's header that opens or closes its intro hint. */
export function IntroInfo({ storageKey, label }: { storageKey: string; label: string }) {
	const [hidden, setHidden] = useIntroHidden(storageKey);
	return (
		<button
			type="button"
			className="info-btn"
			aria-label={label}
			aria-expanded={!hidden}
			title={label}
			onClick={() => setHidden(!hidden)}>
			<Info size={17} />
		</button>
	);
}

export function EmptyState({
	title,
	children,
}: {
	title: string;
	children?: ReactNode;
}) {
	return (
		<div className="empty-state">
			<strong>{title}</strong>
			{children ? <p>{children}</p> : null}
		</div>
	);
}

/** A titled card of settings. `info` is an explanation, not a setting: it
 *  stays behind an ⓘ beside the title until asked for. */
export function SettingGroup({ title, info, children }: { title?: string; info?: ReactNode; children: ReactNode }) {
	const [showInfo, setShowInfo] = useState<boolean>(false);
	return (
		<section className="setting-group">
			{title ?
				<h3 className="setting-group-title">
					{title}
					{info ?
						<button
							type="button"
							className="info-btn"
							aria-label={`About ${title}`}
							aria-expanded={showInfo}
							title={`About ${title}`}
							onClick={() => setShowInfo(!showInfo)}>
							<Info size={14} />
						</button>
					:	null}
				</h3>
			:	null}
			{info && showInfo ?
				<p className="setting-note setting-group-info">{info}</p>
			:	null}
			<div className="setting-card">{children}</div>
		</section>
	);
}

/** One setting: what it is on the left, how to change it on the right. */
export function SettingRow({
	title,
	hint,
	children,
}: {
	title: string;
	hint?: ReactNode;
	children?: ReactNode;
}) {
	return (
		<div className="setting-row">
			<div className="setting-row-text">
				<div className="setting-row-title">{title}</div>
				{hint ? <div className="setting-row-hint">{hint}</div> : null}
			</div>
			{children ? <div className="setting-row-control">{children}</div> : null}
		</div>
	);
}

export function Switch({
	checked,
	onChange,
	label,
	disabled,
}: {
	checked: boolean;
	onChange: (checked: boolean) => void;
	label: string;
	disabled?: boolean;
}) {
	return (
		<button
			type="button"
			role="switch"
			aria-checked={checked}
			aria-label={label}
			disabled={disabled}
			className={checked ? "switch switch-on" : "switch"}
			onClick={() => onChange(!checked)}>
			<span className="switch-knob" />
		</button>
	);
}

export function KeyChip({ children }: { children: ReactNode }) {
	return <kbd className="key-chip">{children}</kbd>;
}

/** A drop-down of `<option>`s. */
export function Select({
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
	// A phone has a list of its own, made for fingers.
	if (!isAndroidRuntime()) {
		return (
			<GlassSelect label={label} value={value} onChange={onChange}>
				{children}
			</GlassSelect>
		);
	}

	return (
		<select
			className="select"
			aria-label={label}
			value={value}
			onChange={(event: ChangeEvent<HTMLSelectElement>) =>
				onChange(event.target.value)
			}>
			{children}
		</select>
	);
}
