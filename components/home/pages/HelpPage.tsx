"use client";

import { useEffect, useState, type ReactNode } from "react";

import { DictationSteps } from "@/components/home/ModelsHelp";
import { PageHeader } from "@/components/home/parts";
import { getStorageLocations } from "@/lib/tauri";
import type { StorageLocation } from "@/lib/tauri/types";

/** Every place Loudio keeps files or finds tools, read from this computer. */
function WhereThingsAre() {
	const [locations, setLocations] = useState<StorageLocation[] | null>(null);
	useEffect(() => {
		void getStorageLocations()
			.then(setLocations)
			.catch(() => setLocations([]));
	}, []);
	return (
		<section className="setting-group">
			<h3>Where Loudio keeps things</h3>
			<div className="setting-card help-commands">
				<p className="muted">
					Everything stays on this computer, in these places. Nothing is kept anywhere else.
					Dictation audio is deleted as soon as it is turned into text; a note&rsquo;s recording
					is kept until you delete it.
				</p>
				{locations === null ?
					<p className="muted">Looking…</p>
				:	<table>
						<thead>
							<tr>
								<th scope="col">What</th>
								<th scope="col">Where</th>
							</tr>
						</thead>
						<tbody>
							{locations.map((item) => (
								<tr key={item.id}>
									<td>
										<strong>{item.label}</strong>
										<div className="muted">{item.what}</div>
									</td>
									<td>
										{item.path ?
											<code className="help-path">{item.path}</code>
										:	<span className="muted">Not installed</span>}
									</td>
								</tr>
							))}
						</tbody>
					</table>
				}
			</div>
		</section>
	);
}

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

/** Right Ctrl is the first key on Windows. Help is opened by a click, never on the first page drawn. */
const isWindows = (): boolean => /windows/i.test(navigator.userAgent);

function HeldKey() {
	return (
		<text x="33" y="71" textAnchor="middle" className="help-art-label">
			{isWindows() ? "Ctrl" : "fn"}
		</text>
	);
}

