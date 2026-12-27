"use client";

import { ShieldCheck } from "lucide-react";

import { SettingGroup, SettingRow, Switch } from "@/components/home/parts";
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
		hint: "Downloaded install files, old logs and crash reports, old Snap versions and packages nothing needs. On Ubuntu for now. Your system asks for your password in its own window.",
	},
];

const ALWAYS = [
	"Cleaning and closing ask you first, every time, in every mode.",
	"Loudio never sees, asks for or keeps your password.",
	"Your Documents, Downloads, Desktop and other files of your own are never cleaned. A project's build folder is the one exception: its next build makes it again, and each has a card of its own.",
	"Sign-ins, saved passwords, history and bookmarks in your browsers stay.",
	"A cache used in the last 10 minutes, or by a program that is open, is left alone.",
	"What a card shows is checked again when you press the button. If it changed, it is left as it was.",
];

/** What Chat may do on this computer, and what it never does. */
export function SafetySettings({ settings, onChange }: { settings: AppSettings; onChange: (change: Partial<AppSettings>) => void }) {
	return (
		<>
			<SettingGroup title="What Chat may do on this computer">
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
			<SettingGroup title="Always so">
				<ul className="always-list">
					{ALWAYS.map((rule) => (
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
