"use client";

import { useState } from "react";

import { MOST_PICTURES, pastePictures, PictureField, readPictures } from "@/components/home/hindsight/PictureField";
import { Select } from "@/components/home/parts";
import { Dialog } from "@/components/work/Dialog";

/** As in `hindsight/page.rs`. */
const MOST_WORDS = 4000;

export interface Draft {
	isWish: boolean;
	words: string;
	/** `data:` addresses. */
	pictures: string[];
}

/** Takes the person's own words and pictures. The draft outlives the window. */
export function FeedbackDialog({
	draft,
	onDraft,
	onSend,
	onClose,
}: {
	draft: Draft;
	onDraft: (change: (draft: Draft) => Draft) => void;
	/** Rejects when it was not kept. */
	onSend: () => Promise<void>;
	onClose: () => void;
}) {
	const [problem, setProblem] = useState<string>("");
	const [isBusy, setIsBusy] = useState<boolean>(false);

	const run = async (work: () => Promise<void>): Promise<void> => {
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

	const add = (files: File[]) => {
		if (isBusy) return;
		void run(async () => {
			const { pictures, problem: unread } = await readPictures(files, MOST_PICTURES - draft.pictures.length);
			onDraft((now) => ({ ...now, pictures: [...now.pictures, ...pictures] }));
			setProblem(unread);
		});
	};

	return (
		<Dialog title="Give feedback" onClose={onClose}>
			<form
				className="hindsight-feedback"
				onPaste={(event) => pastePictures(event, add)}
				onSubmit={(event) => {
					event.preventDefault();
					void run(onSend);
				}}>
				<div className="add-field">
					<span className="label">What is it?</span>
					<Select
						label="What is it?"
						value={draft.isWish ? "wish" : "problem"}
						onChange={(value) => onDraft((now) => ({ ...now, isWish: value === "wish" }))}>
						<option value="problem">A problem or an experience</option>
						<option value="wish">A wish</option>
					</Select>
				</div>
				<label className="add-field">
					<span className="label">What happened, or what would you like?</span>
					<textarea
						className="textarea"
						rows={5}
						maxLength={MOST_WORDS}
						placeholder="Type, or dictate"
						value={draft.words}
						onChange={(event) => {
							const words = event.target.value;
							onDraft((now) => ({ ...now, words }));
						}}
					/>
				</label>
				<PictureField
					pictures={draft.pictures}
					isBusy={isBusy}
					onFiles={add}
					onRemove={(index) =>
						onDraft((now) => ({ ...now, pictures: now.pictures.filter((_, at) => at !== index) }))
					}
				/>
				<p className="muted">
					Kept on this computer. Loudio prepares an issue for GitHub from it, and sends nothing without your
					OK. Pictures are made smaller, without the place and camera details in them.
				</p>
				{problem ?
					<p className="app-status app-status-error" role="alert">
						{problem}
					</p>
				:	null}
				<div className="work-dialog-actions">
					<button type="button" className="btn btn-ghost" onClick={onClose}>
						Cancel
					</button>
					<button
						type="submit"
						className="btn btn-primary"
						disabled={isBusy || (!draft.words.trim() && draft.pictures.length === 0)}>
						Save
					</button>
				</div>
			</form>
		</Dialog>
	);
}
