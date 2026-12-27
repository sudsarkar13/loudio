import { deleteAllChats } from "@/lib/tauri";
import type { WorkArea } from "@/lib/tauri/types";

/** Told to the window once every chat or task of an area is gone. */
export const CHATS_CLEARED = "loudio:chats-cleared";

/** Deletes every chat, or every task, and tells the window: how many went. */
export async function clearChats(area: WorkArea): Promise<number> {
	const deleted = await deleteAllChats(area);
	window.dispatchEvent(new CustomEvent<WorkArea>(CHATS_CLEARED, { detail: area }));
	return deleted;
}
