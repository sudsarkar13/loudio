"use client";

import { useState } from "react";
import { Check, Pencil, Trash2 } from "lucide-react";

import { EmptyState, PageHeader } from "@/components/home/parts";
import type { SettingsSection } from "@/components/home/pages/SettingsPage";
import { useExamples } from "@/components/home/useExamples";
import type { AppSettings, Example } from "@/lib/types";

/** Training examples: what was said beside how it should be written, to fix,
 *  approve and export. Reached from Settings. */
export function ExamplesPage({
	settings,
	onOpenSettings,
}: {
	settings: AppSettings;
	onOpenSettings: (section: SettingsSection) => void;
}) {
	const { examples, message, approve, remove, clearAll, exportApproved } = useExamples();
	const [editing, setEditing] = useState<string | null>(null);
	// Deleting everything cannot be undone, so it takes a second press.
	const [confirmingClear, setConfirmingClear] = useState<boolean>(false);

	const waiting = (examples ?? []).filter((example) => !example.approved);
	const approved = (examples ?? []).filter((example) => example.approved);

	return (
		<div className="app-page">
			<PageHeader title="Training examples">
				<button
					type="button"
					className="btn btn-primary"
					disabled={approved.length === 0}
					onClick={() => void exportApproved()}>
					Export approved
				</button>
			</PageHeader>

			<p className="page-note">
				Fix the text until it is how you want Loudio to write, then approve it. Only approved examples are
				exported. Delete any with names or details you would not share.
			</p>

			{message ?
				<p className="page-note" role="status">
					{message}
				</p>
			:	null}

			{!settings.keepExamples ?
				<p className="page-note">
					New examples are not being kept.{" "}
					<button type="button" className="link-btn" onClick={() => onOpenSettings("privacy")}>
						Change this in Settings
					</button>
				</p>
			:	null}

			{examples === null ?
				message ? null : <EmptyState title="Loading…" />
			: examples.length === 0 ?
				<EmptyState title="No examples yet">
					Dictations of four words or more show up here while examples are kept.
				</EmptyState>
			:	<>
					<div className="list-tools">
						<span className="list-count muted">
							{waiting.length} to review · {approved.length} approved
						</span>
						{confirmingClear ?
							<span className="history-confirm">
								<button
									type="button"
									className="btn btn-danger"
									onClick={() => {
										setConfirmingClear(false);
										void clearAll();
									}}>
									Delete all
								</button>
								<button type="button" className="btn btn-ghost" onClick={() => setConfirmingClear(false)}>
									Keep
								</button>
							</span>
						:	<button type="button" className="btn btn-ghost" onClick={() => setConfirmingClear(true)}>
								Clear all
							</button>
						}
					</div>
					<ul className="list">
						{[...waiting, ...approved].map((example) => (
							<ExampleRow
								key={example.id}
								example={example}
								editing={editing === example.id}
								otherOpen={editing !== null && editing !== example.id}
								onEdit={() => setEditing(example.id)}
								onCancel={() => setEditing(null)}
								onApprove={async (written) => {
									if (await approve(example.id, written)) {
										setEditing((open) => (open === example.id ? null : open));
									}
								}}
								onDelete={() => void remove(example.id)}
							/>
						))}
					</ul>
				</>
			}
		</div>
	);
}

function toneName(tone: Example["tone"]): string {
	return tone.charAt(0).toUpperCase() + tone.slice(1);
}

function ExampleRow({
	example,
	editing,
	otherOpen,
	onEdit,
	onCancel,
	onApprove,
	onDelete,
}: {
	example: Example;
	editing: boolean;
	/** Another one is being edited; opening this would lose what was typed. */
	otherOpen: boolean;
	onEdit: () => void;
	onCancel: () => void;
	onApprove: (written: string) => Promise<void>;
	onDelete: () => void;
}) {
	return (
		<li className="list-row example-row">
			<span className="history-entry-body">
				<span className="history-entry-meta muted">
					You said
					{example.approved ? <span className="chip chip-quiet model-fit-good">Approved</span> : null}
				</span>
				<span className="example-said muted">{example.said}</span>
				<span className="history-entry-meta muted">Loudio should write · {toneName(example.tone)}</span>
				{editing ?
					<ExampleEditor written={example.written} onSave={onApprove} onCancel={onCancel} />
				:	<span className="example-written">{example.written}</span>}
			</span>
			{editing ? null : (
				<>
					{example.approved ? null : (
						<button
							type="button"
							className="icon-btn"
							aria-label={`Approve “${example.written}”`}
							onClick={() => void onApprove(example.written)}>
							<Check size={15} />
						</button>
					)}
					<button
						type="button"
						className="icon-btn"
						aria-label={`Edit “${example.written}”`}
						disabled={otherOpen}
						onClick={onEdit}>
						<Pencil size={15} />
					</button>
					<button
						type="button"
						className="icon-btn"
						aria-label={`Delete “${example.written}”`}
						onClick={onDelete}>
						<Trash2 size={15} />
					</button>
				</>
			)}
		</li>
	);
}

function ExampleEditor({
	written,
	onSave,
	onCancel,
}: {
	written: string;
	onSave: (written: string) => Promise<void>;
	onCancel: () => void;
}) {
	const [text, setText] = useState<string>(written);
	return (
		<form
			className="example-editor"
			onSubmit={(event) => {
				event.preventDefault();
				void onSave(text);
			}}>
			<textarea
				className="textarea field"
				aria-label="Loudio should write"
				rows={4}
				autoFocus
				value={text}
				onChange={(event) => setText(event.target.value)}
			/>
			<span className="history-confirm">
				<button type="submit" className="btn btn-primary" disabled={!text.trim()}>
					Approve
				</button>
				<button type="button" className="btn btn-ghost" onClick={onCancel}>
					Cancel
				</button>
			</span>
		</form>
	);
}
