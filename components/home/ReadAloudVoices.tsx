"use client";

import { useEffect, useRef, useState } from "react";

import { Select, SettingRow } from "@/components/home/parts";
import { ProgressLine } from "@/components/home/RewriteEngine";
import { getVoiceStatus, installVoice, listenVoiceProgress, previewVoice, stopReading } from "@/lib/tauri";
import type { Voice, VoiceProgress, VoiceStatus } from "@/lib/tauri/types";

interface ReadAloudVoicesProps {
	/** The voice in use, by its id. */
	value: string;
	onChange: (value: string) => void;
}

/** Loudio's own voices for reading answers aloud: their download, and each
 *  voice by country, women and men apart, to hear and to use. */
export function ReadAloudVoices({ value, onChange }: ReadAloudVoicesProps) {
	const [status, setStatus] = useState<VoiceStatus | null>(null);
	const [progress, setProgress] = useState<VoiceProgress | null>(null);
	const [isInstalling, setIsInstalling] = useState<boolean>(false);
	const [listening, setListening] = useState<string | null>(null);
	const listeningTo = useRef<string | null>(null);
	const [problem, setProblem] = useState<string>("");
	const [country, setCountry] = useState<string>("");

	useEffect(() => {
		const refresh = () => void getVoiceStatus().then(setStatus).catch(() => setStatus(null));
		refresh();
		// The page may have been opened again while it downloaded.
		const stopProgress = listenVoiceProgress((payload) => {
			setProgress(payload);
			if (payload.done) refresh();
		});
		return () => {
			void stopProgress.then((stop) => stop());
			// Leaving the page ends the sentence.
			if (listeningTo.current) void stopReading().catch(() => undefined);
		};
	}, []);

	if (!status) return <p className="page-note">Looking…</p>;
	if (!status.ready && status.downloadBytes === null) {
		return <p className="page-note">Loudio has no voice for this computer yet.</p>;
	}
	const downloadMb = Math.round((status.downloadBytes ?? 0) / 1e6);
	const isDownloading = isInstalling || status.installing;
	const countries = [...new Set(status.voices.map((voice) => voice.country))];
	const shown = country || status.voices.find((voice) => voice.id === value)?.country || countries[0];

	const install = () => {
		setIsInstalling(true);
		void installVoice()
			.catch(() => undefined)
			.finally(() => setIsInstalling(false));
	};
	const listen = (voice: Voice) => {
		const hear = (id: string | null) => {
			listeningTo.current = id;
			setListening(id);
		};
		if (listening === voice.id) {
			void stopReading().catch(() => undefined);
			return hear(null);
		}
		setProblem("");
		hear(voice.id);
		void previewVoice(voice.id)
			.catch((failure) => setProblem(String(failure)))
			// Another voice may have taken its place.
			.finally(() => listeningTo.current === voice.id && hear(null));
	};

	return (
		<>
			<section className="setting-group">
				<p className="page-note">
					Answers in Chat and Code are read aloud in the voice you use here. It is made on this
					computer, so nothing you read leaves it.
				</p>
				<div className="setting-card">
					{status.ready ?
						<SettingRow title="Voice files" hint="Installed. All the voices below come with them." />
					:	<div className="setting-row">
							<div className="setting-row-text">
								<div className="setting-row-title">Voice files</div>
								<div className="setting-row-hint">
									{`Needed to hear any of the ${status.voices.length} voices. A one-time ${downloadMb} MB download.`}
								</div>
								<ProgressLine progress={progress} />
							</div>
							<div className="setting-row-control">
								<button type="button" className="btn btn-primary" disabled={isDownloading} onClick={install}>
									{isDownloading ? "Downloading…" : `Download ${downloadMb} MB`}
								</button>
							</div>
						</div>
					}
					<SettingRow title="Country" hint="The English the voices speak.">
						<Select label="Country" value={shown} onChange={setCountry}>
							{countries.map((one) => (
								<option key={one} value={one}>
									{`English, ${one}`}
								</option>
							))}
						</Select>
					</SettingRow>
				</div>
				{problem ?
					<p className="setting-problem">{problem}</p>
				:	null}
			</section>
			{[true, false].map((woman) => {
				const voices = status.voices.filter((voice) => voice.country === shown && voice.woman === woman);
				return (
					<section key={String(woman)} className="setting-group">
						<h3>{`${woman ? "Women" : "Men"} (${voices.length})`}</h3>
						<div className="setting-card">
							{voices.map((voice) => (
								<SettingRow key={voice.id} title={voice.name}>
									<button
										type="button"
										className="btn btn-ghost"
										disabled={!status.ready}
										title={status.ready ? undefined : "Download the voice files first."}
										onClick={() => listen(voice)}>
										{listening === voice.id ? "Stop" : "Listen"}
									</button>
									<button
										type="button"
										className={voice.id === value ? "btn btn-primary" : "btn btn-ghost"}
										disabled={voice.id === value}
										onClick={() => onChange(voice.id)}>
										{voice.id === value ? "In use" : "Use"}
									</button>
								</SettingRow>
							))}
						</div>
					</section>
				);
			})}
		</>
	);
}
