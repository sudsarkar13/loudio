"use client";

import { useEffect, useState } from "react";

import { SettingRow } from "@/components/home/parts";
import { DeleteAllDialog } from "@/components/work/Dialog";
import { clearChats } from "@/components/work/clearChats";
import { listChats } from "@/lib/tauri";
import type { WorkArea } from "@/lib/tauri/types";

const plural = (count: number, one: string) => `${count} ${one}${count === 1 ? "" : "s"}`;

/** Deletes every chat or every task, in Settings, Privacy. */
export function HistorySettings() {
	const [counts, setCounts] = useState<Record<WorkArea, number>>({ chat: 0, code: 0 });
	const [asked, setAsked] = useState<WorkArea | null>(null);
	const [said, setSaid] = useState<string>("");

	const count = () =>
		listChats()
			.then((chats) => setCounts({ chat: chats.filter((chat) => chat.area === "chat").length, code: chats.filter((chat) => chat.area === "code").length }))
			.catch(() => setCounts({ chat: 0, code: 0 }));
	useEffect(() => {
		void count();
	}, []);

	const clear = (area: WorkArea) =>
		void clearChats(area)
			.then((deleted) => setSaid(`Deleted ${plural(deleted, area === "chat" ? "chat" : "task")}.`))
			.catch((failure: unknown) => setSaid(String(failure)))
			.finally(() => void count());

	return (
		<>
			<SettingRow title="Chat history" hint={`${plural(counts.chat, "chat")}. Documents they made go to the Bin.`}>
				<button type="button" className="btn btn-ghost" disabled={counts.chat === 0} onClick={() => setAsked("chat")}>
					Delete all…
				</button>
			</SettingRow>
			<SettingRow title="Code tasks" hint={`${plural(counts.code, "task")}. Files in projects stay as they are.`}>
				<button type="button" className="btn btn-ghost" disabled={counts.code === 0} onClick={() => setAsked("code")}>
					Delete all…
				</button>
			</SettingRow>
			{said ?
				<p className="setting-note" role="status">
					{said}
				</p>
			:	null}
			{asked ?
				<DeleteAllDialog area={asked} count={counts[asked]} onDelete={() => clear(asked)} onClose={() => setAsked(null)} />
			:	null}
		</>
	);
}
