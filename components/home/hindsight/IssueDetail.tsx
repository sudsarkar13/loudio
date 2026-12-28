"use client";

import { useEffect, useRef, useState } from "react";
import { ArrowLeft, Camera, Sparkles } from "lucide-react";

import { GitHubWay } from "@/components/home/hindsight/GitHubWay";
import { MOST_PICTURES, pastePictures, PictureField, readPictures } from "@/components/home/hindsight/PictureField";
import { pageOf, SHOT_PAGES, withoutPicture, withPicture, type Taken } from "@/components/home/hindsight/shotPages";
import { Select, SettingGroup } from "@/components/home/parts";
import { logDiagnostic } from "@/lib/diagnostics";
import { asBase64 } from "@/lib/pictures";
import {
	browseHindsightIssue,
	copyToClipboard,
	getHindsightPicture,
	markHindsightIssuePosted,
	openHindsightGitHub,
	postHindsightIssue,
	saveHindsightIssue,
	showHindsightPictures,
	takeBackHindsightIssue,
	writeHindsightIssue,
} from "@/lib/tauri";
import type { HindsightGitHub, HindsightIssue, HindsightIssueState } from "@/lib/tauri/types";

/** As in `hindsight/page.rs`. */
const MOST_TITLE = 200;
const MOST_TEXT = 8000;

/** A picture it had has a name; one just added has none yet. */
interface Picture {
	name?: string;
	address: string;
}

