"use client";

import { useCallback, useEffect, useState } from "react";

import {
	approveExample,
	clearExamples,
	deleteExample,
	exportTextFile,
	listExamples,
	listenExamplesChanged,
} from "@/lib/tauri";
import { writeExamples } from "@/lib/examples";
import type { Example } from "@/lib/types";

/** The training examples kept on this computer, and what the person does with them. */
export function useExamples() {
	const [examples, setExamples] = useState<Example[] | null>(null);
	const [message, setMessage] = useState<string>("");

	const refresh = useCallback(async (): Promise<void> => {
		try {
			setExamples(await listExamples());
		} catch (error) {
			// What was read before stays: an empty list would say there are none.
			setMessage(`Could not read the examples: ${String(error)}`);
		}
	}, []);

	useEffect(() => {
		let disposed = false;
		let unlisten: (() => void) | null = null;
		void refresh();
		void listenExamplesChanged(() => void refresh()).then((stop) => {
			if (disposed) stop();
			else unlisten = stop;
		});
		return () => {
			disposed = true;
			unlisten?.();
		};
	}, [refresh]);

	/** Whether it worked, so an edit that failed stays open. */
	const run = useCallback(async (work: () => Promise<string | void>): Promise<boolean> => {
		setMessage("");
		try {
			setMessage((await work()) ?? "");
			return true;
		} catch (error) {
			setMessage(String(error));
			return false;
		}
	}, []);

	return {
		examples,
		message,
		approve: (id: string, written: string) => run(() => approveExample(id, written)),
		remove: (id: string) => run(() => deleteExample(id)),
		clearAll: () =>
			run(async () => {
				await clearExamples();
				return "Examples deleted.";
			}),
		exportApproved: () =>
			run(async () => {
				const saved = await exportTextFile("loudio-examples.jsonl", writeExamples(examples ?? []), {
					name: "Loudio examples",
					extensions: ["jsonl"],
				});
				return saved ? "Exported. Look through the file before you send it anywhere." : "";
			}),
	};
}
