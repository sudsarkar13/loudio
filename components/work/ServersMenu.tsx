"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { CirclePlay, CircleStop, Globe, ScrollText, Server } from "lucide-react";

import { Dialog } from "@/components/work/Dialog";
import { MenuButton, type MenuItem } from "@/components/work/Menu";
import { listenServersChanged, listServers, startServer, stopServer } from "@/lib/tauri";
import type { ProjectServers } from "@/lib/tauri";

/** Starts and stops a project's own server, and shows what it writes. */
export function ServersMenu({
	project,
	onOpen,
	onProblem,
}: {
	project: string;
	onOpen: (url: string) => void;
	onProblem: (text: string) => void;
}) {
	const [servers, setServers] = useState<ProjectServers | null>(null);
	const [isLogOpen, setIsLogOpen] = useState<boolean>(false);
	// Opened by itself once, when the server started here says where it is.
	const isAwaited = useRef<boolean>(false);
	const open = useRef(onOpen);
	useEffect(() => {
		open.current = onOpen;
	});

	const refresh = useCallback(
		() =>
			listServers(project)
				.then((next) => {
					setServers(next);
					if (isAwaited.current && next.now?.url) {
						isAwaited.current = false;
						open.current(next.now.url);
					}
				})
				.catch(() => setServers(null)),
		[project],
	);
	useEffect(() => {
		void refresh();
		let stop: (() => void) | null = null;
		let disposed = false;
		void listenServersChanged((changed) => {
			if (changed === project) void refresh();
		}).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, [project, refresh]);
	useEffect(() => {
		if (!isLogOpen) return;
		const timer = window.setInterval(() => void refresh(), 1000);
		return () => window.clearInterval(timer);
	}, [isLogOpen, refresh]);

	const now = servers?.now ?? null;
	const url = now?.url ?? null;
	const items: Array<MenuItem | "line"> = [];
	if (now?.isRunning) {
		if (url) items.push({ label: "Open", hint: url, icon: Globe, onPick: () => onOpen(url) });
		items.push({ label: `Stop ${now.name}`, icon: CircleStop, onPick: () => void stopServer(project) });
	} else {
		for (const [name, command] of servers?.choices ?? []) {
			items.push({
				label: `Start ${name}`,
				hint: command,
				icon: CirclePlay,
				onPick: () => {
					isAwaited.current = true;
					onProblem("");
					void startServer(project, name).catch((failure) => {
						isAwaited.current = false;
						onProblem(String(failure));
					});
				},
			});
		}
		if (items.length === 0) {
			items.push({
				label: "Nothing to start here",
				hint: "It needs an index.html, or a dev or start script in package.json",
				onPick: () => undefined,
			});
		}
	}
	if (now) items.push("line", { label: "What it says", icon: ScrollText, onPick: () => setIsLogOpen(true) });

	return (
		<>
			<MenuButton label="Dev servers" tip="Dev servers" items={items}>
				<Server size={15} aria-hidden="true" />
				{now?.isRunning ?
					<span className="server-on" aria-hidden="true" />
				:	null}
			</MenuButton>
			{isLogOpen ?
				<Dialog title={`What ${now?.name ?? "it"} says`} onClose={() => setIsLogOpen(false)}>
					<pre className="step-result server-log">{now?.log.join("\n") || "Nothing yet."}</pre>
				</Dialog>
			:	null}
		</>
	);
}
