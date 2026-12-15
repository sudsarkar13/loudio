import { useEffect } from "react";

import { sendCommand } from "@/components/home/windowCommands";
import { commandFor } from "@/lib/app-menu";
import { closeDesktopApp, hasOwnWindowFrame, isAndroidRuntime, setupDesktopAppMenu } from "@/lib/tauri";

/** The menus, and their keys where no menu bar carries them. */
export function useDesktopMenuBindings(isAutoCopyEnabled: boolean): void {
	useEffect(() => {
		if (isAndroidRuntime()) return;
		void setupDesktopAppMenu({ onCommand: sendCommand, isAutoCopyEnabled });
	}, [isAutoCopyEnabled]);

	useEffect(() => {
		const isMac = /mac/i.test(navigator.userAgent);
		const onKeyDown = (event: KeyboardEvent): void => {
			if (hasOwnWindowFrame() && event.ctrlKey && !event.shiftKey && !event.altKey && event.key === "q") {
				event.preventDefault();
				void closeDesktopApp();
				return;
			}
			const command = commandFor(event, isMac);
			// On a Mac the menu bar sends it, and it would be done twice.
			if (!command || (!hasOwnWindowFrame() && command !== "settings")) return;
			event.preventDefault();
			sendCommand(command);
		};
		window.addEventListener("keydown", onKeyDown);
		return () => window.removeEventListener("keydown", onKeyDown);
	}, []);
}
