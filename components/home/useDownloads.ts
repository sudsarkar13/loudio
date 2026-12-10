"use client";

import { useEffect, useState } from "react";

import { getModelDownloads } from "@/lib/tauri";
import type { ModelDownload } from "@/lib/tauri/types";

/** Downloads can be paused everywhere but on a Mac. */
export function canPauseDownloads(): boolean {
	return !/mac/i.test(navigator.userAgent);
}

/** Model downloads running or stopped partway, looked up once a second.
 *  Always empty on a Mac. */
export function useDownloads(): ModelDownload[] {
	const [downloads, setDownloads] = useState<ModelDownload[]>([]);

	useEffect(() => {
		if (!canPauseDownloads()) return;
		let disposed = false;
		const look = () =>
			void getModelDownloads()
				.then((list) => {
					if (!disposed) setDownloads(list);
				})
				.catch(() => {});
		look();
		const timer = window.setInterval(look, 1000);
		return () => {
			disposed = true;
			window.clearInterval(timer);
		};
	}, []);

	return downloads;
}
