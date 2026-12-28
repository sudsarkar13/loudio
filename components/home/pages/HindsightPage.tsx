"use client";

import { useCallback, useRef, useState } from "react";

import { DayReport } from "@/components/home/hindsight/DayReport";
import { FeedbackDialog, type Draft } from "@/components/home/hindsight/FeedbackDialog";
import { GitHubWay } from "@/components/home/hindsight/GitHubWay";
import { IssueDetail } from "@/components/home/hindsight/IssueDetail";
import { IssueList } from "@/components/home/hindsight/IssueList";
import { NoteDetail } from "@/components/home/hindsight/NoteDetail";
import { NoteList } from "@/components/home/hindsight/NoteList";
import { WorkingList } from "@/components/home/hindsight/WorkingList";
import type { Taken } from "@/components/home/hindsight/shotPages";
import { useHindsight } from "@/components/home/hindsight/useHindsight";
import { EmptyState, IntroBanner, IntroInfo, PageHeader, Select, SettingGroup } from "@/components/home/parts";
import type { WorkArea } from "@/lib/tauri/types";

const TABS = ["Today", "Problems", "Wishes", "Issues", "What works"] as const;
type Tab = (typeof TABS)[number];

const INTRO_KEY = "loudio:ui:intro:hindsight";
const ALL = "all";
/** As in `hindsight/features.rs`; "Loudio" is everything else. */
const PARTS = ["Voice", "Chat", "Code", "Loudio"];
const NO_DRAFT: Draft = { isWish: false, words: "", pictures: [] };

