import type { Metadata } from "next";
import type { ReactNode } from "react";
import "@/app/globals.css";
import "@/app/work.css";

export const metadata: Metadata = {
  title: "Loudio | Offline Whisper Transcription",
  description: "Modern offline speech-to-text for Linux, Windows and Apple Silicon Macs, powered by Whisper."
};

interface RootLayoutProps {
  children: ReactNode;
}

export default function RootLayout({ children }: RootLayoutProps) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
