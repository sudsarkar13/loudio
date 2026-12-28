import { howOften } from "@/components/home/hindsight/noteText";
import { SettingGroup, SettingRow } from "@/components/home/parts";
import type { HindsightWorking } from "@/lib/tauri/types";

const STATES: Record<HindsightWorking["state"], { label: string; className: string }> = {
	works: { label: "Works", className: "model-fit-good" },
	weak: { label: "Weak", className: "model-fit-slow" },
	broken: { label: "Broken", className: "model-fit-too-big" },
	missing: { label: "Not on this system yet", className: "muted" },
	untried: { label: "Not tried yet", className: "muted" },
};

function counts({ state, worked, failed }: HindsightWorking): string | undefined {
	if (state === "missing" || state === "untried") return undefined;
	const went = worked === 0 ? "Never worked" : `Worked ${howOften(worked)}`;
	return failed === 0 ? went : `${went}, a problem ${howOften(failed)}`;
}

/** Each part of Loudio, and how it does in this version. */
export function WorkingList({ workings, version }: { workings: HindsightWorking[]; version: string }) {
	const parts = [...new Set(workings.map((one) => one.part))];
	const summary = Object.entries(STATES)
		.map(([state, { label }]) => ({ label, count: workings.filter((one) => one.state === state).length }))
		.filter(({ count }) => count > 0)
		.map(({ label, count }) => `${label}: ${count}`)
		.join(" · ");
	return (
		<>
			<p className="page-note">
				Loudio {version} on this computer. {summary}. A new version starts counting anew.
			</p>
			{parts.map((part) => (
				<SettingGroup key={part} title={part === "Loudio" ? "Everything else" : part}>
					{workings
						.filter((one) => one.part === part)
						.map((one) => (
							<SettingRow key={one.name} title={one.name} hint={counts(one)}>
								<span className={`hindsight-state ${STATES[one.state].className}`}>{STATES[one.state].label}</span>
							</SettingRow>
						))}
				</SettingGroup>
			))}
		</>
	);
}
