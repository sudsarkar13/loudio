"use client";

import { useEffect, useRef, useState } from "react";
import { ArrowLeft } from "lucide-react";

import { MOST_PICTURES, pastePictures, PictureField, readPictures } from "@/components/home/hindsight/PictureField";
import { logDiagnostic } from "@/lib/diagnostics";
import { asBase64 } from "@/lib/pictures";
import { getHindsightPicture, saveHindsightIssue } from "@/lib/tauri";
import type { HindsightIssue, HindsightIssueState } from "@/lib/tauri/types";

/** As in `hindsight/page.rs`. */
const MOST_TITLE = 200;
const MOST_TEXT = 8000;

/** A picture it had has a name; one just added has none yet. */
interface Picture {
	name?: string;
	address: string;
}

/** One prepared issue, to change and to approve. */
export function IssueDetail({
	issue,
	onBack,
	onSaved,
}: {
	issue: HindsightIssue;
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
	const isApproved = issue.state === "approved";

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
		setIsBusy(true);
		try {
			await work();
		} catch (failure) {
			setProblem(failure instanceof Error ? failure.message : String(failure));
		} finally {
			setIsBusy(false);
		}
	};

	const decide = (state: HindsightIssueState, isLeaving: boolean) =>
		run(async () => {
			await save(state);
			isChanged.current = false;
			await onSaved();
			if (isLeaving) onBack();
		});

	const add = (files: File[]) => {
		if (isApproved || !pictures) return;
		void run(async () => {
			const read = await readPictures(files, MOST_PICTURES - pictures.length);
			if (read.pictures.length > 0) changed();
			setPictures((now) => [...(now ?? []), ...read.pictures.map((address) => ({ address }))]);
			setProblem(read.problem);
		});
	};

	return (
		<div className="app-page">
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
				<h1 className="hindsight-title">{isApproved ? "Approved issue" : "Prepared issue"}</h1>
			</div>

			<p className="page-note">
				{isApproved ?
					"It waits here: Loudio cannot post to GitHub yet. To change it, take your OK back."
				: issue.pictures.length > 0 ?
					"Anyone can read Loudio's issues on GitHub. In pictures Loudio took of itself, your own text is covered; look at them all the same."
				:	"Anyone can read Loudio's issues on GitHub. Change what you like before you approve it."
				}
			</p>

			<form className="hindsight-feedback" onPaste={(event) => pastePictures(event, add)} onSubmit={(event) => event.preventDefault()}>
				<label className="add-field">
					<span className="label">Title</span>
					<input
						className="field"
						maxLength={MOST_TITLE}
						value={title}
						readOnly={isApproved}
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
						readOnly={isApproved}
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
							isBusy={isBusy || isApproved}
							onFiles={add}
							onRemove={(index) => {
								changed();
								setPictures((now) => now?.filter((_, at) => at !== index) ?? null);
							}}
						/>
					}
				</div>
				{problem ?
					<p className="app-status app-status-error" role="alert">
						{problem}
					</p>
				:	null}
			</form>

			<div className="notes-actions">
				{isApproved ?
					<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void decide("draft", false)}>
						Take the OK back
					</button>
				:	<>
						<button
							type="button"
							className="btn btn-primary"
							disabled={isBusy || !pictures || !title.trim()}
							onClick={() => void decide("approved", true)}>
							Approve
						</button>
						<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void decide("dropped", true)}>
							Not for GitHub
						</button>
					</>
				}
			</div>
		</div>
	);
}
