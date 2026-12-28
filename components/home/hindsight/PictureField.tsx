"use client";

import type { ClipboardEvent } from "react";
import { ImagePlus, X } from "lucide-react";

import { describeError, logDiagnostic } from "@/lib/diagnostics";
import { pngFrom, shrinkPicture } from "@/lib/pictures";
import { getPastedPicture } from "@/lib/tauri/hindsight";

/** As in `hindsight/page.rs`. */
export const MOST_PICTURES = 4;

/** Makes the files smaller. Those that cannot be read do not hold up the others:
 *  `problem` tells of them. */
export async function readPictures(files: File[], room: number): Promise<{ pictures: string[]; problem: string }> {
	const chosen = files.filter((file) => file.type.startsWith("image/"));
	const read = await Promise.allSettled(chosen.slice(0, room).map(shrinkPicture));
	const pictures = read.flatMap((one) => (one.status === "fulfilled" ? [one.value] : []));
	const unread = read.length - pictures.length + files.length - chosen.length;
	const problems = [
		unread > 0 ? `${unread === 1 ? "One file" : `${unread} files`} could not be read as a picture. Try a PNG or a JPEG.` : "",
		chosen.length > room ? `At most ${MOST_PICTURES} pictures can be added.` : "",
	];
	return { pictures, problem: problems.filter(Boolean).join(" ") };
}

/** For the form around it: pictures pasted anywhere in it are added. */
export function pastePictures(event: ClipboardEvent, onFiles: (files: File[]) => void): void {
	const files = [...event.clipboardData.files];
	if (files.length > 0) {
		event.preventDefault();
		onFiles(files);
	} else if (!event.clipboardData.types.includes("text/plain")) {
		void getPastedPicture()
			.then((png) => png && onFiles([pngFrom(png)]))
			.catch((error) => logDiagnostic("warn", "hindsight", "The picture could not be pasted", describeError(error)));
	}
}

export function PictureField({
	pictures,
	isBusy,
	onFiles,
	onRemove,
}: {
	/** `data:` addresses. */
	pictures: string[];
	isBusy: boolean;
	onFiles: (files: File[]) => void;
	onRemove: (index: number) => void;
}) {
	const isOff = isBusy || pictures.length >= MOST_PICTURES;
	return (
		<>
			{pictures.length > 0 ?
				<div className="hindsight-pictures">
					{pictures.map((picture, index) => (
						<span key={`${index}-${picture.length}`}>
							{/* eslint-disable-next-line @next/next/no-img-element */}
							<img src={picture} alt={`Picture ${index + 1}`} />
							<button
								type="button"
								className="icon-btn"
								aria-label={`Remove picture ${index + 1}`}
								disabled={isBusy}
								onClick={() => onRemove(index)}>
								<X size={13} />
							</button>
						</span>
					))}
				</div>
			:	null}
			<div className="hindsight-add">
				<label className="btn btn-ghost" aria-disabled={isOff}>
					<ImagePlus size={15} aria-hidden="true" /> Add pictures
					<input
						type="file"
						accept="image/*"
						multiple
						disabled={isOff}
						onChange={(event) => {
							const files = [...(event.target.files ?? [])];
							// So that the same picture can be chosen again.
							event.target.value = "";
							onFiles(files);
						}}
					/>
				</label>
				<span className="muted">or paste them here</span>
			</div>
		</>
	);
}
