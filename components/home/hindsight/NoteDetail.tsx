"use client";

import { useEffect, useState } from "react";
import { ArrowLeft, Trash2 } from "lucide-react";

import { howOften, noteState } from "@/components/home/hindsight/noteText";
import { SettingGroup, SettingRow } from "@/components/home/parts";
import { getHindsightPicture } from "@/lib/tauri";
import type { HindsightNote, WorkArea } from "@/lib/tauri/types";

const SYSTEMS: Record<string, string> = { macos: "Mac", linux: "Linux", windows: "Windows" };

const when = (ms: number): string =>
	new Date(ms).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

function Pictures({ names }: { names: string[] }) {
	const [pictures, setPictures] = useState<string[] | null>(null);
	const [problem, setProblem] = useState<string>("");
	// The list is a new one each time the notes are read; its names stay the same.
	const list = names.join("/");
	useEffect(() => {
		let disposed = false;
		void Promise.allSettled(list.split("/").map(getHindsightPicture)).then((read) => {
			if (disposed) return;
			const failed = read.find((one) => one.status === "rejected");
			setPictures(read.flatMap((one) => (one.status === "fulfilled" ? [one.value] : [])));
			setProblem(failed ? String(failed.reason) : "");
		});
		return () => {
			disposed = true;
		};
	}, [list]);
	return (
		<SettingGroup title="Your pictures">
			{problem ?
				<p className="setting-problem" role="alert">
					{problem}
				</p>
			:	null}
			{!pictures ?
				<p className="hindsight-words muted">Loading…</p>
			: pictures.length > 0 ?
				<div className="hindsight-pictures">
					{pictures.map((picture, index) => (
						// eslint-disable-next-line @next/next/no-img-element
						<img key={index} src={picture} alt={`Picture ${index + 1} you added`} />
					))}
				</div>
			:	null}
		</SettingGroup>
	);
}

/** Everything Hindsight knows about one matter. */
export function NoteDetail({
	note,
	onBack,
	onDelete,
	onOpenChat,
	hasIssue,
	isOnGitHub,
	onIssue,
}: {
	note: HindsightNote;
	onBack: () => void;
	onDelete: () => void;
	onOpenChat: (area: WorkArea, id: string) => void;
	hasIssue: boolean;
	/** Only this note knows how to take its issue back. */
	isOnGitHub: boolean;
	/** Opens its issue, and makes one first if there is none. */
	onIssue: () => void;
}) {
	const [confirmingDelete, setConfirmingDelete] = useState<boolean>(false);
	const state = noteState(note);
	const said = note.said;
	return (
		<div className="app-page">
			<div className="notes-view-head">
				<button
					type="button"
					className="icon-btn"
					aria-label="Back"
					onClick={onBack}>
					<ArrowLeft size={16} />
				</button>
				<h1 className="hindsight-title">{note.title}</h1>
				{state ?
					<span className={state.className ? `chip ${state.className}` : "chip"}>{state.label}</span>
				:	null}
			</div>

			{note.feedback ?
				<>
					{note.feedback.words ?
						<SettingGroup title={note.isWish ? "Your wish" : "What you wrote"}>
							<p className="hindsight-words">{note.feedback.words}</p>
						</SettingGroup>
					:	null}
					{note.feedback.pictures.length > 0 ?
						<Pictures names={note.feedback.pictures} />
					:	null}
				</>
			:	null}

			<SettingGroup title="What Loudio knows">
				{note.detail ?
					<SettingRow title={note.kind === "hardToFind" ? "Where it is" : "Why, or with what"} hint={note.detail} />
				:	null}
				{note.lastTime ?
					<SettingRow title="The last time" hint={note.lastTime} />
				:	null}
				{note.feedback ?
					<SettingRow title="Told" hint={when(note.firstMs)} />
				:	<SettingRow
						title="How often"
						hint={
							note.times === 1 ?
								`Once, ${when(note.lastMs)}`
							:	`${note.times === 2 ? "Twice" : howOften(note.times)}, first ${when(note.firstMs)}, last ${when(note.lastMs)}`
						}
					/>
				}
				<SettingRow
					title="Seen on"
					hint={`${SYSTEMS[note.system] ?? note.system}, Loudio ${note.versions.join(", ")}`}
				/>
				{!note.feedback && note.kind === "problem" ?
					<SettingRow
						title="Since then"
						hint={
							note.workedSince === 0 ? "Not used again without it"
							: note.workedSince === 1 ? "It worked once"
							: `It worked ${howOften(note.workedSince)}`
						}
					/>
				:	null}
			</SettingGroup>

			{confirmingDelete && isOnGitHub ?
				<p className="page-note" role="status">
					Its issue stays on GitHub, and Loudio can then no longer take it back.
				</p>
			:	null}
			<div className="notes-actions">
				<button type="button" className="btn btn-ghost" onClick={onIssue}>
					{hasIssue ? "Open its issue" : "Prepare an issue"}
				</button>
				{said ?
					<button
						type="button"
						className="btn btn-ghost"
						onClick={() => onOpenChat(note.feature === "code" ? "code" : "chat", said.chat)}>
						Open the {note.feature === "code" ? "task" : "chat"}
					</button>
				:	null}
				{confirmingDelete ?
					<>
						<button type="button" className="btn btn-danger" onClick={onDelete}>
							Delete this for good
						</button>
						<button type="button" className="btn btn-ghost" onClick={() => setConfirmingDelete(false)}>
							Keep
						</button>
					</>
				:	<button type="button" className="btn btn-ghost" onClick={() => setConfirmingDelete(true)}>
						<Trash2 size={14} aria-hidden="true" /> Delete
					</button>
				}
			</div>
		</div>
	);
}
