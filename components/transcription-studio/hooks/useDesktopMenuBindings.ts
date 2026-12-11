import { useEffect } from "react";
import {
  closeDesktopApp,
  isAndroidRuntime,
  isLinuxDesktop,
  runRuntimeBootstrap,
  setupDesktopAppMenu,
} from "@/lib/tauri";
import type { AppSettings } from "@/lib/types";

interface UseDesktopMenuBindingsOptions {
  onTranscribeFile: () => Promise<void>;
  onOpenSettings: () => void;
  setStatus: (value: string) => void;
  setSettings: React.Dispatch<React.SetStateAction<AppSettings>>;
  settings: AppSettings;
  onOpenSystemReadiness: () => void;
}

export function useDesktopMenuBindings({
  onTranscribeFile,
  onOpenSettings,
  setStatus,
  setSettings,
  settings,
  onOpenSystemReadiness,
}: UseDesktopMenuBindingsOptions): void {
  useEffect(() => {
    if (isAndroidRuntime()) return;
    void setupDesktopAppMenu({
      transcribeFile: onTranscribeFile,
      openSettings: onOpenSettings,
      toggleAutoCopy: () => {
        setSettings((prev: AppSettings) => ({
          ...prev,
          autoCopy: !prev.autoCopy,
        }));
      },
      bootstrapRuntime: async () => {
        setStatus("Checking the speech engine…");
        const message: string = await runRuntimeBootstrap();
        setStatus(message);
      },
      openSystemReadiness: onOpenSystemReadiness,
      isAutoCopyEnabled: settings.autoCopy,
    });
  }, [
    onOpenSettings,
    onOpenSystemReadiness,
    onTranscribeFile,
    setSettings,
    setStatus,
    settings.autoCopy,
  ]);

  // The same keys in the window itself. Linux has no menu bar to carry them.
  useEffect(() => {
    const isMac = /mac/i.test(navigator.userAgent);
    const onKeyDown = (event: KeyboardEvent): void => {
      const modifier = isMac ? event.metaKey : event.ctrlKey;
      if (!modifier || event.altKey || event.shiftKey) return;
      if (event.key === ",") {
        event.preventDefault();
        onOpenSettings();
      } else if (isLinuxDesktop() && event.key === "o") {
        event.preventDefault();
        void onTranscribeFile();
      } else if (isLinuxDesktop() && event.key === "q") {
        event.preventDefault();
        void closeDesktopApp();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onOpenSettings, onTranscribeFile]);
}
