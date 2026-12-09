"use client";

import type { ReactNode } from "react";

import { DictationSteps } from "@/components/home/ModelsHelp";
import { PageHeader } from "@/components/home/parts";

/**
 * Small drawings of each feature. Drawn, not screenshots: a screenshot would
 * show someone's own History and notes.
 */
function Art({ children }: { children: ReactNode }) {
	return (
		<svg className="help-art" viewBox="0 0 160 96" role="img" aria-hidden="true">
			<rect x="0.5" y="0.5" width="159" height="95" rx="12" className="help-art-frame" />
			{children}
		</svg>
	);
}

const ART: Record<string, ReactNode> = {
	dictation: (
		<Art>
			<rect x="18" y="56" width="30" height="22" rx="5" className="help-art-key" />
			<text x="33" y="71" textAnchor="middle" className="help-art-label">fn</text>
			<rect x="60" y="64" width="44" height="6" rx="3" className="help-art-accent" />
			<rect x="60" y="22" width="82" height="8" rx="4" className="help-art-line" />
			<rect x="60" y="36" width="64" height="8" rx="4" className="help-art-line" />
			<rect x="126" y="36" width="2" height="8" className="help-art-accent" />
		</Art>
	),
	tone: (
		<Art>
			<rect x="14" y="24" width="52" height="6" rx="3" className="help-art-line" />
			<rect x="14" y="36" width="44" height="6" rx="3" className="help-art-line" />
			<rect x="14" y="48" width="50" height="6" rx="3" className="help-art-line" />
			<rect x="14" y="60" width="36" height="6" rx="3" className="help-art-line" />
			<path d="M74 48h14m-5-5 5 5-5 5" className="help-art-arrow" />
			<rect x="98" y="36" width="48" height="6" rx="3" className="help-art-accent" />
			<rect x="98" y="48" width="36" height="6" rx="3" className="help-art-accent" />
		</Art>
	),
	notes: (
		<Art>
			<circle cx="26" cy="30" r="7" className="help-art-accent" />
			<rect x="40" y="26" width="90" height="8" rx="4" className="help-art-line" />
			<circle cx="26" cy="52" r="7" className="help-art-key" />
			<rect x="40" y="48" width="70" height="8" rx="4" className="help-art-line" />
			<circle cx="26" cy="74" r="7" className="help-art-accent" />
			<rect x="40" y="70" width="80" height="8" rx="4" className="help-art-line" />
		</Art>
	),
	snippets: (
		<Art>
			<rect x="10" y="38" width="62" height="20" rx="10" className="help-art-key" />
			<text x="41" y="52" textAnchor="middle" className="help-art-label">my email</text>
			<path d="M78 48h14m-5-5 5 5-5 5" className="help-art-arrow" />
			<rect x="98" y="38" width="54" height="20" rx="10" className="help-art-accent" />
			<text x="125" y="52" textAnchor="middle" className="help-art-label help-art-label-dark">you@…</text>
		</Art>
	),
	dictionary: (
		<Art>
			<text x="40" y="44" textAnchor="middle" className="help-art-label help-art-strike">super base</text>
			<path d="M74 40h14m-5-5 5 5-5 5" className="help-art-arrow" />
			<text x="122" y="44" textAnchor="middle" className="help-art-label help-art-strong">Supabase</text>
			<rect x="20" y="62" width="120" height="6" rx="3" className="help-art-line" />
		</Art>
	),
	models: (
		<Art>
			<rect x="22" y="26" width="48" height="44" rx="8" className="help-art-key" />
			<text x="46" y="52" textAnchor="middle" className="help-art-label">speech</text>
			<rect x="90" y="26" width="48" height="44" rx="8" className="help-art-accent" />
			<text x="114" y="52" textAnchor="middle" className="help-art-label help-art-label-dark">rewrite</text>
		</Art>
	),
	privacy: (
		<Art>
			<rect x="52" y="40" width="56" height="40" rx="8" className="help-art-key" />
			<path d="M64 40v-8a16 16 0 0 1 32 0v8" className="help-art-arrow" />
			<circle cx="80" cy="58" r="5" className="help-art-accent" />
		</Art>
	),
};

const FEATURES: Array<{ id: keyof typeof ART; title: string; what: string; how: string[] }> = [
	{
		id: "dictation",
		title: "Dictation, in any app",
		what: "Speak instead of typing: your words are typed where the cursor is, in any app.",
		how: [
			"Hold fn (or the keys chosen in Settings → Dictation), speak, and let go.",
			"Press it twice quickly to keep listening hands-free; press once more to finish.",
			"Select text first and say what to do with it, “make this shorter”, to edit it by voice.",
		],
	},
	{
		id: "tone",
		title: "Tone",
		what: "How much your words are tidied: Exact, Light, Clearer or Shorter. Every tone is punctuated.",
		how: ["Choose a tone on the Tone page, and compare the four on your own last dictation."],
	},
	{
		id: "notes",
		title: "Notes for calls and meetings",
		what: "Writes down what you and the others on a call say, labels the speakers, and adds a summary, decisions and action items.",
		how: [
			"Press Take notes, or the notes button on the Bar. Let the others know.",
			"When a call app starts using the microphone, the Bar offers to take notes.",
			"Select notes on the Notes page to delete several at once.",
		],
	},
	{
		id: "snippets",
		title: "Snippets",
		what: "Say a short phrase, get saved text: an email address, a signature, a link.",
		how: [
			"Add a trigger and its text on the Snippets page.",
			"Say the trigger while dictating; “my work email address” also works for “my work email”.",
		],
	},
	{
		id: "dictionary",
		title: "Dictionary",
		what: "Names and words spelled your way. Fix a misheard word right after dictating and Loudio learns it.",
		how: [
			"Add a word, or what it is often misheard as, on the Dictionary page.",
			"The Bar shows “Learning your fix…” and then what it learned.",
		],
	},
	{
		id: "models",
		title: "Models",
		what: "One speech model turns speech into text; one rewriting model handles tones, punctuation and summaries.",
		how: ["See their size, and download or delete them, on the Models page."],
	},
	{
		id: "privacy",
		title: "Private by design",
		what: "Everything runs on this computer. Audio is never kept; only the text is saved, and nothing is uploaded.",
		how: ["Choose what is kept in Settings → Privacy."],
	},
];

/** What Loudio does and how to use each part, with a drawing of each. */
export function HelpPage() {
	return (
		<div className="app-page">
			<PageHeader title="Help" />
			<p className="page-lead">What Loudio does, and how to use each part.</p>
			<div className="help-features">
				{FEATURES.map((feature) => (
					<article key={feature.id} className="setting-card help-feature">
						{ART[feature.id]}
						<div>
							<h2>{feature.title}</h2>
							<p>{feature.what}</p>
							<ul>
								{feature.how.map((step) => (
									<li key={step} className="muted">
										{step}
									</li>
								))}
							</ul>
						</div>
					</article>
				))}
			</div>
			<DictationSteps />
		</div>
	);
}
