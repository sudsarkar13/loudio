import { AppErrorBoundary } from "@/components/AppErrorBoundary";
import { TranscriptionStudio } from "@/components/TranscriptionStudio";

export default function Page() {
  return (
    <AppErrorBoundary>
      <TranscriptionStudio />
    </AppErrorBoundary>
  );
}
