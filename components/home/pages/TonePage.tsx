import type { Dispatch, SetStateAction } from "react";

import { PageHeader } from "@/components/home/parts";
import type { AppSettings, CleanupLevel } from "@/lib/types";

interface TonePageProps {
	settings: AppSettings;
	setSettings: Dispatch<SetStateAction<AppSettings>>;
}

interface Level {
	id: CleanupLevel | "clearer" | "shorter";
	title: string;
	summary: string;
	example: string;
}

const SAID =
	"um so can you send me the the report by uh friday afternoon thanks";

const LEVELS: Level[] = [
	{
		id: "exact",
		title: "Exact",
		summary: "Types what the speech engine heard, mistakes and all.",
		example: SAID,
	},
	{
		id: "light",
		title: "Light",
		summary: "Removes fillers like “um” and accidental repeats. Rewords nothing.",
		example: "So can you send me the report by friday afternoon thanks",
	},
	{
		id: "clearer",
		title: "Clearer",
		summary: "Fixes grammar and tightens wording.",
		example: "Can you send me the report by Friday afternoon? Thanks.",
	},
	{
		id: "shorter",
		title: "Shorter",
		summary: "Rewrites for brevity.",
		example: "Please send the report by Friday afternoon.",
	},
];

export function TonePage({ settings, setSettings }: TonePageProps) {
	return (
		<div className="app-page">
			<PageHeader title="Tone" />

			<p className="page-lead">
				How much Loudio tidies what you said, everywhere you dictate and in
				Studio.
			</p>

			<div className="level-grid" role="radiogroup" aria-label="Clean-up level">
				{LEVELS.map((level) => {
					const available = level.id === "exact" || level.id === "light";
					const selected = settings.cleanupLevel === level.id;
					return (
						<button
							key={level.id}
							type="button"
							role="radio"
							aria-checked={selected}
							disabled={!available}
							className={
								selected ? "level-card level-card-selected" : "level-card"
							}
							onClick={() =>
								setSettings((prev) => ({
									...prev,
									cleanupLevel: level.id as CleanupLevel,
								}))
							}>
							<span className="level-card-title">
								{level.title}
								{available ? null : (
									<span className="chip chip-quiet">Needs the rewrite model</span>
								)}
							</span>
							<span className="level-card-summary">{level.summary}</span>
							<span className="level-card-example">
								<span className="muted">Said:</span> {SAID}
								<br />
								<span className="muted">Typed:</span> {level.example}
							</span>
						</button>
					);
				})}
			</div>

			<p className="page-note">
				Clearer and Shorter use a small language model that runs on this
				computer. It is not part of Loudio yet.
			</p>
		</div>
	);
}
