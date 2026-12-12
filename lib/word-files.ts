import type { AppSettings, LearnedTerm, Snippet } from "@/lib/types";

/**
 * The Dictionary and the Snippets as files, to keep a copy or to carry them to
 * another computer. Each is JSON that says what it holds, so one opened on the
 * other's page is recognised.
 */
interface DictionaryFile {
	loudio: "dictionary";
	version: 1;
	words: string[];
	fixes: LearnedTerm[];
}

interface SnippetsFile {
	loudio: "snippets";
	version: 1;
	snippets: Snippet[];
}

export type WordFileKind = "dictionary" | "snippets";

export interface Merged {
	settings: AppSettings;
	added: number;
	/** Already here, and changed to what the file says. */
	updated: number;
	/** Already here just as they are in the file. */
	same: number;
}

/** The saved word list is one name per line, or separated by commas. */
export function parseWords(raw: string): string[] {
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

export function writeWordFile(kind: WordFileKind, settings: AppSettings): string {
	const file: DictionaryFile | SnippetsFile =
		kind === "dictionary" ?
			{
				loudio: "dictionary",
				version: 1,
				words: parseWords(settings.customVocabulary ?? ""),
				fixes: settings.learnedTerms ?? [],
			}
		:	{ loudio: "snippets", version: 1, snippets: settings.snippets ?? [] };
	return `${JSON.stringify(file, null, "\t")}\n`;
}

/** Reads a file made by `writeWordFile`, perhaps edited by hand. Throws words for the person. */
export function readWordFile(kind: WordFileKind, text: string): DictionaryFile | SnippetsFile {
	let found: unknown;
	try {
		found = JSON.parse(text.replace(/^﻿/, ""));
	} catch {
		throw new Error("That file could not be read. Choose one exported from Loudio.");
	}
	if (!isRecord(found) || (found.loudio !== "dictionary" && found.loudio !== "snippets")) {
		throw new Error("That is not a Loudio dictionary or snippets file.");
	}
	if (found.loudio !== kind) {
		throw new Error(
			kind === "dictionary" ?
				"That file holds snippets. Import it on the Snippets page."
			:	"That file holds a dictionary. Import it on the Dictionary page.",
		);
	}
	if (found.version !== 1) {
		throw new Error("That file was made by a newer Loudio. Update this one to import it.");
	}
	if (kind === "snippets") {
		const snippets = list(found.snippets).flatMap((item): Snippet[] => {
			const trigger = textOf(item, "trigger").trim();
			const expansion = textOf(item, "expansion");
			return trigger && expansion.trim() ? [{ trigger, expansion }] : [];
		});
		return { loudio: "snippets", version: 1, snippets };
	}
	const words = list(found.words).flatMap((word) => (typeof word === "string" ? parseWords(word) : []));
	const fixes = list(found.fixes).flatMap((item): LearnedTerm[] => {
		const heard = textOf(item, "heard").trim();
		const intended = textOf(item, "intended").trim();
		if (!heard || !intended || !isRecord(item)) return [];
		const hits = typeof item.hits === "number" && item.hits >= 1 ? Math.floor(item.hits) : 1;
		return [{ heard, intended, hits, manual: item.manual === true }];
	});
	return { loudio: "dictionary", version: 1, words, fixes };
}

/** The settings with the file's entries in them. Nothing here is removed; an entry in both is as the file has it. */
export function mergeWordFile(settings: AppSettings, file: DictionaryFile | SnippetsFile): Merged {
	if (file.loudio === "snippets") {
		const snippets = merge(
			settings.snippets ?? [],
			file.snippets,
			(snippet) => snippet.trigger,
			(a, b) => a.expansion === b.expansion,
		);
		return { ...snippets.counts, settings: { ...settings, snippets: snippets.items } };
	}
	const words = merge(
		parseWords(settings.customVocabulary ?? ""),
		file.words,
		(word) => word,
		(a, b) => a === b,
	);
	const fixes = merge(
		settings.learnedTerms ?? [],
		file.fixes,
		(term) => term.heard,
		(a, b) => a.intended === b.intended,
	);
	return {
		added: words.counts.added + fixes.counts.added,
		updated: words.counts.updated + fixes.counts.updated,
		same: words.counts.same + fixes.counts.same,
		settings: { ...settings, customVocabulary: words.items.join("\n"), learnedTerms: fixes.items },
	};
}

function merge<T>(
	here: T[],
	incoming: T[],
	keyOf: (item: T) => string,
	isSame: (a: T, b: T) => boolean,
): { items: T[]; counts: { added: number; updated: number; same: number } } {
	const items = new Map(here.map((item) => [keyOf(item).toLowerCase(), item]));
	const counts = { added: 0, updated: 0, same: 0 };
	for (const item of incoming) {
		const key = keyOf(item).toLowerCase();
		const existing = items.get(key);
		if (existing !== undefined && isSame(existing, item)) {
			counts.same += 1;
			continue;
		}
		counts[existing === undefined ? "added" : "updated"] += 1;
		items.set(key, item);
	}
	return { items: [...items.values()], counts };
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

function list(value: unknown): unknown[] {
	return Array.isArray(value) ? value : [];
}

function textOf(item: unknown, key: string): string {
	const value = isRecord(item) ? item[key] : undefined;
	return typeof value === "string" ? value : "";
}
