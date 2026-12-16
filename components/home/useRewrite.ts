"use client";

import { useCallback, useEffect, useState } from "react";

import {
	downloadRewriteModel,
	getRewriteStatus,
	installRewriteEngine,
	listenRewriteProgress,
} from "@/lib/tauri";
import type { RewriteProgress, RewriteStatus } from "@/lib/tauri/types";

export interface UseRewriteResult {
	status: RewriteStatus | null;
	/** Clearer and Shorter can be chosen. */
	isReady: boolean;
	engineProgress: RewriteProgress | null;
	modelProgress: RewriteProgress | null;
	isInstalling: boolean;
	isDownloading: boolean;
	installEngine: () => Promise<void>;
	downloadModel: () => Promise<void>;
	refresh: () => Promise<void>;
}

/** The rewrite model behind Clearer and Shorter: what is missing, and getting it. */
export function useRewrite(): UseRewriteResult {
	const [status, setStatus] = useState<RewriteStatus | null>(null);
	const [engineProgress, setEngineProgress] = useState<RewriteProgress | null>(null);
	const [modelProgress, setModelProgress] = useState<RewriteProgress | null>(null);
	const [isInstalling, setIsInstalling] = useState<boolean>(false);
	const [isDownloading, setIsDownloading] = useState<boolean>(false);

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setStatus(await getRewriteStatus());
		} catch {
			setStatus(null);
		}
	}, []);

	useEffect(() => {
		void refresh();
		let disposed = false;
		let unlisten: (() => void) | null = null;
		void listenRewriteProgress((progress) => {
			if (progress.part === "engine") setEngineProgress(progress);
			else setModelProgress(progress);
		}).then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		});
		return () => {
			disposed = true;
			unlisten?.();
		};
	}, [refresh]);

	const installEngine = useCallback(async (): Promise<void> => {
		setIsInstalling(true);
		setEngineProgress({
			part: "engine",
			message: "Starting…",
			percent: null,
			done: false,
			error: false,
		});
		try {
			await installRewriteEngine();
		} catch {
			// The error arrives as the last progress event, in words.
		} finally {
			setIsInstalling(false);
			await refresh();
		}
	}, [refresh]);

	const downloadModel = useCallback(async (): Promise<void> => {
		setIsDownloading(true);
		setModelProgress({
			part: "model",
			message: "Starting…",
			percent: null,
			done: false,
			error: false,
		});
		try {
			await downloadRewriteModel();
		} catch (failure) {
			// What went wrong may have been the engine, which comes first.
			const message = String(failure);
			setModelProgress({
				part: "model",
				message,
				percent: null,
				done: true,
				error: !message.includes("Paused."),
			});
		} finally {
			setIsDownloading(false);
			await refresh();
		}
	}, [refresh]);

	return {
		status,
		isReady: Boolean(status?.engineReady && status.modelReady),
		engineProgress,
		modelProgress,
		isInstalling,
		isDownloading,
		installEngine,
		downloadModel,
		refresh,
	};
}
