import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from "react";
import { Search, Trash2, Pencil } from "lucide-react";

import { EmptyState, IntroBanner, IntroInfo, PageHeader } from "@/components/home/parts";
import { getLearnedTermStatuses, isTauriRuntime } from "@/lib/tauri";
import type { AppSettings, LearnedTerm, LearnedTermStatus } from "@/lib/types";

interface DictionaryPageProps {
	settings: AppSettings;
	setSettings: Dispatch<SetStateAction<AppSettings>>;
}

/** How Loudio treats each learned fix, by what was heard. The rules live in
 *  the app's core, so they are asked for rather than repeated here. */
function useTermStatuses(terms: LearnedTerm[] | undefined): Map<string, LearnedTermStatus> {
	const [statuses, setStatuses] = useState<Map<string, LearnedTermStatus>>(new Map());
	useEffect(() => {
		if (!isTauriRuntime() || !terms || terms.length === 0) {
			setStatuses(new Map());
			return;
		}
		let current = true;
		void getLearnedTermStatuses(terms)
			.then((list) => {
				if (current) setStatuses(new Map(terms.map((term, index) => [term.heard, list[index]])));
			})
			.catch(() => undefined);
		return () => {
			current = false;
		};
	}, [terms]);
	return statuses;
}

function TermStatusChip({ status }: { status: LearnedTermStatus | undefined }) {
	if (status === "learning") {
		return (
			<span className="chip term-status" title="Fix it the same way once more and Loudio uses it.">
				Learning
			</span>
		);
	}
	if (status === "ignored") {
		return (
			<span
				className="chip term-status term-status-ignored"
				title="This looks like a change of wording, not a misheard word, so Loudio does not use it. Remove it, or edit it into the word you meant.">
				Not used
			</span>
		);
	}
	return null;
}

/** The saved word list is one name per line, or separated by commas. */
function parseWords(raw: string): string[] {
	const seen = new Set<string>();
	const words: string[] = [];
	for (const part of raw.split(/[\n,]/)) {
		const word = part.trim();
		if (word && !seen.has(word.toLowerCase())) {
			seen.add(word.toLowerCase());
			words.push(word);
		}
	}
	return words;
}

type Entry =
	| { kind: "word"; key: string; word: string }
	| { kind: "fix"; key: string; term: LearnedTerm };

