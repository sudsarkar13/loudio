"use client";

import { SettingRow, Switch } from "@/components/home/parts";
import { useAdminMode } from "@/components/home/useAdminMode";
import { isLinuxDesktop, showAdminLog } from "@/lib/tauri";

const AGAIN =
	"This is on but not working: Loudio has changed, or macOS has stopped its helper. To renew it, your Mac asks for your password once more.";

function hint(): string {
	const cleans = isLinuxDesktop() ?
		"downloaded install files, old logs and crash reports, old Snap versions and packages nothing needs"
	:	"old system logs, crash reports and shared caches";
	return `Your system asks for your password once, when you turn this on. Then Loudio cleans ${cleans} without it, when you ask. It can do only these, never a command. Off, your system asks each time.`;
}

/** The switch for Admin mode, and what was done with it. */
export function AdminModeSettings() {
	const { mode, isBusy, problem, turn } = useAdminMode();
	if (mode === null) return null;
	return (
		<>
			<SettingRow
				title="Admin mode"
				hint={problem || (mode.needsRenewal ? AGAIN : mode.whyNot ? `${hint()} ${mode.whyNot}` : hint())}>
				{mode.needsRenewal ?
					<button type="button" className="btn btn-ghost" disabled={isBusy} onClick={() => void turn(true)}>
						Renew
					</button>
				:	null}
				<Switch
					label="Admin mode"
					checked={mode.isOn || mode.needsRenewal}
					disabled={isBusy || mode.whyNot !== null}
					onChange={(on) => void turn(on)}
				/>
			</SettingRow>
			{mode.hasLog ?
				<SettingRow title="What was done as administrator" hint="Each cleanup, and when Admin mode was turned on or off.">
					<button type="button" className="btn btn-ghost" onClick={() => void showAdminLog()}>
						Open the log
					</button>
				</SettingRow>
			:	null}
		</>
	);
}
