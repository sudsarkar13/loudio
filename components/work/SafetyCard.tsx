"use client";

import { useState } from "react";

const SEEN_KEY = "loudio:safety-seen";

/** Says once, before the first chat, what Chat may do on this computer. */
export function SafetyCard({ onOpenSafety }: { onOpenSafety: () => void }) {
	const [isSeen, setIsSeen] = useState<boolean>(
		() => typeof window === "undefined" || window.localStorage.getItem(SEEN_KEY) === "true",
	);
	if (isSeen) return null;
	return (
		<section className="app-status get-model safety-card" aria-label="What Chat may do">
			<p>
				Chat can help look after this computer. It looks at it by itself, and asks you before it cleans, closes or
				changes anything on it. In Settings, under Safety, you can let it do that without asking each time.
			</p>
			<div className="btn-row">
				<button
					type="button"
					className="btn btn-primary"
					onClick={() => {
						window.localStorage.setItem(SEEN_KEY, "true");
						setIsSeen(true);
					}}>
					Got it
				</button>
				<button type="button" className="btn btn-ghost" onClick={onOpenSafety}>
					See what it may do
				</button>
			</div>
		</section>
	);
}
