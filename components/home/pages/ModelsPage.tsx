"use client";

import { ModelsHelp } from "@/components/home/ModelsHelp";
import { PageHeader } from "@/components/home/parts";

/** The models on this computer: what each is for, its size, and Download,
 *  Download again or Delete. */
export function ModelsPage() {
	return (
		<div className="app-page">
			<PageHeader title="Models" />
			<p className="page-lead">
				The speech and rewriting models run on this computer. Delete one to free space when you
				are not using Loudio, and download it again here when you need it.
			</p>
			<ModelsHelp />
		</div>
	);
}
