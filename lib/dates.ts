const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/** "Just now", "5 min ago", "2 h ago", and the date from a day on. */
export function ago(ms: number): string {
	const passed = Date.now() - ms;
	if (passed < MINUTE) return "Just now";
	if (passed < HOUR) return `${Math.floor(passed / MINUTE)} min ago`;
	if (passed < 24 * HOUR) return `${Math.floor(passed / HOUR)} h ago`;
	return new Date(ms).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

/** "8 s", "3 min 44 s". */
export function lasted(ms: number): string {
	const seconds = Math.max(0, Math.floor(ms / 1000));
	return seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
}
