"use client";

import { useEffect, useRef, useState } from "react";
import {
	ArrowLeft,
	ArrowRight,
	Ellipsis,
	Eraser,
	ExternalLink,
	Globe,
	Monitor,
	PencilLine,
	PowerOff,
	RotateCw,
	Smartphone,
	X,
	ZoomIn,
	ZoomOut,
} from "lucide-react";

import { useIsCovered } from "@/components/home/useCover";
import { MenuButton } from "@/components/work/Menu";
import { ServersMenu } from "@/components/work/ServersMenu";
import {
	closeBrowser,
	getBrowserState,
	listenBrowserState,
	openInBrowser,
	openPageOutside,
	placeBrowser,
	showPageTools,
	stepBrowser,
	takePageNotes,
	zoomBrowser,
} from "@/lib/tauri";
import type { BrowserState } from "@/lib/tauri/types";

const PHONE_WIDTH = 390;
const TOOLS_KEY = "loudio:page-tools";
const NOTES_EVERY_MS = 700;

const NONE: BrowserState = { isOpen: false, url: "", title: "", isLoading: false, notice: "" };

/**
 * The browser beside a chat. The page itself is drawn by the system over the
 * empty place here, so that a website is never inside Loudio's own page.
 */
export function BrowserPane({
	project,
	onNotes,
}: {
	/** Its servers can be started here. */
	project: string | null;
	/** What the person wrote and drew on a page, in words. */
	onNotes: (text: string) => void;
}) {
	const [state, setState] = useState<BrowserState>(NONE);
	// What is typed, until it is sent; the page's address otherwise.
	const [typed, setTyped] = useState<string | null>(null);
	const [problem, setProblem] = useState<string>("");
	const frame = useRef<HTMLDivElement>(null);
	const field = useRef<HTMLInputElement>(null);
	const isCovered = useIsCovered();
	const [isPhone, setIsPhone] = useState<boolean>(false);
	const [zoom, setZoom] = useState<number>(1);
	const [hasTools, setHasTools] = useState<boolean>(
		() => typeof window === "undefined" || window.localStorage.getItem(TOOLS_KEY) !== "false",
	);
	const toldNotes = useRef(onNotes);
	useEffect(() => {
		toldNotes.current = onNotes;
	});
	useEffect(() => void showPageTools(hasTools).catch(() => undefined), [hasTools]);

	useEffect(() => {
		let disposed = false;
		let stop: (() => void) | null = null;
		void getBrowserState().then((now) => {
			if (now && !disposed) setState(now);
		});
		void listenBrowserState(setState).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, []);

	const hasPage = state.isOpen && state.url !== "";
	useEffect(() => {
		const place = frame.current;
		if (!place || !hasPage || isCovered) return;
		let last = "";
		const put = () => {
			const box = place.getBoundingClientRect();
			const { y, height } = box;
			const width = isPhone ? Math.min(PHONE_WIDTH, box.width) : box.width;
			const x = box.x + (box.width - width) / 2;
			const now = [x, y, width, height].map(Math.round).join();
			if (now === last || width < 1 || height < 1) return;
			last = now;
			void placeBrowser({ x, y, width, height }).catch((failure) => setProblem(String(failure)));
		};
		put();
		// The pane also moves without changing its size: when the sidebar slides.
		const resized = new ResizeObserver(put);
		resized.observe(place);
		const moved = window.setInterval(put, 120);
		window.addEventListener("resize", put);
		return () => {
			resized.disconnect();
			window.clearInterval(moved);
			window.removeEventListener("resize", put);
			void placeBrowser(null).catch(() => undefined);
		};
	}, [hasPage, isCovered, isPhone]);

	// The page cannot send the notes: it is asked whether there are any.
	useEffect(() => {
		if (!hasPage || !hasTools) return;
		const timer = window.setInterval(() => {
			void takePageNotes()
				.then((notes) => {
					if (notes) toldNotes.current(notes);
				})
				.catch(() => undefined);
		}, NOTES_EVERY_MS);
		return () => window.clearInterval(timer);
	}, [hasPage, hasTools]);

	const zoomTo = (next: number) => {
		const scale = Math.min(2, Math.max(0.5, Math.round(next * 10) / 10));
		setZoom(scale);
		run(() => zoomBrowser(scale));
	};
	const run = (doing: () => Promise<unknown>) => {
		setProblem("");
		void doing().catch((failure) => setProblem(String(failure)));
	};

	return (
		<div className="browser">
			<form
				className="browser-bar"
				onSubmit={(event) => {
					event.preventDefault();
					const address = (typed ?? state.url).trim();
					if (!address) return;
					setTyped(null);
					field.current?.blur();
					run(() => openInBrowser(address));
				}}>
				<button
					type="button"
					className="work-icon"
					data-tip="Back"
					aria-label="Back in the browser"
					disabled={!hasPage}
					onClick={() => run(() => stepBrowser("back"))}>
					<ArrowLeft size={15} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip="Forward"
					aria-label="Forward in the browser"
					disabled={!hasPage}
					onClick={() => run(() => stepBrowser("forward"))}>
					<ArrowRight size={15} aria-hidden="true" />
				</button>
				<button
					type="button"
					className="work-icon"
					data-tip={state.isLoading ? "Stop" : "Load again"}
					aria-label={state.isLoading ? "Stop loading" : "Load again"}
					disabled={!hasPage}
					onClick={() => run(() => stepBrowser(state.isLoading ? "stop" : "reload"))}>
					{state.isLoading ?
						<X size={15} aria-hidden="true" />
					:	<RotateCw size={15} aria-hidden="true" />}
				</button>
				<input
					ref={field}
					className="browser-address"
					aria-label="Address"
					placeholder="Address, or words to search for"
					spellCheck={false}
					value={typed ?? state.url}
					onChange={(event) => setTyped(event.target.value)}
					// A press would put the cursor in the middle of the old address.
					onMouseDown={(event) => {
						if (document.activeElement === event.currentTarget) return;
						event.preventDefault();
						event.currentTarget.focus();
					}}
					onFocus={(event) => event.target.select()}
					onBlur={() => setTyped(null)}
				/>
				{project ?
					<ServersMenu project={project} onProblem={setProblem} onOpen={(url) => run(() => openInBrowser(url))} />
				:	null}
				<button
					type="button"
					className="work-icon"
					data-tip={isPhone ? "Full width" : "Phone width"}
					aria-label={isPhone ? "Full width" : "Phone width"}
					aria-pressed={isPhone}
					onClick={() => setIsPhone(!isPhone)}>
					{isPhone ?
						<Monitor size={15} aria-hidden="true" />
					:	<Smartphone size={15} aria-hidden="true" />}
				</button>
				<MenuButton
					label="More for the browser"
					items={[
						{
							label: hasTools ? "Hide the drawing tools" : "Show the drawing tools",
							hint: "Point at things, draw and write on a page",
							icon: PencilLine,
							onPick: () => {
								window.localStorage.setItem(TOOLS_KEY, hasTools ? "false" : "true");
								setHasTools(!hasTools);
							},
						},
						{ label: "Larger", hint: `Now ${Math.round(zoom * 100)}%`, icon: ZoomIn, onPick: () => zoomTo(zoom + 0.1) },
						{ label: "Smaller", icon: ZoomOut, onPick: () => zoomTo(zoom - 0.1) },
						"line",
						{ label: "Open in your own browser", icon: ExternalLink, onPick: () => run(openPageOutside) },
						"line",
						{
							label: "Sign out everywhere and clear",
							hint: "Deletes this browser's cookies and cache",
							icon: Eraser,
							onPick: () => run(() => closeBrowser(true)),
						},
						{ label: "Close the browser", hint: "Frees its memory", icon: PowerOff, onPick: () => run(() => closeBrowser(false)) },
					]}>
					<Ellipsis size={15} aria-hidden="true" />
				</MenuButton>
			</form>
			{problem || state.notice ?
				<p className={problem ? "app-status app-status-error" : "app-status"} role="status">
					{problem || state.notice}
				</p>
			:	null}
			<div ref={frame} className="browser-place">
				{hasPage ?
					null
				:	<div className="browser-empty">
						<Globe size={26} aria-hidden="true" />
						<p>Type an address above, or turn on Browser under the message box and say what to find or book.</p>
						<p className="muted">
							Loudio asks before each new site and before anything is sent. You sign in, type codes and pay yourself. What you
							do here stays apart from your own browser.
						</p>
					</div>
				}
			</div>
		</div>
	);
}
