"use client";

import { FoldVertical } from "lucide-react";

import { SettingRow, Switch } from "@/components/home/parts";
import { Dialog } from "@/components/work/Dialog";
import type { OpenedChat, WorkArea } from "@/lib/tauri/types";

/** How full a chat is, and what is done about it. */
export function ContextDialog({
	opened,
	area,
	autoFiles,
	onAutoFiles,
	onShorten,
	onClose,
}: {
	opened: OpenedChat | null;
	area: WorkArea;
	autoFiles: boolean;
	onAutoFiles: (on: boolean) => void;
	onShorten: () => void;
	onClose: () => void;
}) {
	const used = opened ? roomUsed(opened) : 0;
	return (
		<Dialog title="Room in this chat" onClose={onClose}>
			<p className="muted">
				The model can only look at so much at once. This chat takes {used}% of it
				{opened ? `: about ${opened.chat.used.toLocaleString()} of ${opened.room.toLocaleString()} word pieces` : ""}.
			</p>
			<div className="room-meter" role="img" aria-label={`${used}% used`}>
				<i style={{ width: `${used}%` }} />
			</div>
			<p className="muted">
				When it is nearly full, Loudio shortens the older messages for the model by itself. You still see all of them.
			</p>
			{opened?.chat.summary ?
				<div className="setting-card room-summary">
					<strong>Shortened so far</strong>
					<p className="muted">{opened.chat.summary}</p>
				</div>
			:	null}
			{area === "code" ?
				<div className="setting-card">
					<SettingRow
						title="Add the right files by itself"
						hint="Loudio adds the files your message seems to be about. They show under the message.">
						<Switch label="Add the right files by itself" checked={autoFiles} onChange={onAutoFiles} />
					</SettingRow>
				</div>
			:	null}
			<div className="work-dialog-actions">
				<button
					type="button"
					className="btn btn-primary"
					disabled={!opened || opened.working}
					onClick={() => {
						onClose();
						onShorten();
					}}>
					<FoldVertical size={15} aria-hidden="true" /> Shorten now
				</button>
			</div>
		</Dialog>
	);
}

/** Percent of the room a chat takes. */
export function roomUsed({ chat, room }: OpenedChat): number {
	return Math.min(100, Math.round((chat.used / Math.max(1, room)) * 100));
}
