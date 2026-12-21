"use client";

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
	ArrowUp,
	Globe,
	AtSign,
	Boxes,
	ChevronDown,
	Eraser,
	FileText,
	FoldVertical,
	Folder,
	Gauge,
	ListChecks,
	Mic,
	Plus,
	ShieldCheck,
	Square,
	Upload,
	X,
} from "lucide-react";

import { MenuButton, MenuList, type MenuItem } from "@/components/work/Menu";
import { MODES, modeLabel } from "@/components/work/places";
import { plainName, THINKING, type LocalModel } from "@/components/work/useModel";
import { toggleDictation } from "@/lib/tauri";
import type { WorkArea, WorkMode } from "@/lib/tauri/types";

export interface ComposerProps {
	area: WorkArea;
	projectName: string | null;
	/** Files that can be mentioned. */
	paths: string[];
	mode: WorkMode;
	onMode: (mode: WorkMode) => void;
	/** It may use the browser. */
	hasBrowser: boolean;
	onBrowser: (on: boolean) => void;
	model: LocalModel;
	onOpenModels: () => void;
	canDictate: boolean;
	isWorking: boolean;
	/** Percent of the chat's room used; null before the first answer. */
	used: number | null;
	onOpenContext: () => void;
	onShorten: () => void;
	onNew: () => void;
	onAddFiles: () => void;
	/** Whether it was taken; if not, the text stays to send again. */
	onSend: (text: string, files: string[]) => Promise<boolean>;
	onStop: () => void;
	placeholder: string;
	/** Puts a text in the box, once for each new `at`; or after what is there. */
	seed?: { text: string; at: number; isAdded?: boolean };
	/** To choose the project, before the first message. */
	projects?: Array<MenuItem | "line">;
}

const MOST_SHOWN = 8;

