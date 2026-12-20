"use client";

import { useEffect, useState } from "react";
import { TriangleAlert } from "lucide-react";

import { freeModel, getComputerWarnings, listenComputerWarnings } from "@/lib/tauri/work";
import type { ComputerWarning } from "@/lib/tauri/types";

/** What a chat opened from a warning is asked: it looks first, by itself. */
const ASK: Record<ComputerWarning["kind"], string> = {
	memory: "The memory is almost full. Which programs are using the most memory, and what can I do?",
	disk: "The disk is almost full. What is taking up the space, and what can Loudio clean?",
};

/** Warnings before the memory or the disk runs out, until they are fixed. */
export function ComputerWarnings({ onOpenChat }: { onOpenChat: (text: string) => Promise<void> }) {
	const [warnings, setWarnings] = useState<ComputerWarning[]>([]);
	const [isBusy, setIsBusy] = useState<boolean>(false);
	const [said, setSaid] = useState<string | null>(null);

	useEffect(() => {
		let isMounted = true;
		void getComputerWarnings().then((now) => isMounted && setWarnings(now));
		const stop = listenComputerWarnings(setWarnings);
		return () => {
			isMounted = false;
			void stop.then((unlisten) => unlisten());
		};
	}, []);

	const run = async (job: () => Promise<void>) => {
		setIsBusy(true);
		try {
			await job();
		} finally {
			setIsBusy(false);
		}
	};
	const free = () =>
		run(async () => {
			setSaid((await freeModel()) ? "Loudio's model is freed. It loads again when you next use it." : "Loudio's model is answering now. Try again in a moment.");
		});

	return warnings.map((warning) => (
		<section key={warning.kind} className="hero-card warning-card" role="alert">
			<h2>
				<TriangleAlert size={16} aria-hidden="true" />
				{warning.kind === "memory" ? "Memory is almost full" : "The disk is almost full"}
			</h2>
			<p>{warning.text}</p>
			{said && warning.kind === "memory" ?
				<p>{said}</p>
			:	null}
			<div className="step-actions">
				<button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void run(() => onOpenChat(ASK[warning.kind]))}>
					Open in Chat
				</button>
				{warning.modelLoaded ?
					<button type="button" className="btn" disabled={isBusy} onClick={() => void free()}>
						Free Loudio&rsquo;s model
					</button>
				:	null}
			</div>
		</section>
	));
}
