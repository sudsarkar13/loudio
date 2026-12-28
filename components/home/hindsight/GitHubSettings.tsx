"use client";

import { useCallback, useEffect, useState } from "react";

import { GitHubWay } from "@/components/home/hindsight/GitHubWay";
import { SettingGroup } from "@/components/home/parts";
import { getHindsightGitHub } from "@/lib/tauri";
import type { HindsightGitHub } from "@/lib/tauri/types";

/** How Hindsight's issues reach GitHub, in Settings, Privacy. */
export function GitHubSettings() {
	const [github, setGitHub] = useState<HindsightGitHub | null>(null);
	const read = useCallback(async () => setGitHub(await getHindsightGitHub()), []);
	useEffect(() => {
		// Not on a phone, where there is no Hindsight.
		read().catch(() => undefined);
	}, [read]);
	if (!github) return null;
	return (
		<SettingGroup
			title="Issues on GitHub"
			info="Hindsight prepares issues about Loudio itself. Only those you approve are posted, and anyone can read them. The sign-in is kept in this computer's own store for passwords. You can also end it on GitHub, under Settings, Applications.">
			<GitHubWay github={github} onChange={read} />
		</SettingGroup>
	);
}
