"use client";

import { useEffect, useState } from "react";
import { ShieldCheck } from "lucide-react";

import { AdminModeSettings } from "@/components/home/AdminModeSettings";
import { SettingGroup, SettingRow, Switch } from "@/components/home/parts";
import { hasFullAccess, showFullAccess } from "@/lib/tauri";
import type { AppSettings } from "@/lib/types";

type Ability = "mayLook" | "mayClean" | "mayClose" | "mayAdmin";

const ABILITIES: Array<{ key: Ability; title: string; hint: string }> = [
	{
		key: "mayLook",
		title: "Look at this computer",
		hint: "Disk, memory, battery, running programs and the system. It only looks, and changes nothing.",
	},
	{
		key: "mayClean",
		title: "Clean caches, build folders, the Bin and Loudio's own files",
		hint: "Only what is on Loudio's own list. A card shows it first, and nothing goes before you say yes.",
	},
	{
		key: "mayClose",
		title: "Close programs",
		hint: "Asks a program to close, as when you close its window. Force quit is a card of its own.",
	},
	{
		key: "mayAdmin",
		title: "Admin cleanups",
		hint: "Downloaded install files, old logs and crash reports, old Snap versions and packages nothing needs on Ubuntu; old logs, crash reports and shared caches on a Mac. Your system asks for your password in its own window, unless Admin mode is on.",
	},
];

const ASKS_FIRST = "Cleaning and closing ask you first, every time, in every mode.";

/** With the switch on, in place of `ASKS_FIRST`. */
const STILL_ASKS = [
	"What could be lost for good still asks you first: emptying the Bin, deleting recordings or models, removing packages, and Force quit.",
	"A program that can't offer to save your work is closed only after you say yes. On Ubuntu that is every program.",
	"Loudio cleans or closes only what your own message asks for, never what a file or a website says.",
];

const ALWAYS = [
	"Loudio never sees, asks for or keeps your password.",
	"As administrator, Loudio only does the admin cleanups on its own list, in Admin mode too. It runs no other command, and never touches accounts, passwords, the firewall, encryption, disks or start-up files.",
	"Your Documents, Downloads, Desktop and other files of your own are never cleaned. A project's build folder is the one exception: its next build makes it again, and it goes only when you ask for it. One that git keeps a file in is left.",
	"Sign-ins, saved passwords, history and bookmarks in your browsers stay.",
	"A cache used in the last 10 minutes, or by a program that is open, is left alone.",
	"What a card shows is checked again when you press the button. If it changed, it is left as it was.",
];

/** Whether a Mac lets Loudio read every folder, read again when the person comes back from System Settings. */
function useFullAccess(): boolean | null {
	const [access, setAccess] = useState<boolean | null>(null);
	useEffect(() => {
		const refresh = () => {
			hasFullAccess()
				.then(setAccess)
				.catch(() => setAccess(null));
		};
		refresh();
		window.addEventListener("focus", refresh);
		return () => window.removeEventListener("focus", refresh);
	}, []);
	return access;
}

/** What Loudio may do on this computer, and what it never does. */
export function SafetySettings({ settings, onChange }: { settings: AppSettings; onChange: (change: Partial<AppSettings>) => void }) {
	const looksAfter = settings.lookAfter ?? false;
	const fullAccess = useFullAccess();
	const always = [...(looksAfter ? STILL_ASKS : [ASKS_FIRST]), ...ALWAYS];
	return (
		<>
			<SettingGroup title="This computer">
				<SettingRow
					title="Look after this computer"
					hint="In Chat and Code, in every mode. When you ask, Loudio looks at the disk, memory, drivers and the rest, clears what comes back by itself and closes programs, without asking again. Your system may still ask for its password.">
					<Switch
						label="Look after this computer"
						checked={looksAfter}
						onChange={(lookAfter) => onChange({ lookAfter })}
					/>
				</SettingRow>
				<AdminModeSettings />
				{looksAfter && fullAccess !== null ?
					<SettingRow
						title="Full Disk Access"
						hint={
							fullAccess ?
								"Allowed: macOS does not ask about each folder."
							:	"Without it macOS asks about folders one by one, and Loudio leaves some out. Switch Loudio on in the list that opens, then open Loudio again."
						}>
						{fullAccess ? null : (
							<button type="button" className="btn btn-ghost" onClick={() => void showFullAccess()}>
								Open System Settings
							</button>
						)}
					</SettingRow>
				:	null}
			</SettingGroup>
			{looksAfter ? null : (
				<SettingGroup title="What Chat may do when it asks">
					{ABILITIES.map(({ key, title, hint }) => {
						// Admin cleanups are part of cleaning.
						const isOff = key === "mayAdmin" && settings.mayClean === false;
						return (
							<SettingRow key={key} title={title} hint={hint}>
								<Switch
									label={title}
									checked={!isOff && (settings[key] ?? true)}
									disabled={isOff}
									onChange={(on) => onChange({ [key]: on })}
								/>
							</SettingRow>
						);
					})}
				</SettingGroup>
			)}
			<SettingGroup title="Always so">
				<ul className="always-list">
					{always.map((rule) => (
						<li key={rule}>
							<ShieldCheck size={15} aria-hidden="true" />
							{rule}
						</li>
					))}
				</ul>
			</SettingGroup>
		</>
	);
}
