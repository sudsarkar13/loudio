"use client";

import { invokeCommand, isTauriRuntime } from "@/lib/tauri";

/** Opens one of the links the app allows (see `open_link`). */
export function openAllowedLink(url: string) {
	if (isTauriRuntime()) void invokeCommand<void>("open_link", { url }).catch(() => undefined);
	else window.open(url, "_blank", "noopener");
}

function Link({ url, children }: { url: string; children: string }) {
	return (
		<button type="button" className="link-btn about-link" onClick={() => openAllowedLink(url)}>
			{children}
		</button>
	);
}

const HIGHLIGHTS: string[] = [
	"Speak in any app: hold a key, talk, let go, and the words are typed where the cursor is.",
	"Notes for calls and meetings, with each speaker labelled and a summary, decisions and action items.",
	"Tones, snippets, and a Dictionary that learns the words you fix.",
	"Everything runs on this computer with two local models. No account needed, nothing uploaded without your OK.",
];

/** The same, where Loudio cannot type into other apps. */
const HIGHLIGHTS_WITHOUT_DICTATION: string[] = [
	"Turn audio and video files into text.",
	HIGHLIGHTS[1],
	"Tones, snippets, and a Dictionary of names and words spelled your way.",
	HIGHLIGHTS[3],
];

/** Settings → About: the app first, then a few words on who made it. */
export function AboutLoudio({ version, hasDictation }: { version: string; hasDictation: boolean }) {
	const highlights = hasDictation ? HIGHLIGHTS : HIGHLIGHTS_WITHOUT_DICTATION;
	return (
		<div className="about">
			<section className="setting-card about-app">
				{/* eslint-disable-next-line @next/next/no-img-element */}
				<img src="/loudio-logo.png" alt="" width={72} height={72} />
				<div>
					<h2>Loudio</h2>
					<p className="muted">{version ? `Version ${version}` : "Version unknown"}</p>
					<p>
						Free, private {hasDictation ? "dictation" : "transcription"} and meeting notes that run on
						your own computer.
					</p>
				</div>
			</section>

			<section className="setting-group">
				<h3>What it does</h3>
				<ul className="setting-card about-list">
					{highlights.map((line) => (
						<li key={line}>{line}</li>
					))}
				</ul>
			</section>

			<section className="setting-group">
				<h3>Open source</h3>
				<div className="setting-card about-text">
					<p>
						Free under the MIT licence. Read the code, report a problem or suggest a feature on{" "}
						<Link url="https://github.com/sudsarkar13/loudio">GitHub</Link>.
					</p>
				</div>
			</section>

			<section className="setting-group">
				<h3>Made by</h3>
				<div className="setting-card about-text">
					<p>
						<strong>Sudeepta Sarkar</strong>, a software developer who builds web apps with React and
						Next.js and open-source tools for Linux.
					</p>
					<p className="about-links">
						<Link url="https://sudeeptasarkar.in">Website</Link>
						<Link url="https://github.com/sudsarkar13">GitHub</Link>
						<Link url="https://www.linkedin.com/in/sudeepta-sarkar">LinkedIn</Link>
					</p>
				</div>
			</section>
		</div>
	);
}
