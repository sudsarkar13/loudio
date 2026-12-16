"use client";

import { useEffect, useState } from "react";

import { ProgressLine } from "@/components/home/RewriteEngine";
import { plainName, type LocalModel } from "@/components/work/useModel";
import { getRewriteStatus, installModel, installRewriteEngine, listenRewriteProgress } from "@/lib/tauri";
import type { RewriteProgress } from "@/lib/tauri/types";

const STARTING: RewriteProgress = { part: "model", message: "Starting…", percent: null, done: false, error: false };

/** How far it is, also for someone who leaves the page and comes back. */
let latest: RewriteProgress | null = null;

interface GetModelProps {
	model: LocalModel;
	onOpenModels: () => void;
}

/** Shown while there is no model to chat with: gets the one suggested for this
 *  computer, and what runs it, with one click. */
export function GetModel({ model, onOpenModels }: GetModelProps) {
	const { suggested, refresh } = model;
	const [progress, setShown] = useState<RewriteProgress | null>(latest);
	const setProgress = (next: RewriteProgress | null): void => {
		latest = next;
		setShown(next);
	};

	useEffect(() => {
		let disposed = false;
		let stop: (() => void) | null = null;
		void listenRewriteProgress((event) => {
			// The model follows what runs it, so only its end is the end.
			if (event.done && !event.error && event.part === "engine") return;
			latest = event.done && !event.error ? null : event;
			setShown(latest);
			if (event.done) refresh();
		}).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, [refresh]);

	const get = async (id: string): Promise<void> => {
		setProgress(STARTING);
		try {
			const status = await getRewriteStatus();
			if (status && !status.engineReady && status.canInstallEngine) await installRewriteEngine();
			await installModel(id);
			setProgress(null);
		} catch (failure) {
			const message = String(failure);
			setProgress({ ...STARTING, message, done: true, error: !message.includes("Paused.") });
		}
		refresh();
	};

	const here = model.installed.find((one) => one.recommended) ?? model.installed[0];
	const isRunning = progress !== null && !progress.done;
	if (isRunning) {
		return (
			<div className="app-status get-model">
				<p>Getting the model for Chat and Code. You can go on using Loudio meanwhile.</p>
				<ProgressLine progress={progress} />
			</div>
		);
	}
	return (
		<div className="app-status get-model">
			<p>Chat and Code need a model. It runs on this computer, and is free.</p>
			<div className="btn-row">
				{here ?
					<button type="button" className="btn btn-primary" onClick={() => void model.choose(here.id)}>
						Use {plainName(here)}
					</button>
				: suggested ?
					<button type="button" className="btn btn-primary" onClick={() => void get(suggested.id)}>
						{progress ? "Go on" : `Download ${suggested.name}`}
						{suggested.bytes ? ` (${(suggested.bytes / 1e9).toFixed(1)} GB)` : ""}
					</button>
				:	null}
				<button type="button" className="btn btn-ghost" onClick={onOpenModels}>
					Choose another
				</button>
			</div>
			<ProgressLine progress={progress} />
		</div>
	);
}
