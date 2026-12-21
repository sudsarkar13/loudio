"use client";

import { useCallback, useEffect, useState } from "react";

import { getModelsInfo, getRewriteStatus, listenModelChosen, useModel as chooseModel } from "@/lib/tauri";
import type { ModelInfo, RewriteStatus } from "@/lib/tauri/types";

/** The model's real name, without the "Instruct" every chat model has. */
export const plainName = (model: ModelInfo): string => model.name.replace(/ Instruct$/, "");

/** The model that chats, and the others on this computer. */
export function useLocalModel() {
	const [models, setModels] = useState<ModelInfo[]>([]);
	const [engine, setEngine] = useState<RewriteStatus | null>(null);
	const refresh = useCallback((): void => {
		void getModelsInfo()
			.then((all) => setModels(all.filter((model) => model.kind === "rewrite")))
			.catch(() => setModels([]));
		void getRewriteStatus()
			.then(setEngine)
			.catch(() => setEngine(null));
	}, []);
	useEffect(() => {
		refresh();
		let stop: (() => void) | null = null;
		let disposed = false;
		void listenModelChosen(refresh).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, [refresh]);

	const installed = models.filter((model) => model.installed);
	return {
		installed,
		current: installed.find((model) => model.inUse) ?? null,
		isLoaded: models.length > 0,
		/** The size of the program that runs the model, where that is missing and
		 *  Loudio can get it. */
		missingEngineBytes: engine && !engine.engineReady ? engine.engineDownloadBytes : null,
		/** For this computer, where none is there yet. */
		suggested: models.find((model) => model.recommended && model.fit !== "no-space") ?? null,
		refresh,
		choose: async (id: string) => {
			await chooseModel(id);
			refresh();
		},
	};
}

export type LocalModel = ReturnType<typeof useLocalModel>;
