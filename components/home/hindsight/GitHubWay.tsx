"use client";

import { useEffect, useRef, useState } from "react";

import { SettingRow } from "@/components/home/parts";
import {
	chooseHindsightWay,
	copyToClipboard,
	openHindsightGitHub,
	signInToGitHub,
	signOutOfGitHub,
	stopSigningInToGitHub,
	waitForGitHubSignIn,
} from "@/lib/tauri";
import type { HindsightGitHub } from "@/lib/tauri/types";

/** On the window, once the way or the sign-in is another. */
export const GITHUB_CHANGED = "loudio:hindsight-github";

/** The two ways an approved issue can reach GitHub. One is in use at a time. */
export function GitHubWay({ github, onChange }: { github: HindsightGitHub; onChange: () => Promise<void> }) {
	/** What has to be typed in at GitHub, while Loudio waits for it. */
	const [code, setCode] = useState<string>("");
	const [problem, setProblem] = useState<string>("");
	const [isBusy, setIsBusy] = useState<boolean>(false);

	const isWaiting = useRef<boolean>(false);
	useEffect(
		() => () => {
			if (isWaiting.current) void stopSigningInToGitHub().catch(() => undefined);
		},
		[],
	);

	const run = async (work: () => Promise<void>): Promise<void> => {
		setProblem("");
		setIsBusy(true);
		try {
			await work();
			await onChange();
			// Settings opens over the Hindsight page, which has to know it too.
			window.dispatchEvent(new Event(GITHUB_CHANGED));
		} catch (failure) {
			setProblem(String(failure));
		} finally {
			setIsBusy(false);
		}
	};

	const signIn = () =>
		run(async () => {
			const asked = await signInToGitHub();
			setCode(asked.code);
			isWaiting.current = true;
			try {
				await waitForGitHubSignIn(asked.turn);
			} finally {
				isWaiting.current = false;
				setCode("");
			}
		});

	const isBrowser = github.way === "browser";
	const isSignIn = github.way === "signIn" && Boolean(github.login);
	return (
		<>
			<SettingRow
				title="Sign in to GitHub"
				hint={
					!github.canSignIn ? "Loudio posts approved issues under your name. Not ready in this version yet."
					: github.login ? `Signed in as ${github.login}. Loudio posts approved issues under this name.`
					: "Loudio posts approved issues under your name. It can reach the issues of Loudio's own page, nothing else of yours."
				}>
				{github.login ?
					<>
						{isSignIn ?
							<span className="chip">In use</span>
						:	<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void run(() => chooseHindsightWay("signIn"))}>
								Use this
							</button>
						}
						<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void run(signOutOfGitHub)}>
							Sign out
						</button>
					</>
				:	<button type="button" className="btn btn-ghost" disabled={isBusy || !github.canSignIn} onClick={() => void signIn()}>
						Sign in
					</button>
				}
			</SettingRow>
			{code ?
				<SettingRow title="Your code" hint="Type it in on GitHub's page. Loudio waits here until you have.">
					<code className="hindsight-code">{code}</code>
					<button
						type="button"
						className="btn btn-primary"
						onClick={() =>
							void copyToClipboard(code)
								.catch(() => undefined)
								.then(() => openHindsightGitHub())
								.catch((failure: unknown) => setProblem(String(failure)))
						}>
						Copy and open GitHub
					</button>
					<button type="button" className="btn btn-ghost" onClick={() => void stopSigningInToGitHub()}>
						Cancel
					</button>
				</SettingRow>
			:	null}
			<SettingRow
				title="Post in the browser"
				hint="GitHub's own page opens, filled in, and you press Create there. No sign-in in Loudio. You add the pictures yourself.">
				{isBrowser ?
					<span className="chip">In use</span>
				:	<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void run(() => chooseHindsightWay("browser"))}>
						Use this
					</button>
				}
			</SettingRow>
			{problem ?
				<p className="setting-problem" role="alert">
					{problem}
				</p>
			:	null}
		</>
	);
}