const ART: Record<string, ReactNode> = {
	dictation: (
		<Art>
			<rect x="18" y="56" width="30" height="22" rx="5" className="help-art-key" />
			<HeldKey />
			<rect x="60" y="64" width="44" height="6" rx="3" className="help-art-accent" />
			<rect x="60" y="22" width="82" height="8" rx="4" className="help-art-line" />
			<rect x="60" y="36" width="64" height="8" rx="4" className="help-art-line" />
			<rect x="126" y="36" width="2" height="8" className="help-art-accent" />
		</Art>
	),
	file: (
		<Art>
			<rect x="20" y="20" width="40" height="56" rx="6" className="help-art-key" />
			<path d="M32 48v-8m8 16V32m8 20v-12" className="help-art-arrow" />
			<path d="M70 48h14m-5-5 5 5-5 5" className="help-art-arrow" />
			<rect x="94" y="30" width="48" height="6" rx="3" className="help-art-line" />
			<rect x="94" y="45" width="38" height="6" rx="3" className="help-art-line" />
			<rect x="94" y="60" width="44" height="6" rx="3" className="help-art-accent" />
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
	chat: (
		<Art>
			<rect x="70" y="16" width="72" height="18" rx="9" className="help-art-key" />
			<rect x="18" y="44" width="84" height="6" rx="3" className="help-art-line" />
			<rect x="18" y="56" width="62" height="6" rx="3" className="help-art-line" />
			<rect x="18" y="70" width="46" height="12" rx="6" className="help-art-accent" />
		</Art>
	),
	code: (
		<Art>
			<rect x="14" y="18" width="38" height="60" rx="6" className="help-art-key" />
			<path d="M22 30h22M22 42h16M22 54h20" className="help-art-arrow" />
			<rect x="64" y="26" width="78" height="8" rx="3" className="help-art-line" />
			<rect x="64" y="42" width="78" height="8" rx="3" className="help-art-accent" />
			<rect x="64" y="58" width="54" height="8" rx="3" className="help-art-line" />
		</Art>
	),
	browser: (
		<Art>
			<rect x="18" y="16" width="124" height="64" rx="8" className="help-art-key" />
			<path d="M18 32h124" className="help-art-arrow" />
			<rect x="30" y="42" width="58" height="8" rx="3" className="help-art-line" />
			<path d="M92 48v20l5-5 4 9 4-2-4-8h7z" className="help-art-accent" />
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

interface Feature {
	id: keyof typeof ART;
	title: string;
	what: string;
	how: string[];
}

const FEATURES: Feature[] = [
	{
		id: "dictation",
		title: "Dictation, in any app",
		what: "Speak instead of typing: your words are typed where the cursor is, in any app.",
		how: [
			"Hold fn (or the keys chosen in Settings → General), speak, and let go.",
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
			"Have a recording already? Press Import a recording and choose an audio or video file.",
			"Play a note's recording, or delete it and keep the text, in the note.",
			"A word is wrong? Double-click the line, or press its pencil. Put the cursor there, or select the words, then hold the dictation key and say it right. You can also type, or say “fix spelling”. Enter saves.",
			"Loudio learns the words you correct in a note, adds them to your Dictionary, and offers to change the same mistake in the rest of that note.",
			"Too many speakers? Say how many people spoke, under their names in the note, and press Label again.",
			"For people's names on Google Meet calls, set up Names from Google Meet in Settings → General.",
			"Select notes on the Notes page to delete several at once.",
		],
	},
	{
		id: "chat",
		title: "Chat",
		what: "Ask a question, or have a letter, list or page written, by a model on this computer. Nothing is sent anywhere.",
		how: [
			"Press the speech bubble at the top left, then write or dictate a message.",
			"A document it makes opens beside the chat. Correct it there, or save a copy. Your library lists them all.",
			"It can look in your meeting notes: ask what was decided.",
			"Ask how much space is free, what slows the computer, or what can be cleaned. It looks first, and cleans or closes something only after you press the button on its card.",
			"To be asked less, turn on “Look after this computer” in Settings → Safety. Then “clean up my computer” or “close Chrome” is done at once, in Code too. Emptying the Bin, deleting recordings or models and Force quit still ask.",
			"Old system logs and other admin cleanups need your password. Turn on Admin mode in Settings → Safety to give it only once, on a Mac or Ubuntu. Loudio never sees it, and can do only these cleanups with it.",
			"Type / for commands, such as /compact. The small ring under the message box shows how full the chat is; older messages are shortened by themselves.",
			"A small model makes mistakes. Check names, dates and numbers.",
		],
	},
	{
		id: "code",
		title: "Code",
		what: "Small jobs on the files of a project: Loudio reads them, shows each change, and waits for your OK.",
		how: [
			"Press the </> icon at the top left, then the folder button beside Projects, and open a project's folder. Loudio sees no other folder.",
			"Say what to do. Type @ to mention a file; Loudio also adds the files your message seems to be about.",
			"Look at each change and press Change it or Don't. Undo puts a file back as it was.",
			"Under the message box, choose how much Loudio does by itself: ask every time, ask before changes, plan first, or work alone in this folder.",
			"The ⋯ beside a project makes files and folders, adds files, and opens its instructions, which Loudio reads before every task.",
		],
	},
	{
		id: "browser",
		title: "Browser, for bookings and pages you make",
		what: "A browser beside a task in Code. Loudio can find things and fill in forms there with its own blue cursor; you sign in and pay.",
		how: [
			"In Code, start a task with No project, turn on Browser under the message box, and say what to find or book, with names and dates.",
			"Loudio asks before each new site, and before it books, sends or accepts anything.",
			"Passwords, codes, card and identity numbers, robot checks and paying are yours: it stops and says “Your turn”.",
			"The pencil at the foot of a page lets you point at things, draw, put boxes and write. Add sends your notes to the message.",
			"For a project of your own, the Dev servers button starts it and opens the page. Phone width shows it as on a phone.",
			"A small model can choose wrongly. Check the date, the names and the price before you pay.",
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
		what: "Names and words spelled your way. Fix a misheard word right after dictating, or in a note's transcript, and Loudio learns it.",
		how: [
			"Add a word, or what it is often misheard as, on the Dictionary page.",
			"The Bar shows “Learning your fix…”, then a card with what it learned, your text with the fix marked, and the same mistake or near-spellings still in it. Its Fix button fixes those.",
			"Later, select any text and say “fix spelling”, or “fix” and the word.",
		],
	},
	{
		id: "models",
		title: "Models",
		what: "One speech model turns speech into text; one rewriting model handles tones, punctuation and summaries.",
		how: [
			"Settings > Models lists every model Loudio can run, a tab for each kind, with its size and the memory it needs, and suggests one of each for this computer.",
			"Click a model for its details, then Use this to switch, or download and delete it.",
			"Action needed at the bottom left? Click it, then press Set up Loudio: it gets what is missing and turns dictation on.",
		],
	},
	{
		id: "privacy",
		title: "Private by design",
		what: "Everything runs on this computer, and nothing is uploaded unless you approve it. Dictation audio is never kept; a note's recording is kept until you delete it. Hindsight counts what fails in Loudio, without what you dictate or write in a chat, and sends nothing without your OK.",
		how: [
			"Choose what is kept in Settings → Privacy.",
			"The round button above Settings opens Hindsight: what went wrong, what Loudio cannot do yet, and Give feedback for your own words and pictures.",
			"Open a line there to see what Loudio knows about it, or to delete it.",
			"Under Issues, Loudio prepares what could be told on GitHub, with a picture of its own window in which your text is covered. Change it, add pictures, then approve it or not.",
			"An issue without a picture has the button Take the picture: Loudio opens that page and takes it. In your own feedback, Tidy my words has your rewriting model put English text in order. Read it before you approve it.",
			"The first time, choose how approved ones get there: Loudio posts them once you sign in to GitHub, or GitHub's own page opens in your browser, filled in. Change it in Settings → Privacy.",
			"What Loudio posted, it can take back: open it under Issues, On GitHub.",
		],
	},
];

/** How a feature reads where Loudio cannot type into other apps. Features not
 *  listed read the same everywhere. */
const WITHOUT_DICTATION: Partial<Record<keyof typeof ART, Partial<Feature>>> = {
	dictation: {
		id: "file",
		title: "Transcribe a file",
		what: "Turn an audio or video file into text, on this computer.",
		how: [
			"Open History and press Transcribe a file.",
			"Typing into other apps with a held key is not available on this system yet.",
		],
	},
	tone: { how: ["Choose a tone on the Tone page, and compare the four there."] },
	notes: {
		how: [
			"Press Take notes. Let the others know.",
			"Have a recording already? Press Import a recording and choose an audio or video file.",
			"Play a note's recording, or delete it and keep the text, in the note.",
			"A word is wrong? Double-click the line, or press its pencil, and type it right. Loudio learns it and adds it to your Dictionary.",
			"Too many speakers? Say how many people spoke, under their names in the note, and press Label again.",
			"For people's names on Google Meet calls, set up Names from Google Meet in Settings → General.",
			"Select notes on the Notes page to delete several at once.",
		],
	},
	snippets: {
		how: [
			"Add a trigger and its text on the Snippets page.",
			"Where the trigger is said in a file you transcribe, the saved text takes its place.",
		],
	},
	dictionary: {
		what: "Names and words spelled your way. Fix a misheard word in a note's transcript and Loudio learns it.",
		how: ["Add a word, or what it is often misheard as, on the Dictionary page."],
	},
	privacy: { how: ["Delete anything kept, in History or Notes."] },
};

/** What to say, and what Loudio does. Kept to what the code understands
 *  (`edit_instruction`, `SPOKEN_MARKS` and `apply_voice_commands`). */
const COMMANDS: Array<{
	title: string;
	intro: string;
	rows: Array<[string, string]>;
	needsDictation?: boolean;
}> = [
	{
		title: "Edit selected text",
		needsDictation: true,
		intro:
			"Select text, hold the dictation key and say what to do. Start with a word like make, fix, shorten, summarize, translate, rephrase, simplify, expand, turn, format or proofread, and point at the text (“this”, “it”, “the grammar”). “Please…” and “Can you…” work too. Anything else is typed in its place. It works in any app, and in a line of a note you are correcting.",
		rows: [
			["“Make this shorter”, “shorten it”, “summarize this”", "Shorter, keeping the meaning"],
			["“Make it more formal”, “make this friendlier”, “make it casual”", "The same words in another tone of voice"],
			["“Fix the grammar”, “proofread this”", "Mistakes corrected, nothing else changed"],
			[
				"“Fix spelling”, “spell check”",
				"Words Loudio has learned, fixed in the selection; if none, ordinary spelling mistakes",
			],
			["“Fix Mir” (any word in your Dictionary)", "Only that word, fixed everywhere in the selection"],
			["“Rephrase this”, “simplify it”, “expand this”", "Reworded, plainer or longer"],
			["“Turn this into bullets”, “format this as an email”", "The same content, laid out differently"],
			["“Translate this to Hindi”", "Translated into that language"],
			["“Loudio, …” and anything", "Any other change: “Loudio, add a greeting”"],
		],
	},
	{
		title: "Punctuation by voice",
		intro: "Say the mark where it goes, as a word on its own. Every tone also punctuates by itself.",
		rows: [
			["“comma”, “full stop”", ", ."],
			["“period”, “colon”: at the end, or before a new sentence (so “the trial period” stays words)", ". :"],
			["“question mark”, “exclamation mark”", "? !"],
			["“semicolon”", ";"],
			["“open quote” … “close quote”", "“ … ”"],
			["“open bracket” … “close bracket”", "( … )"],
		],
	},
	{
		title: "Layout",
		intro: "Said on their own, after a pause, not inside a sentence (“a new line of products” is left alone).",
		rows: [
			["“new line”", "A line break"],
			["“new paragraph”", "An empty line, then a new paragraph"],
		],
	},
];

/** Words Loudio uses, in a line each. The third part is the meaning where
 *  Loudio cannot type into other apps; null leaves the word out there. */
const TERMS: Array<[string, string, (string | null)?]> = [
	["Snippet", "A short phrase you say, such as “my work email”, that types saved text. A word like “address” or “number” after it is part of it."],
	[
		"Tone",
		"How much your dictation is tidied: Exact (as said), Light (no “um” or repeats), Clearer (reworded to read well), Shorter (fewer words).",
		"How much your text is tidied: Exact (as said), Light (no “um” or repeats), Clearer (reworded to read well), Shorter (fewer words).",
	],
	["Formal, casual", "Not tones: say them over selected text (“make it more formal”) to change just that text.", null],
	[
		"Dictionary",
		"Names and words spelled your way, and misheard words Loudio fixes. “Noted” means one more fix and it is learned.",
		"Names and words spelled your way, and misheard words Loudio fixes.",
	],
	["The Bar", "The small line at the bottom of the screen: it listens, shows what Loudio is doing, and offers notes in calls.", null],
	["Hands-free", "Press the dictation key twice quickly to keep listening without holding it; press once more to finish.", null],
];

/** What Loudio does and how to use each part, with a drawing of each. */
export function HelpPage({ hasDictation }: { hasDictation: boolean }) {
	const features =
		hasDictation ? FEATURES : (
			FEATURES.map((feature) => ({ ...feature, ...WITHOUT_DICTATION[feature.id] }))
		);
	const inWords = (step: string): string => (isWindows() ? step.replace("Hold fn ", "Hold right Ctrl ") : step);
	const commands = COMMANDS.filter((group) => hasDictation || !group.needsDictation);
	const terms = TERMS.flatMap(([term, meaning, without]) => {
		const shown = hasDictation || without === undefined ? meaning : without;
		return shown === null ? [] : [[term, shown]];
	});
	return (
		<div className="app-page">
			<PageHeader title="Help" />
			<p className="page-lead">What Loudio does, and how to use each part.</p>
			<div className="help-features">
				{features.map((feature) => (
					<article key={feature.id} className="setting-card help-feature">
						{ART[feature.id]}
						<div>
							<h2>{feature.title}</h2>
							<p>{feature.what}</p>
							<ul>
								{feature.how.map((step) => (
									<li key={step} className="muted">
										{inWords(step)}
									</li>
								))}
							</ul>
						</div>
					</article>
				))}
			</div>
			<section className="setting-group">
				<h3>Commands you can say</h3>
				{commands.map((group) => (
					<div key={group.title} className="setting-card help-commands">
						<h2>{group.title}</h2>
						<p className="muted">{group.intro}</p>
						<table>
							<thead>
								<tr>
									<th scope="col">You say</th>
									<th scope="col">Loudio</th>
								</tr>
							</thead>
							<tbody>
								{group.rows.map(([say, does]) => (
									<tr key={say}>
										<td>{say}</td>
										<td className="muted">{does}</td>
									</tr>
								))}
							</tbody>
						</table>
					</div>
				))}
			</section>
			<WhereThingsAre />
			<section className="setting-group">
				<h3>Words Loudio uses</h3>
				<dl className="setting-card help-terms">
					{terms.map(([term, meaning]) => (
						<div key={term}>
							<dt>{term}</dt>
							<dd className="muted">{meaning}</dd>
						</div>
					))}
				</dl>
			</section>
			<DictationSteps hasDictation={hasDictation} />
		</div>
	);
}
