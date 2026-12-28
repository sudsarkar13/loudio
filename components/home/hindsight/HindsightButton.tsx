"use client";

import { useEffect, useState } from "react";
import { Telescope } from "lucide-react";

import { isAndroidRuntime, isTauriRuntime } from "@/lib/tauri";

/** Opens Hindsight, and goes back when it is open: in the sidebar's corner,
 *  above Settings. Only in the app on a computer. */
export function HindsightButton({ isOpen, onToggle }: { isOpen: boolean; onToggle: () => void }) {
	// After the first drawing, which has to be the one in the built page.
	const [isShown, setIsShown] = useState<boolean>(false);
	useEffect(() => setIsShown(isTauriRuntime() && !isAndroidRuntime()), []);
	if (!isShown) return null;
	return (
		<div className="side-corner">
			<button
				type="button"
				className="round-btn"
				aria-label="Hindsight"
				aria-pressed={isOpen}
				data-tip="Hindsight"
				onClick={onToggle}>
				<Telescope size={17} aria-hidden="true" />
			</button>
		</div>
	);
}
