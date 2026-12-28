"use client";

import { useState, type ClipboardEvent } from "react";
import { ImagePlus, X } from "lucide-react";

import { Select } from "@/components/home/parts";
import { Dialog } from "@/components/work/Dialog";
import { shrinkPicture } from "@/lib/pictures";

/** As in `hindsight/page.rs`. */
const MOST_PICTURES = 4;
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
	const isFull = draft.pictures.length >= MOST_PICTURES;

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

	const add = (files: File[]) =>
		run(async () => {
			const chosen = files.filter((file) => file.type.startsWith("image/"));
			const room = MOST_PICTURES - draft.pictures.length;
			// One that cannot be read does not hold up the others.
			const read = await Promise.allSettled(chosen.slice(0, room).map(shrinkPicture));
			const pictures = read.flatMap((one) => (one.status === "fulfilled" ? [one.value] : []));
			onDraft((now) => ({ ...now, pictures: [...now.pictures, ...pictures] }));
			const unread = read.length - pictures.length + files.length - chosen.length;
			const problems = [
				unread > 0 ? `${unread === 1 ? "One file" : `${unread} files`} could not be read as a picture. Try a PNG or a JPEG.` : "",
				chosen.length > room ? `At most ${MOST_PICTURES} pictures can be added.` : "",
			];
			setProblem(problems.filter(Boolean).join(" "));
		});

	const onPaste = (event: ClipboardEvent) => {
		const files = [...event.clipboardData.files];
		if (files.length === 0 || isBusy) return;
		event.preventDefault();
		void add(files);
	};

	return (
		<Dialog title="Give feedback" onClose={onClose}>
			<form
				className="hindsight-feedback"
				onPaste={onPaste}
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
				{draft.pictures.length > 0 ?
					<div className="hindsight-pictures">
						{draft.pictures.map((picture, index) => (
							<span key={`${index}-${picture.length}`}>
								{/* eslint-disable-next-line @next/next/no-img-element */}
								<img src={picture} alt={`Picture ${index + 1}`} />
								<button
									type="button"
									className="icon-btn"
									aria-label={`Remove picture ${index + 1}`}
									onClick={() =>
										onDraft((now) => ({ ...now, pictures: now.pictures.filter((_, at) => at !== index) }))
									}>
									<X size={13} />
								</button>
							</span>
						))}
					</div>
				:	null}
				<div className="hindsight-add">
					<label className="btn btn-ghost" aria-disabled={isFull || isBusy}>
						<ImagePlus size={15} aria-hidden="true" /> Add pictures
						<input
							type="file"
							accept="image/*"
							multiple
							disabled={isFull || isBusy}
							onChange={(event) => {
								const files = [...(event.target.files ?? [])];
								// So that the same picture can be chosen again.
								event.target.value = "";
								void add(files);
							}}
						/>
					</label>
					<span className="muted">or paste them here</span>
				</div>
				<p className="muted">
					Kept on this computer and sent nowhere. Pictures are made smaller, without the place and camera
					details in them.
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
