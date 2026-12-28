import type { SettingsSection } from "@/components/home/pages/SettingsPage";
import type { Place } from "@/components/work/places";

/** A part of Loudio that a picture can show. */
export interface ShotPage {
	label: string;
	/** Of `hindsight/features.rs`: what is found here. */
	features: string[];
	/** The page, or the part of Settings that opens over the one shown. */
	at: Place | { settings: SettingsSection };
}

export const SHOT_PAGES: ShotPage[] = [
	{ label: "Home", features: ["dictation", "editing", "window"], at: { area: "voice", page: "home" } },
	{ label: "History", features: ["files"], at: { area: "voice", page: "history" } },
	{ label: "Notes", features: ["notes", "import", "speakers", "summaries"], at: { area: "voice", page: "notes" } },
	{ label: "Dictionary", features: ["words"], at: { area: "voice", page: "dictionary" } },
	{ label: "Snippets", features: [], at: { area: "voice", page: "snippets" } },
	{ label: "Tone", features: ["tones"], at: { area: "voice", page: "tone" } },
	{ label: "Training", features: ["examples"], at: { area: "voice", page: "examples" } },
	{ label: "Chat", features: ["chat", "computer", "read-aloud"], at: { area: "chat", view: "new" } },
	{ label: "Code", features: ["code", "browser", "servers"], at: { area: "code", view: "new", project: null } },
	{ label: "Settings, General", features: [], at: { settings: "general" } },
	{ label: "Settings, Dictation", features: ["bar"], at: { settings: "dictation" } },
	{ label: "Settings, Speech", features: ["languages"], at: { settings: "speech" } },
	{ label: "Settings, Models", features: ["models"], at: { settings: "models" } },
	{ label: "Settings, Memory", features: ["memory"], at: { settings: "memory" } },
	{ label: "Settings, System", features: ["setup", "updates"], at: { settings: "system" } },
];

/** The label of the page a feature is on. Feedback names no feature,
 *  and Hindsight cannot leave its own page to be seen. */
export const pageOf = (feature: string): string => SHOT_PAGES.find((page) => page.features.includes(feature))?.label ?? "";

/** What came back from the page of an issue. */
export interface Taken {
	id: string;
	page: string;
	/** A `data:` address. */
	picture?: string;
	problem?: string;
}

const PICTURE = "- Picture: of ";

/** Says in the text that the picture is not of the failure itself: whoever reads
 *  the issue would look for it there. */
export function withPicture(text: string, page: string): string {
	const lines = text.split("\n").filter((line) => !line.startsWith(PICTURE));
	const line = `${PICTURE}${page}, taken later, not when it happened`;
	const last = lines.findLastIndex((one) => one.startsWith("- "));
	if (last < 0) return `${lines.join("\n").trimEnd()}\n\n${line}`.trimStart();
	return lines.toSpliced(last + 1, 0, line).join("\n");
}

export const withoutPicture = (text: string): string => text.split("\n").filter((line) => !line.startsWith(PICTURE)).join("\n");
