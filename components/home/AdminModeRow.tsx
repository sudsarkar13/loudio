"use client";

import { useEffect, useState } from "react";

import { SettingRow, Switch } from "@/components/home/parts";
import { getAdminMode, showAdminLog, turnAdminMode } from "@/lib/tauri";
import type { AdminMode } from "@/lib/tauri/types";

/** Read from the system, not the settings file, so it is right when it was changed elsewhere. */
export function AdminModeRow() {
	const [mode, setMode] = useState<AdminMode | null>(null);
	const [isChanging, setIsChanging] = useState<boolean>(false);
	const [problem, setProblem] = useState<string>("");

	const refresh = () =>
		getAdminMode()
			.then(setMode)
			.catch(() => setMode(null));

	useEffect(() => {
		void refresh();
	}, []);

	const change = async (on: boolean) => {
		setProblem("");
		setIsChanging(true);
		await turnAdminMode(on).catch((failure) => setProblem(String(failure)));
		await refresh();
		setIsChanging(false);
	};

	const showLog = () => void showAdminLog().catch((failure) => setProblem(String(failure)));

	return (
		<SettingRow
			title="Admin mode"
			hint={
				<>
					Your system asks for your password once, now, and then no more for the admin cleanups on Loudio&apos;s list:
					downloaded install files, old logs and crash reports, old Snap versions and packages nothing needs. Loudio
					does not keep the password. Off, your system asks each time.
					{mode?.whyNot ? ` ${mode.whyNot}` : null}
					{problem ? <span role="alert"> {problem}</span> : null}
				</>
			}>
			{mode?.hasLog ?
				<button type="button" className="btn btn-ghost" onClick={showLog}>
					What it did
				</button>
			:	null}
			<Switch
				label="Admin mode"
				checked={mode?.isOn ?? false}
				disabled={isChanging || mode === null || mode.whyNot !== null}
				onChange={(on) => void change(on)}
			/>
		</SettingRow>
	);
}
