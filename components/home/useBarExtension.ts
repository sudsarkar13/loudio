"use client";

import { useCallback, useEffect, useState } from "react";

import { getBarExtensionStatus, installBarExtension, isLinuxDesktop } from "@/lib/tauri";
import type { BarExtensionStatus } from "@/lib/tauri/types";

/**
 * Linux: whether the GNOME extension that draws the Bar is installed and
 * showing it. Nothing else draws it there, since GNOME lets no app keep a
 * window above the others. Null where this does not apply.
 */
export function useBarExtension() {
	const [status, setStatus] = useState<BarExtensionStatus | null>(null);
	const [error, setError] = useState<string | null>(null);

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setStatus(await getBarExtensionStatus());
		} catch {
			setStatus(null);
		}
	}, []);

	useEffect(() => {
		if (!isLinuxDesktop()) return;
		void refresh();
		// It attaches by itself after the next login, with this page open or not.
		const timer = window.setInterval(() => void refresh(), 3000);
		return () => window.clearInterval(timer);
	}, [refresh]);

	const install = useCallback((): void => {
		setError(null);
		void installBarExtension()
			.then(setStatus)
			.catch((cause: unknown) => setError(String(cause)));
	}, []);

	return { status, error, install };
}
