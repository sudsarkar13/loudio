"use client";

import { useCallback, useEffect, useState } from "react";

import { listChats, listenChatsChanged, listProjects } from "@/lib/tauri";
import type { ChatListing, Project } from "@/lib/tauri/types";

export interface UseWorkResult {
	chats: ChatListing[];
	projects: Project[];
	refresh: () => Promise<void>;
}

/** Every chat, task and project, kept current by events. */
export function useWork(): UseWorkResult {
	const [chats, setChats] = useState<ChatListing[]>([]);
	const [projects, setProjects] = useState<Project[]>([]);

	const refresh = useCallback(async (): Promise<void> => {
		// Nothing to show beats an error over every page.
		const [chats, projects] = await Promise.all([listChats().catch(() => []), listProjects().catch(() => [])]);
		setChats(chats);
		setProjects(projects);
	}, []);

	useEffect(() => {
		void refresh();
		let stop: (() => void) | null = null;
		let disposed = false;
		void listenChatsChanged(() => void refresh()).then((dispose) => {
			if (disposed) dispose();
			else stop = dispose;
		});
		return () => {
			disposed = true;
			stop?.();
		};
	}, [refresh]);

	return { chats, projects, refresh };
}