/** One prepared issue, to change, to approve and to post. */
export function IssueDetail({
	issue,
	github,
	taken,
	onTake,
	onTaken,
	onBack,
	onSaved,
}: {
	issue: HindsightIssue;
	github: HindsightGitHub;
	/** Back from the page of the picture. */
	taken: Taken | null;
	/** Goes to that page, and leaves this one for a moment. */
	onTake: (page: string) => void;
	onTaken: () => void;
	onBack: () => void;
	/** The notes are read again. */
	onSaved: () => Promise<void>;
}) {
	const [title, setTitle] = useState<string>(issue.title);
	const [text, setText] = useState<string>(issue.text);
	/** Null while they are read. */
	const [pictures, setPictures] = useState<Picture[] | null>(null);
	const [problem, setProblem] = useState<string>("");
	const [isBusy, setIsBusy] = useState<boolean>(false);
	/** What looks private in it, until the person says that it may go. */
	const [found, setFound] = useState<string[]>([]);
	const agreed = useRef<string[]>([]);
	const [said, setSaid] = useState<string>("");
	/** The page to take a picture of; empty for none. A wish has nothing to show. */
	const [page, setPage] = useState<string>(issue.isWish ? "" : pageOf(issue.feature));
	/** The person's own words, which name no feature. Loudio words what it noticed itself. */
	const isTold = !issue.feature;
	const [isWriting, setIsWriting] = useState<boolean>(false);
	/** What stood there before the model wrote. */
	const [before, setBefore] = useState<{ title: string; text: string } | null>(null);
	const isApproved = issue.state === "approved";
	const isPosted = issue.state === "posted";
	const isFixed = isApproved || isPosted;
	/** Posting began and broke off, so some of it is on GitHub, or may be. */
	const isHalf = isApproved && Boolean(issue.posted || issue.begun || issue.sent?.length);
	/** Only who posted it can take it back. */
	const needsLogin = !github.login && (isHalf || (isPosted && Boolean(issue.posted?.number)));
	const [isTakingBack, setIsTakingBack] = useState<boolean>(false);
	const number = issue.posted?.number ?? null;
	/** The way in use, once it can be used. */
	const way =
		github.way === "browser" ? "browser"
		: github.way === "signIn" && github.login ? "signIn"
		: null;

	/** Changed and not kept yet. */
	const isChanged = useRef<boolean>(false);
	const list = issue.pictures.join("/");
	useEffect(() => {
		// The notes can be read again while pictures are being chosen.
		if (isChanged.current) return;
		let disposed = false;
		const names = list ? list.split("/") : [];
		void Promise.allSettled(names.map(getHindsightPicture)).then((read) => {
			if (disposed) return;
			setPictures(
				read.flatMap((one, index) => (one.status === "fulfilled" ? [{ name: names[index], address: one.value }] : [])),
			);
			const failed = read.find((one) => one.status === "rejected");
			if (failed) setProblem(String(failed.reason));
		});
		return () => {
			disposed = true;
		};
	}, [list]);

	const save = async (state: HindsightIssueState): Promise<void> => {
		await saveHindsightIssue(issue.id, {
			title,
			text,
			// Not read yet: they stay as they are.
			pictures: pictures ? pictures.flatMap(({ name }) => (name ? [name] : [])) : issue.pictures,
			added: (pictures ?? []).flatMap(({ name, address }) => (name ? [] : [asBase64(address)])),
			state,
		});
	};

	// What was changed is kept, however the page is left.
	const leave = useRef<() => Promise<void>>(async () => {});
	leave.current = async () => {
		if (!isChanged.current) return;
		await save("draft");
		isChanged.current = false;
	};
	useEffect(
		() => () => {
			leave.current().catch((failure: unknown) =>
				logDiagnostic("error", "hindsight", "An issue was not kept", { detail: String(failure) }),
			);
		},
		[],
	);
	const changed = () => {
		isChanged.current = true;
	};

	const run = async (work: () => Promise<void>): Promise<void> => {
		if (isBusy) return;
		setProblem("");
		setSaid("");
		setFound([]);
		setIsBusy(true);
		try {
			await work();
		} catch (failure) {
			setProblem(failure instanceof Error ? failure.message : String(failure));
		} finally {
			setIsBusy(false);
		}
	};

	/** The model tidies what is kept, so what was changed is kept first. */
	const word = async (): Promise<void> => {
		setIsWriting(true);
		try {
			const hasNew = isChanged.current && pictures?.some(({ name }) => !name);
			await leave.current();
			if (hasNew) {
				// They have names now. Without these, they would be added once more.
				setPictures(null);
				await onSaved();
			}
			const written = await writeHindsightIssue(issue.id);
			setBefore({ title, text });
			changed();
			setTitle(written.title);
			setText(written.text);
			setSaid("Tidied by the model on this computer. Read it before you approve it.");
		} finally {
			setIsWriting(false);
		}
	};

	const wantsPicture = Boolean(page) && pictures?.length === 0;

	/** A picture if there is none, then the person's words. */
	const finish = () =>
		run(async () => {
			if (wantsPicture) {
				await leave.current();
				onTake(page);
				return;
			}
			await word();
		});

	// Back with the picture: the page was built anew, so its pictures are read first.
	const [isTaken, setIsTaken] = useState<boolean>(false);
	const isRead = pictures !== null;
	useEffect(() => {
		if (!taken || !isRead) return;
		onTaken();
		const { picture, problem: missed } = taken;
		if (!picture) {
			setProblem(`No picture was taken. ${missed ?? ""}`.trim());
			setPage("");
			return;
		}
		changed();
		setPictures((now) => [...(now ?? []), { address: picture }]);
		setText((now) => withPicture(now, taken.page));
		setIsTaken(true);
	}, [taken, isRead, onTaken]);
	// After it, so that what is kept has the picture.
	useEffect(() => {
		if (!isTaken) return;
		setIsTaken(false);
		if (isTold) void run(word);
		else setSaid("The picture is added. Look at it before you approve it.");
		// eslint-disable-next-line react-hooks/exhaustive-deps -- once for each picture
	}, [isTaken]);

	const decide = (state: HindsightIssueState, isLeaving: boolean) =>
		run(async () => {
			await save(state);
			isChanged.current = false;
			await onSaved();
			if (isLeaving) onBack();
		});

	/** Posts it, or opens GitHub's page for it. */
	const send = async (): Promise<void> => {
		const done = way === "signIn" || isHalf ? await postHindsightIssue(issue.id, agreed.current) : await browseHindsightIssue(issue.id, agreed.current);
		setFound(done.private);
		if (done.private.length > 0) return;
		if (done.copy) await copyToClipboard(done.copy);
		if (done.isThere) {
			setSaid(way === "signIn" ? "You had posted it in the browser already, so it was not sent again." : "It is on GitHub already, and its page is open. Press I posted it.");
		} else if (way === "signIn" || isHalf) {
			setSaid(done.addedTo ? `Added to issue ${done.addedTo}, which is about the same.` : "Posted.");
		} else if (done.addedTo) {
			setSaid(`GitHub has this already, as issue ${done.addedTo}. Your text is copied: paste it there as a comment.`);
		} else {
			setSaid(done.copy ? "The page is open. The text was too long for it, so it is copied: paste it there." : "The page is open in your browser.");
		}
	};

	const approve = () =>
		run(async () => {
			await save("approved");
			isChanged.current = false;
			try {
				if (way) await send();
			} finally {
				await onSaved();
			}
		});

	const act = (work: () => Promise<void>) =>
		run(async () => {
			try {
				await work();
			} finally {
				await onSaved();
			}
		});

	const sendAsItIs = () => {
		agreed.current = [...agreed.current, ...found];
		return act(send);
	};

	const add = (files: File[]) => {
		if (isFixed || !pictures) return;
		void run(async () => {
			const read = await readPictures(files, MOST_PICTURES - pictures.length);
			if (read.pictures.length > 0) changed();
			setPictures((now) => [...(now ?? []), ...read.pictures.map((address) => ({ address }))]);
			setProblem(read.problem);
		});
	};

	const takeBack =
		isTakingBack ?
			<>
				<button
					type="button"
					className="btn btn-danger"
					disabled={isBusy || needsLogin}
					onClick={() => {
						setIsTakingBack(false);
						void act(() => takeBackHindsightIssue(issue.id));
					}}>
					Delete it on GitHub
				</button>
				<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => setIsTakingBack(false)}>
					Keep
				</button>
			</>
		:	<button type="button" className="btn btn-ghost" disabled={isBusy || needsLogin} onClick={() => setIsTakingBack(true)}>
				Take it back
			</button>;

	return (
		<div className="app-page hindsight-issue">
			<div className="notes-view-head">
				<button
					type="button"
					className="icon-btn"
					aria-label="Back"
					disabled={isBusy}
					onClick={() =>
						void run(async () => {
							if (isChanged.current) {
								await leave.current();
								await onSaved();
							}
							onBack();
						})
					}>
					<ArrowLeft size={16} />
				</button>
				<h1 className="hindsight-title">
					{isPosted ? "Issue on GitHub"
					: isApproved ? "Approved issue"
					: "Prepared issue"}
				</h1>
			</div>

			<p className="page-note">
				{isPosted && number ?
					"Take it back to delete its text and pictures there. The title stays on GitHub, and what others wrote as well."
				: isPosted ?
					"You posted it in your browser, so it can only be changed or closed there."
				: isHalf ?
					"It broke off on the way, so a part of it may be on GitHub. Try again, or take it back."
				: isApproved && !way ?
					"It waits here until you choose how it gets to GitHub. To change it, take your OK back."
				: isApproved && way === "browser" ?
					"Press Create on GitHub's page, then tell Loudio here that you posted it. To change it, take your OK back."
				: isApproved ?
					"It is not on GitHub yet. To change it, take your OK back."
				: issue.pictures.length > 0 ?
					"Anyone can read Loudio's issues on GitHub. In pictures Loudio took of itself, your own text is covered; look at them all the same."
				:	"Anyone can read Loudio's issues on GitHub. Change what you like before you approve it."
				}
			</p>
			{!isPosted && way === "signIn" && !github.takesPictures && (pictures ?? issue.pictures).length > 0 ?
				<p className="page-note">GitHub does not take pictures from Loudio yet, so these stay here.</p>
			:	null}

			<form className="hindsight-feedback" onPaste={(event) => pastePictures(event, add)} onSubmit={(event) => event.preventDefault()}>
				<label className="add-field">
					<span className="label">Title</span>
					<input
						className="field"
						maxLength={MOST_TITLE}
						value={title}
						readOnly={isFixed || isWriting}
						onChange={(event) => {
							changed();
							setTitle(event.target.value);
						}}
					/>
				</label>
				<label className="add-field">
					<span className="label">Text</span>
					<textarea
						className="textarea hindsight-issue-text"
						maxLength={MOST_TEXT}
						value={text}
						readOnly={isFixed || isWriting}
						onChange={(event) => {
							changed();
							setText(event.target.value);
						}}
					/>
				</label>
				<div className="hindsight-issue-pictures">
					{!pictures ?
						<p className="muted">Loading…</p>
					:	<PictureField
							pictures={pictures.map(({ address }) => address)}
							isBusy={isBusy || isFixed}
							onFiles={add}
							onRemove={(index) => {
								changed();
								if (pictures.length === 1) setText(withoutPicture);
								setPictures((now) => now?.filter((_, at) => at !== index) ?? null);
							}}
						/>
					}
				</div>
				{isFixed || (!isTold && pictures?.length !== 0) ? null : (
					<div className="hindsight-finish">
						{pictures?.length === 0 ?
							<Select label="Page for the picture" value={page} onChange={setPage}>
								<option value="">No picture</option>
								{SHOT_PAGES.map(({ label }) => (
									<option key={label} value={label}>
										Picture of {label}
									</option>
								))}
							</Select>
						:	null}
						<button type="button" className="btn btn-ghost" disabled={isBusy || !pictures || (!isTold && !wantsPicture)} onClick={() => void finish()}>
							{isTold ? <Sparkles size={15} aria-hidden="true" /> : <Camera size={15} aria-hidden="true" />}{" "}
							{!isTold ? "Take the picture"
							: wantsPicture ? "Take the picture and tidy my words"
							: "Tidy my words"}
						</button>
						{before ?
							<button
								type="button"
								className="btn btn-ghost"
								disabled={isBusy}
								onClick={() => {
									changed();
									setTitle(before.title);
									setText(before.text);
									setBefore(null);
									setSaid("");
								}}>
								Use the text from before
							</button>
						:	null}
					</div>
				)}
				{problem ?
					<p className="app-status app-status-error" role="alert">
						{problem}
					</p>
				:	null}
			</form>

			{found.length > 0 ?
				<p className="app-status app-status-error" role="alert">
					Nothing was sent. This may be private, and anyone could read it: {found.join(", ")}. Take your OK back to change it.
				</p>
			:	null}
			{(isApproved && !way && !isHalf) || needsLogin ?
				<SettingGroup title={needsLogin ? "Sign in to take it back" : "How should it get to GitHub?"}>
					<GitHubWay github={github} onChange={onSaved} />
				</SettingGroup>
			:	null}

			<div className="notes-actions">
				{isPosted ?
					<>
						{number ?
							<button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void run(() => openHindsightGitHub(number))}>
								Open on GitHub
							</button>
						:	null}
						{number ?
							takeBack
						:	<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void act(() => takeBackHindsightIssue(issue.id))}>
								I did not post it
							</button>
						}
					</>
				: isApproved ?
					<>
						{isHalf || way === "signIn" ?
							<button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void sendAsItIs()}>
								{found.length > 0 ? "Post it as it is" : "Post"}
							</button>
						: way === "browser" && found.length > 0 ?
							<button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void sendAsItIs()}>
								Open GitHub as it is
							</button>
						: way === "browser" ?
							<>
								<button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void act(send)}>
									Open GitHub
								</button>
								<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void act(() => markHindsightIssuePosted(issue.id))}>
									I posted it
								</button>
								{issue.pictures.length > 0 ?
									<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void run(() => showHindsightPictures(issue.id))}>
										Show the pictures
									</button>
								:	null}
							</>
						:	null}
						{isHalf ?
							takeBack
						:	<button
								type="button"
								className="btn btn-ghost"
								disabled={isBusy}
								onClick={() => void decide("draft", false)}>
								Take the OK back
							</button>
						}
					</>
				:	<>
						<button
							type="button"
							className="btn btn-primary"
							disabled={isBusy || !pictures || !title.trim()}
							onClick={() => void approve()}>
							{way === "signIn" ? "Approve and post"
							: way === "browser" ? "Approve and open GitHub"
							: "Approve"}
						</button>
						<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void decide("dropped", true)}>
							Not for GitHub
						</button>
					</>
				}
			</div>
			{/* Below the buttons, so that they do not move away under the pointer. */}
			{said || isBusy ?
				<p className="page-note" role="status">
					{isWriting ? "The model is tidying your words. The first time, it takes a while to load." : isBusy ? "One moment…" : said}
				</p>
			:	null}
		</div>
	);
}
