"use client";

import { useEffect, useState } from "react";

import { useAdminMode } from "@/components/home/useAdminMode";
import { isLinuxDesktop } from "@/lib/tauri";

const SKIPPED_KEY = "loudio:admin-mode-skipped";

/** Offers Admin mode once, at the first start. Later it is a switch in Settings, under Safety. */
export function AdminModeCard() {
	const { mode, isBusy, problem, turn } = useAdminMode();
	const [isSkipped, setIsSkipped] = useState<boolean>(
		() => typeof window === "undefined" || window.localStorage.getItem(SKIPPED_KEY) === "true",
	);
	// Once it was on, the switch in Settings is known.
	useEffect(() => {
		if (mode?.isOn) window.localStorage.setItem(SKIPPED_KEY, "true");
	}, [mode]);
	if (isSkipped || !mode || mode.whyNot || ((mode.isOn || mode.needsRenewal) && !problem)) return null;
	return (
		<section className="hero-card">
			<h2>Give your password only once</h2>
			<p>
				Cleaning {isLinuxDesktop() ? "old logs, install files, Snap versions and packages" : "old system logs and shared caches"}{" "}
				needs an administrator. With Admin mode your system asks for your password now, and not for each cleanup. Loudio never sees it, and can do only these cleanups, when you ask for them. You
				can turn it on or off later in Settings, under Safety.
			</p>
			{problem ? <p className="setting-problem">{problem}</p> : null}
			<div className="btn-row">
				<button
					type="button"
					className="btn btn-primary"
					disabled={isBusy}
					onClick={() => {
						window.localStorage.setItem(SKIPPED_KEY, "true");
						setIsSkipped(true);
					}}>
					Skip
				</button>
				<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void turn(true)}>
					{isBusy ? "Waiting for your password…" : "Turn on"}
				</button>
			</div>
		</section>
	);
}