export function Composer(props: ComposerProps) {
	const { area, paths, mode, onMode, model, isWorking, used, onSend, seed } = props;
	// Only a model that can think is given a level.
	const thinking = model.current?.facts.thinks ? THINKING.find((one) => one.id === model.thinking) : undefined;
	const [text, setText] = useState<string>("");
	const [files, setFiles] = useState<string[]>([]);
	const [isSending, setIsSending] = useState<boolean>(false);
	const [box, setBox] = useState<HTMLElement | null>(null);
	const field = useRef<HTMLTextAreaElement>(null);

	useLayoutEffect(() => {
		const element = field.current;
		if (!element) return;
		element.style.height = "auto";
		element.style.height = `${Math.min(element.scrollHeight, 200)}px`;
	}, [text]);

	useEffect(() => {
		if (!seed) return;
		setText((now) => (seed.isAdded && now.trim() ? `${now.trimEnd()}\n\n${seed.text}` : seed.text));
		field.current?.focus();
	}, [seed]);

	const add = (path: string) => setFiles((now) => (now.includes(path) ? now : [...now, path]));

	const commands: Array<MenuItem & { name: string }> = [
		{ name: "/plan", label: "/plan", hint: "Look and propose, change nothing", icon: ListChecks, onPick: () => onMode("plan") },
		{ name: "/compact", label: "/compact", hint: "Shorten older messages now", icon: FoldVertical, onPick: props.onShorten },
		{ name: "/context", label: "/context", hint: "See how full this chat is", icon: Gauge, onPick: props.onOpenContext },
		{ name: "/new", label: "/new", hint: "Start fresh", icon: Eraser, onPick: props.onNew },
	];

	// "/" at the start offers commands, "@" anywhere offers files.
	const command = /^\/(\w*)$/.exec(text);
	const mention = /(?:^|\s)@([^\s@]*)$/.exec(text);
	const offers: MenuItem[] =
		command ?
			commands
				.filter((one) => one.name.startsWith(`/${command[1].toLowerCase()}`))
				.map((one) => ({
					...one,
					onPick: () => {
						setText("");
						one.onPick();
						field.current?.focus();
					},
				}))
		: mention ?
			paths
				.filter((path) => path.toLowerCase().includes(mention[1].toLowerCase()))
				.slice(0, MOST_SHOWN)
				.map((path) => ({
					label: path,
					icon: FileText,
					onPick: () => {
						setText((now) => now.replace(/@([^\s@]*)$/, ""));
						add(path);
						field.current?.focus();
					},
				}))
		:	[];
	const [hidden, setHidden] = useState<string>("");
	const hideOffers = useCallback(() => setHidden(field.current?.value ?? ""), []);
	const isOffering = offers.length > 0 && hidden !== text;

	const send = async () => {
		const said = text.trim();
		if (!said || isSending || isWorking) return;
		setIsSending(true);
		const taken = await onSend(said, files);
		setIsSending(false);
		if (taken) {
			setText("");
			setFiles([]);
		}
		field.current?.focus();
	};

	return (
		<div className="composer">
			<div className="composer-box" ref={setBox}>
				{files.length > 0 ?
					<div className="composer-files">
						{files.map((path) => (
							<span key={path} className="work-tag">
								<FileText size={12} aria-hidden="true" />
								{path}
								<button
									type="button"
									aria-label={`Leave out ${path}`}
									onClick={() => setFiles((now) => now.filter((one) => one !== path))}>
									<X size={12} aria-hidden="true" />
								</button>
							</span>
						))}
					</div>
				:	null}
				<textarea
					ref={field}
					rows={1}
					aria-label="Message"
					placeholder={props.placeholder}
					value={text}
					onChange={(event) => setText(event.target.value)}
					onKeyDown={(event) => {
						if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
						event.preventDefault();
						if (isOffering) offers[0].onPick();
						else void send();
					}}
				/>
				{isOffering && box ?
					<MenuList anchor={box} items={offers} onClose={hideOffers} keepFocus />
				:	null}
				<div className="composer-row">
					<MenuButton
						label="Add"
						tip="Add"
						items={[
							{
								label: "Mention a file",
								hint: paths.length > 0 ? "Or type @" : "There are no files yet",
								icon: AtSign,
								onPick: () => {
									setText((now) => (now && !now.endsWith(" ") ? `${now} @` : `${now}@`));
									field.current?.focus();
								},
							},
							{ label: "Add files from this computer", icon: Upload, onPick: props.onAddFiles },
							"line",
							...commands,
						]}>
						<Plus size={17} aria-hidden="true" />
					</MenuButton>
					<span className="work-space" />
					{props.canDictate ?
						<button
							type="button"
							className="work-icon"
							data-tip="Speak"
							aria-label="Speak"
							onClick={() => {
								field.current?.focus();
								void toggleDictation().catch(() => undefined);
							}}>
							<Mic size={16} aria-hidden="true" />
						</button>
					:	null}
					{isWorking ?
						<button type="button" className="send-btn send-btn-stop" aria-label="Stop" onClick={props.onStop}>
							<Square size={13} aria-hidden="true" />
						</button>
					:	<button type="button" className="send-btn" aria-label="Send" disabled={isSending} onClick={() => void send()}>
							<ArrowUp size={17} aria-hidden="true" />
						</button>
					}
				</div>
			</div>
			<div className="composer-under">
				{props.projects ?
					<MenuButton label="Project" className="work-chip" items={props.projects}>
						<Folder size={14} aria-hidden="true" />
						{props.projectName ?? "No project"}
						<ChevronDown size={13} aria-hidden="true" />
					</MenuButton>
				: props.projectName ?
					<span className="work-chip">
						<Folder size={14} aria-hidden="true" />
						{props.projectName}
					</span>
				:	null}
				<MenuButton
					label={`How much Loudio does by itself: ${modeLabel(mode)}`}
					className="work-chip"
					items={MODES.filter((one) => area === "code" || one.id !== "alone").map((one) => ({
						label: area === "chat" && one.id === "changes" ? "Write documents by itself" : one.label,
						hint: area === "chat" && one.id === "changes" ? "Only in this chat's own folder" : one.hint,
						checked: one.id === mode,
						onPick: () => onMode(one.id),
					}))}>
					<ShieldCheck size={14} aria-hidden="true" />
					<span className="chip-text">
						{area === "chat" && mode === "changes" ? "Write documents by itself" : modeLabel(mode)}
					</span>
				</MenuButton>
				{area === "code" ?
				<button
					type="button"
					className={props.hasBrowser ? "work-chip work-chip-on" : "work-chip"}
					aria-pressed={props.hasBrowser}
					data-tip={props.hasBrowser ? "It may use the browser" : "Let it use the browser"}
					onClick={() => props.onBrowser(!props.hasBrowser)}>
					<Globe size={14} aria-hidden="true" />
					<span className="chip-text">Browser</span>
				</button>
				:	null}
				<span className="work-space" />
				<MenuButton
					label={`Model: ${model.current ? plainName(model.current) : "none"}${thinking ? `, thinking ${thinking.label}` : ""}`}
					className="work-chip"
					items={[
						...model.installed.map((one) => ({
							label: plainName(one),
							checked: one.inUse,
							onPick: () => void model.choose(one.id).catch(() => undefined),
						})),
						...(model.installed.length > 0 ? (["line"] as const) : []),
						...(thinking ?
							[
								...THINKING.map((one) => ({
									label: `Thinking: ${one.label}`,
									hint: one.hint,
									checked: one.id === thinking.id,
									onPick: () => void model.chooseThinking(one.id).catch(() => undefined),
								})),
								"line" as const,
							]
						:	[]),
						{ label: "All models", hint: "Sizes, scores and downloads", icon: Boxes, onPick: props.onOpenModels },
					]}>
					{model.current ? plainName(model.current) : "No model"}
					{thinking ? ` · ${thinking.label}` : null}
					<ChevronDown size={13} aria-hidden="true" />
				</MenuButton>
				{used !== null ?
					<button
						type="button"
						className="work-chip"
						data-tip={`${used}% of this chat's room used`}
						aria-label={`${used}% of this chat's room used`}
						onClick={props.onOpenContext}>
						<span className="room-ring" style={{ ["--used" as string]: `${used}%` }} />
					</button>
				:	null}
			</div>
		</div>
	);
}