export function DictionaryPage({ settings, setSettings }: DictionaryPageProps) {
	const [word, setWord] = useState<string>("");
	const [heard, setHeard] = useState<string>("");
	const [query, setQuery] = useState<string>("");
	// The entry being changed: saving replaces it.
	const [editing, setEditing] = useState<Entry | null>(null);

	const statuses = useTermStatuses(settings.learnedTerms);

	const entries = useMemo<Entry[]>(() => {
		const words = parseWords(settings.customVocabulary ?? "").map(
			(entry): Entry => ({ kind: "word", key: `w:${entry}`, word: entry }),
		);
		const fixes = (settings.learnedTerms ?? []).map(
			(term): Entry => ({ kind: "fix", key: `f:${term.heard}`, term }),
		);
		return [...words, ...fixes];
	}, [settings.customVocabulary, settings.learnedTerms]);

	const visible = entries.filter((entry) => {
		const needle = query.trim().toLowerCase();
		if (!needle) return true;
		const text =
			entry.kind === "word" ?
				entry.word
			:	`${entry.term.heard} ${entry.term.intended}`;
		return text.toLowerCase().includes(needle);
	});

	function add(): void {
		const intended = word.trim();
		if (!intended) return;
		const misheard = heard.trim();
		const replacing = editing;

		setSettings((base) => {
			const prev = replacing ? without(base, replacing) : base;
			if (misheard) {
				const others = (prev.learnedTerms ?? []).filter(
					(term) => term.heard.toLowerCase() !== misheard.toLowerCase(),
				);
				return {
					...prev,
					learnedTerms: [
						...others,
						{ heard: misheard, intended, hits: 1, manual: true },
					],
				};
			}
			const words = parseWords(prev.customVocabulary ?? "");
			if (words.some((entry) => entry.toLowerCase() === intended.toLowerCase())) {
				return prev;
			}
			return { ...prev, customVocabulary: [...words, intended].join("\n") };
		});
		setWord("");
		setHeard("");
		setEditing(null);
	}

	function edit(entry: Entry): void {
		setEditing(entry);
		if (entry.kind === "word") {
			setWord(entry.word);
			setHeard("");
		} else {
			setWord(entry.term.intended);
			setHeard(entry.term.heard);
		}
	}

	function cancelEdit(): void {
		setEditing(null);
		setWord("");
		setHeard("");
	}

	function remove(entry: Entry): void {
		setSettings((prev) => without(prev, entry));
		if (editing?.key === entry.key) cancelEdit();
	}

	function without(prev: AppSettings, entry: Entry): AppSettings {
		return entry.kind === "word" ?
				{
					...prev,
					customVocabulary: parseWords(prev.customVocabulary ?? "")
						.filter((existing) => existing !== entry.word)
						.join("\n"),
				}
			:	{
					...prev,
					learnedTerms: (prev.learnedTerms ?? []).filter(
						(term) => term.heard !== entry.term.heard,
					),
				};
	}

	return (
		<div className="app-page">
			<PageHeader title="Dictionary">
				<IntroInfo storageKey="loudio:ui:intro:dictionary:v1" label="About the Dictionary" />
			</PageHeader>

			<IntroBanner
				storageKey="loudio:ui:intro:dictionary:v1"
				title="Spelled the way you spell it"
				examples={
					<>
						<span className="chip">Supabase</span>
						<span className="chip">Flatpak</span>
						<span className="chip">super base → Supabase</span>
					</>
				}>
				Add names, jargon and unusual words so they come out right. A word on
				its own is a hint while listening. Add what it was misheard as, and
				that text is replaced afterwards.
			</IntroBanner>

			<form
				className="add-form"
				onSubmit={(event) => {
					event.preventDefault();
					add();
				}}>
				<label className="add-field">
					<span className="label">Word or phrase</span>
					<input autoCorrect="off" autoCapitalize="off" autoComplete="off" spellCheck={false}
						className="field"
						value={word}
						placeholder="Supabase"
						onChange={(event) => setWord(event.target.value)}
					/>
				</label>
				<label className="add-field">
					<span className="label">Often misheard as (optional)</span>
					<input autoCorrect="off" autoCapitalize="off" autoComplete="off" spellCheck={false}
						className="field"
						value={heard}
						placeholder="super base"
						onChange={(event) => setHeard(event.target.value)}
					/>
				</label>
				<button type="submit" className="btn btn-primary" disabled={!word.trim()}>
					{editing ? "Save" : "Add"}
				</button>
				{editing ?
					<button type="button" className="btn btn-ghost" onClick={cancelEdit}>
						Cancel
					</button>
				:	null}
			</form>
			<p className="page-note">
				Saved exactly as you type it, capitals included. A word in lower case is
				capitalised only when it starts a sentence.
			</p>

			<div className="list-tools">
				<label className="search-box">
					<Search size={14} aria-hidden="true" />
					<input autoCorrect="off" autoCapitalize="off" autoComplete="off" spellCheck={false}
						type="search"
						aria-label="Search the dictionary"
						placeholder="Search"
						value={query}
						onChange={(event) => setQuery(event.target.value)}
					/>
				</label>
				<span className="list-count">
					{entries.length} {entries.length === 1 ? "entry" : "entries"}
				</span>
			</div>

			{entries.length === 0 ?
				<EmptyState title="Nothing here yet">
					Words you add show up in this list.
				</EmptyState>
			: visible.length === 0 ?
				<EmptyState title="No match">Nothing matches that search.</EmptyState>
			:	<ul className="list">
					{visible.map((entry) => (
						<li className="list-row" key={entry.key}>
							<span className="list-row-main">
								{entry.kind === "word" ?
									entry.word
								:	<>
										<span className="muted">{entry.term.heard}</span>
										<span aria-hidden="true"> → </span>
										{entry.term.intended}
										<TermStatusChip status={statuses.get(entry.term.heard)} />
									</>
								}
							</span>
							<button
								type="button"
								className="icon-btn"
								aria-label={`Edit ${entry.kind === "word" ? entry.word : entry.term.heard}`}
								onClick={() => edit(entry)}>
								<Pencil size={15} />
							</button>
							<button
								type="button"
								className="icon-btn"
								aria-label={`Remove ${entry.kind === "word" ? entry.word : entry.term.heard}`}
								onClick={() => remove(entry)}>
								<Trash2 size={15} />
							</button>
						</li>
					))}
				</ul>
			}
		</div>
	);
}
