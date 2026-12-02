import { useEffect } from "react";
import { isAndroidRuntime, runRuntimeBootstrap, setupDesktopAppMenu } from "@/lib/tauri";
import type { AppSettings } from "@/lib/types";

interface UseDesktopMenuBindingsOptions {
  onTranscribeFile: () => Promise<void>;
  setStatus: (value: string) => void;
  setSettings: React.Dispatch<React.SetStateAction<AppSettings>>;
  settings: AppSettings;
  onOpenSystemReadiness: () => void;
}

export function useDesktopMenuBindings({
  onTranscribeFile,
  setStatus,
  setSettings,
  settings,
  onOpenSystemReadiness,
}: UseDesktopMenuBindingsOptions): void {
  useEffect(() => {
    if (isAndroidRuntime()) return;
    void setupDesktopAppMenu({
      transcribeFile: onTranscribeFile,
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
    onOpenSystemReadiness,
    onTranscribeFile,
    setSettings,
    setStatus,
    settings.autoCopy,
  ]);
}