/** What Loudio noticed about itself, and the place to tell it more. */
export function HindsightPage({
	chatCount,
	onOpenChat,
	taken,
	onTake,
	onTaken,
}: {
	/** A deleted chat takes its notes along, so they are read again. */
	chatCount: number;
	onOpenChat: (area: WorkArea, id: string) => void;
	/** This page was left for a picture, and is back with it. */
	taken: Taken | null;
	onTake: (id: string, page: string) => void;
	onTaken: () => void;
}) {
	const { look, problem, refresh, tell, prepare, remove } = useHindsight(chatCount);
	const [tab, setTab] = useState<Tab>(taken ? "Issues" : "Today");
	const [part, setPart] = useState<string>(ALL);
	/** Kept here, so that a note opened from an earlier day leads back to it. */
	const [day, setDay] = useState<string | null>(null);
	const [openId, setOpenId] = useState<string | null>(null);
	const [issueId, setIssueId] = useState<string | null>(taken?.id ?? null);
	const [draft, setDraft] = useState<Draft>(NO_DRAFT);
	const [isTelling, setIsTelling] = useState<boolean>(false);
	const [said, setSaid] = useState<string>("");
	const top = useRef<HTMLDivElement>(null);
	const stopTelling = useCallback(() => setIsTelling(false), []);

	const openNote = (id: string) => {
		setOpenId(id);
		setSaid("");
	};

	const issue = look?.issues.find((one) => one.id === issueId);
	if (look && issue) {
		return (
			<IssueDetail
				key={issue.id}
				issue={issue}
				github={look.github}
				taken={taken?.id === issue.id ? taken : null}
				onTake={(page) => onTake(issue.id, page)}
				onTaken={onTaken}
				onBack={() => setIssueId(null)}
				onSaved={refresh}
			/>
		);
	}

	const open = look?.notes.find((note) => note.id === openId);
	if (open) {
		return (
			<NoteDetail
				key={open.id}
				note={open}
				onBack={() => setOpenId(null)}
				onDelete={() => {
					setOpenId(null);
					void remove(open.id);
				}}
				onOpenChat={onOpenChat}
				isOnGitHub={look?.issues.some((one) => one.id === open.id && (one.posted || one.begun)) ?? false}
				hasIssue={look?.issues.some((one) => one.id === open.id) ?? false}
				onIssue={async () => {
					if (!look?.issues.some((one) => one.id === open.id)) await prepare(open.id);
					setIssueId(open.id);
				}}
			/>
		);
	}

	const problems = look?.notes.filter((note) => !note.isWish) ?? [];
	const parts = PARTS.filter((one) => problems.some((note) => note.part === one));
	// The part chosen may have gone with its last note.
	const shownPart = parts.includes(part) ? part : ALL;
	const shownProblems = shownPart === ALL ? problems : problems.filter((note) => note.part === shownPart);
	const hasWay = look?.github.way === "browser" || (look?.github.way === "signIn" && Boolean(look.github.login));
	const wishes = look?.notes.filter((note) => note.isWish) ?? [];

	return (
		<div className="app-page hindsight-page" ref={top}>
			<PageHeader title="Hindsight">
				<IntroInfo storageKey={INTRO_KEY} label="About Hindsight" />
				<button
					type="button"
					className="btn btn-primary"
					onClick={() => {
						// What is already written keeps its kind.
						setDraft((now) => (now.words || now.pictures.length ? now : { ...now, isWish: tab === "Wishes" }));
						setIsTelling(true);
					}}>
					Give feedback
				</button>
			</PageHeader>

			<IntroBanner storageKey={INTRO_KEY} title="Loudio looks back on its own day">
				It notes what failed, what was slow and what it could not do, so that it can be fixed. What you
				dictate, write in a chat or record is never in these notes. Nothing here leaves this computer without your OK.
			</IntroBanner>

			<div className="work-tabs" role="tablist" aria-label="Hindsight">
				{TABS.map((one) => (
					<button key={one} type="button" role="tab" aria-selected={tab === one} onClick={() => {
							setTab(one);
							setSaid("");
						}}>
						{one}
					</button>
				))}
			</div>

			{problem ?
				<p className="app-status app-status-error" role="alert">
					{problem}
				</p>
			:	null}

			{said ?
				<p className="page-note" role="status">
					{said}
				</p>
			:	null}

			{!look ?
				problem ? null : <EmptyState title="Loading…" />
			: tab === "Today" ?
				<DayReport
					look={look}
					day={day}
					onOpen={openNote}
					onDay={(chosen) => {
						setDay(chosen);
						top.current?.scrollIntoView();
					}}
				/>
			: tab === "Problems" ?
				problems.length === 0 ?
					<EmptyState title="Nothing went wrong yet">
						What fails or is slow shows up here. You can also tell Loudio yourself with Give feedback.
					</EmptyState>
				:	<>
						<div className="list-tools">
							<span className="list-count muted">{shownProblems.length} found</span>
							{parts.length > 1 ?
								<Select label="Part of Loudio" value={shownPart} onChange={setPart}>
									<option value={ALL}>All parts</option>
									{parts.map((one) => (
										<option key={one} value={one}>
											{one === "Loudio" ? "Everything else" : one}
										</option>
									))}
								</Select>
							:	null}
						</div>
						<NoteList notes={shownProblems} onOpen={openNote} />
					</>
			: tab === "Wishes" ?
				wishes.length === 0 ?
					<EmptyState title="No wishes yet">
						What you ask for and Loudio cannot do yet shows up here. You can also add a wish with Give feedback.
					</EmptyState>
				:	<>
						<p className="page-note">What was asked for and Loudio cannot do yet.</p>
						<NoteList notes={wishes} onOpen={openNote} />
					</>
			: tab === "Issues" ?
				look.issues.length === 0 ?
					<EmptyState title="Nothing prepared yet">
						Loudio prepares an issue for GitHub when something fails again, or when you give feedback.
					</EmptyState>
				:	<>
						<p className="page-note">
							Prepared by Loudio for its public issues on GitHub. Nothing is posted without your OK.
							{hasWay ? ` ${look.github.way === "browser" ? "They open in your browser" : `Loudio posts them as ${look.github.login}`}; change that in Settings, Privacy.` : ""}
						</p>
						{hasWay ? null : (
							<SettingGroup title="How should they get to GitHub?">
								<GitHubWay github={look.github} onChange={refresh} />
							</SettingGroup>
						)}
						<IssueList issues={look.issues} onOpen={setIssueId} />
					</>
			:	<WorkingList workings={look.workings} version={look.version} />}

			{isTelling ?
				<FeedbackDialog
					draft={draft}
					onDraft={setDraft}
					onSend={async () => {
						// The addresses start with "data:image/jpeg;base64,".
						await tell(
							draft.isWish,
							draft.words,
							draft.pictures.map((picture) => picture.slice(picture.indexOf(",") + 1)),
						);
						setIsTelling(false);
						setDraft(NO_DRAFT);
						// So that what was just told is in the list.
						setPart(ALL);
						setSaid("Kept on this computer.");
						setTab(draft.isWish ? "Wishes" : "Problems");
					}}
					onClose={stopTelling}
				/>
			:	null}
		</div>
	);
}
