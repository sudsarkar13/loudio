"use client";

import { useEffect, useState } from "react";
import { FileText, Globe } from "lucide-react";

import { listDocuments } from "@/lib/tauri";
import type { WorkDocument } from "@/lib/tauri/types";

/** Every document chats have made. Each opens in the chat that made it. */
export function DocumentsPage({ changedAt, onOpen }: { changedAt: unknown; onOpen: (chat: string) => void }) {
	const [documents, setDocuments] = useState<WorkDocument[] | null>(null);
	useEffect(() => {
		void listDocuments()
			.then(setDocuments)
			.catch(() => setDocuments([]));
	}, [changedAt]);
	return (
		<div className="work-page">
			<header className="work-head" data-tauri-drag-region />
			<div className="work-scroll">
				<div className="app-page">
					<header className="page-head">
						<h1>Your library</h1>
					</header>
					{documents?.length === 0 ?
						<p className="work-empty">Nothing yet. Ask for a letter, a list or a page in a chat, and it is kept here.</p>
					:	<div className="list">
							{(documents ?? []).map((one) => {
								const Icon = /\.html?$/i.test(one.path) ? Globe : FileText;
								return (
									<button
										key={`${one.chat}/${one.path}`}
										type="button"
										className="list-row task-row"
										onClick={() => onOpen(one.chat)}>
										<Icon size={16} aria-hidden="true" />
										<span className="list-row-main">
											{one.path} <span className="muted">from {one.title}</span>
										</span>
										<span className="muted">{new Date(one.updatedAtMs).toLocaleDateString()}</span>
									</button>
								);
							})}
						</div>
					}
				</div>
			</div>
		</div>
	);
}
