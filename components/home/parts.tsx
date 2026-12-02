import { useState, type ReactNode } from "react";
import { X } from "lucide-react";

export function PageHeader({
	title,
	children,
}: {
	title: string;
	children?: ReactNode;
}) {
	return (
		<header className="page-head">
			<h1>{title}</h1>
			<div className="page-head-actions">{children}</div>
		</header>
	);
}

/** A short explanation at the top of a page that the reader can dismiss for good. */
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
	const [dismissed, setDismissed] = useState<boolean>(() => {
		if (typeof window === "undefined") return false;
		return window.localStorage.getItem(storageKey) === "true";
	});
	if (dismissed) return null;

	return (
		<section className="intro-banner">
			<button
				type="button"
				className="intro-banner-close"
				aria-label="Dismiss"
				onClick={() => {
					setDismissed(true);
					window.localStorage.setItem(storageKey, "true");
				}}>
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
