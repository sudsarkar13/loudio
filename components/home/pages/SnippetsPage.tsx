import { useState, type Dispatch, type SetStateAction } from "react";
import { Pencil, Trash2 } from "lucide-react";

import { EmptyState, IntroBanner, IntroInfo, PageHeader } from "@/components/home/parts";
import { WordFileButtons } from "@/components/home/WordFileButtons";
import type { AppSettings, Snippet } from "@/lib/types";

interface SnippetsPageProps {
	settings: AppSettings;
	setSettings: Dispatch<SetStateAction<AppSettings>>;
}

export function SnippetsPage({ settings, setSettings }: SnippetsPageProps) {
	const [trigger, setTrigger] = useState<string>("");
	const [expansion, setExpansion] = useState<string>("");
	const snippets = settings.snippets ?? [];

	const canSave = trigger.trim() !== "" && expansion.trim() !== "";
	const clash = snippets.find(
		(snippet) => snippet.trigger.toLowerCase() === trigger.trim().toLowerCase(),
	);

	function save(): void {
		if (!canSave) return;
		const next: Snippet = { trigger: trigger.trim(), expansion };
		setSettings((prev) => ({
			...prev,
			snippets: [
				...(prev.snippets ?? []).filter(
					(snippet) => snippet.trigger.toLowerCase() !== next.trigger.toLowerCase(),
				),
				next,
			],
		}));
		setTrigger("");
		setExpansion("");
	}

	function remove(target: Snippet): void {
		setSettings((prev) => ({
			...prev,
			snippets: (prev.snippets ?? []).filter(
				(snippet) => snippet.trigger !== target.trigger,
			),
		}));
	}

	function edit(target: Snippet): void {
		setTrigger(target.trigger);
		setExpansion(target.expansion);
	}

	return (
		<div className="app-page">
			<PageHeader title="Snippets">
				<WordFileButtons
					kind="snippets"
					isEmpty={snippets.length === 0}
					settings={settings}
					setSettings={setSettings}
				/>
				<IntroInfo storageKey="loudio:ui:intro:snippets:v2" label="About snippets" />
			</PageHeader>

			<IntroBanner
				storageKey="loudio:ui:intro:snippets:v2"
				title="Say it short, type it long"
				examples={
					<>
						<span className="chip">“my email address” → you@example.com</span>
						<span className="chip">“intro line” → Hi, thanks for reaching out…</span>
					</>
				}>
				Save text you type often, like an email address or a standard reply,
				and say a short phrase to drop it in.
			</IntroBanner>

			<form
				className="add-form add-form-tall"
				onSubmit={(event) => {
					event.preventDefault();
					save();
				}}>
				<label className="add-field">
					<span className="label">When I say</span>
					<input
						className="field"
						value={trigger}
						placeholder="my email address"
						onChange={(event) => setTrigger(event.target.value)}
					/>
				</label>
				<label className="add-field add-field-wide">
					<span className="label">Type this</span>
					<textarea
						className="textarea field"
						rows={2}
						value={expansion}
						placeholder="you@example.com"
						onChange={(event) => setExpansion(event.target.value)}
					/>
				</label>
				<button type="submit" className="btn btn-primary" disabled={!canSave}>
					{clash ? "Replace" : "Add"}
				</button>
			</form>

			{snippets.length === 0 ?
				<EmptyState title="No snippets yet">
					Snippets you add show up in this list.
				</EmptyState>
			:	<ul className="list">
					{snippets.map((snippet) => (
						<li className="list-row" key={snippet.trigger}>
							<span className="list-row-main">
								<span className="muted">“{snippet.trigger}”</span>
								<span aria-hidden="true"> → </span>
								<span className="list-row-clip">{snippet.expansion}</span>
							</span>
							<button
								type="button"
								className="icon-btn"
								aria-label={`Edit ${snippet.trigger}`}
								onClick={() => edit(snippet)}>
								<Pencil size={15} />
							</button>
							<button
								type="button"
								className="icon-btn"
								aria-label={`Remove ${snippet.trigger}`}
								onClick={() => remove(snippet)}>
								<Trash2 size={15} />
							</button>
						</li>
					))}
				</ul>
			}
		</div>
	);
}
