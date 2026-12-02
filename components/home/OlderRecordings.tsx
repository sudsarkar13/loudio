"use client";

import { useEffect } from "react";

import { RecordingHistoryView } from "@/components/transcription-studio/components/RecordingHistoryView";
import { useRecordingHistory } from "@/components/transcription-studio/hooks/useRecordingHistory";
import {
	formatPlaybackTime,
	formatRecordingDate,
	formatRecordingSize,
} from "@/components/transcription-studio/utils/format";
import type { RecordingHistoryItem } from "@/lib/types";

interface OlderRecordingsProps {
	isTauri: boolean;
	setStatus: (value: string) => void;
	onTranscribe: (item: RecordingHistoryItem) => void;
}

/**
 * Audio recorded in Studio before it was retired. Shown only while some is
 * left, so it can be played, transcribed into History, or deleted.
 */
export function OlderRecordings({ isTauri, setStatus, onTranscribe }: OlderRecordingsProps) {
	const recordings = useRecordingHistory({ setStatus });
	const { loadRecordingHistory } = recordings;

	useEffect(() => {
		void loadRecordingHistory({ silent: true });
	}, [loadRecordingHistory]);

	const hasAnything =
		recordings.recordingHistory.length > 0 || recordings.legacyDirs.length > 0;
	if (!hasAnything) return null;

	return (
		<section className="older-recordings">
			<div className="section-heading">
				<h2>Recordings from earlier versions</h2>
			</div>
			<p className="page-note">
				Studio is gone, but these recordings are kept until you delete them.
				Use transcribes one into History; deleting a recording also deletes the
				text made from it.
			</p>
			<div className="card studio-workspace studio-workspace-history">
				<RecordingHistoryView
					isLoadingRecordingHistory={recordings.isLoadingRecordingHistory}
					deletingRecordingPath={recordings.deletingRecordingPath}
					isDeletingSelectedRecordings={recordings.isDeletingSelectedRecordings}
					recordingHistory={recordings.recordingHistory}
					selectedRecordingPaths={recordings.selectedRecordingPaths}
					allHistorySelected={recordings.allHistorySelected}
					hasSelectedRecordings={recordings.hasSelectedRecordings}
					activePlaybackItem={recordings.activePlaybackItem}
					playbackReady={recordings.playbackReady}
					isPlaybackPlaying={recordings.isPlaybackPlaying}
					playbackRate={recordings.playbackRate}
					playbackCurrentSec={recordings.playbackCurrentSec}
					playbackDurationSec={recordings.playbackDurationSec}
					playingRecordingPath={recordings.playingRecordingPath}
					formatRecordingSize={formatRecordingSize}
					formatRecordingDate={formatRecordingDate}
					formatPlaybackTime={formatPlaybackTime}
					loadRecordingHistory={loadRecordingHistory}
					onToggleSelectAllRecordings={recordings.onToggleSelectAllRecordings}
					onDeleteSelectedRecordings={recordings.onDeleteSelectedRecordings}
					onDeleteAllRecordings={recordings.onDeleteAllRecordings}
					onStepPlayback={recordings.onStepPlayback}
					onToggleActivePlayback={recordings.onToggleActivePlayback}
					onSetPlaybackRate={recordings.onSetPlaybackRate}
					onSeekPlayback={recordings.onSeekPlayback}
					onPlayRecording={recordings.onPlayRecording}
					onUseRecordingForTranscription={onTranscribe}
					onDeleteRecording={recordings.onDeleteRecording}
					onToggleSelectRecording={recordings.onToggleSelectRecording}
					recordingsDiskUsageBytes={recordings.recordingsDiskUsageBytes}
					legacyDirs={recordings.legacyDirs}
					legacyDiskUsageBytes={recordings.legacyDiskUsageBytes}
					isMigratingLegacyRecordings={recordings.isMigratingLegacyRecordings}
					currentRecordingsOutputDir={recordings.currentRecordingsOutputDir}
					revealRecordingsOutputDir={recordings.revealRecordingsOutputDirInFinder}
					onMigrateLegacyRecordings={recordings.migrateLegacyRecordingDirs}
					isTauri={isTauri}
				/>
			</div>
		</section>
	);
}
