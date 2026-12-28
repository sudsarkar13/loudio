"use client";

import { useEffect } from "react";

import { logDiagnostic } from "@/lib/diagnostics";
import { asBase64 } from "@/lib/pictures";
import { keepHindsightShot, listenHindsightFailed } from "@/lib/tauri";
import { takeWindowShot } from "@/lib/window-shot";

/** So that the window shows the failure first. */
const AFTER_MS = 400;

/** Takes a picture of Loudio when something in it fails, if its window is open. */
export function useWindowShots(): void {
	useEffect(() => {
		let isBusy = false;
		const take = async (id: string): Promise<void> => {
			if (isBusy || document.visibilityState !== "visible") return;
			isBusy = true;
			try {
				await new Promise((done) => window.setTimeout(done, AFTER_MS));
				await keepHindsightShot(id, asBase64(await takeWindowShot()));
			} catch (failure) {
				// Not a failure of its own: that would ask for a picture again.
				logDiagnostic("info", "hindsight", "No picture of the window", { reason: String(failure) });
			} finally {
				isBusy = false;
			}
		};
		const stop = listenHindsightFailed((id) => void take(id));
		return () => {
			void stop.then((unlisten) => unlisten());
		};
	}, []);
}
