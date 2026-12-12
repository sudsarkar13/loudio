import type { ModelInfo, ModelScores } from "@/lib/tauri/types";

/** Loudio's tests of the rewriting models, and how many there are of each. */
const TESTS: Array<{ id: keyof ModelScores; label: string; hint: string; count: number }> = [
	{ id: "rewriting", label: "Rewriting", hint: "Clearer, Shorter, punctuation and editing by voice", count: 16 },
	{ id: "code", label: "Code", hint: "Short programs, which were then run", count: 6 },
	{ id: "automations", label: "Automations", hint: "Choosing the right tool and filling it in", count: 5 },
	{ id: "reasoning", label: "Reasoning", hint: "Short sums and logic", count: 5 },
	{ id: "memory", label: "Memory", hint: "Recalling a conversation and a long text", count: 3 },
	{ id: "pictures", label: "Pictures", hint: "Screenshots, an invoice and photos", count: 10 },
];

function taken(scores: ModelScores): number {
	return TESTS.reduce((total, test) => total + (scores[test.id] === null ? 0 : test.count), 0);
}

function passed(scores: ModelScores): number {
	return TESTS.reduce((total, test) => total + (scores[test.id] ?? 0), 0);
}

/** By share, since a model without Vision takes fewer tests. */
function share(scores: ModelScores): number {
	return passed(scores) / taken(scores);
}

/** How the rewriting models did in the same tests, the best first. */
export function ModelScoreboard({ models }: { models: ModelInfo[] }) {
	const scored = models
		.flatMap((model) => (model.facts.scores ? [{ model, scores: model.facts.scores }] : []))
		.sort((a, b) => share(b.scores) - share(a.scores));
	if (scored.length === 0) return null;
	const untested = models.filter((model) => !model.facts.scores);

	return (
		<section className="setting-group">
			<h3>Scoreboard</h3>
			<p className="page-note">
				The same tests for every rewriting model, run on one laptop; a model without Vision cannot take
				the picture ones. They are few and were run once, so a difference of one or two says little.
			</p>
			<div className="setting-card help-commands model-table">
				<table>
					<thead>
						<tr>
							<th scope="col">Model</th>
							{TESTS.map((test) => (
								<th key={test.id} scope="col" title={test.hint}>
									{test.label}
								</th>
							))}
							<th scope="col">Passed</th>
						</tr>
					</thead>
					<tbody>
						{scored.map(({ model, scores }, index) => (
							<tr key={model.id}>
								<td>
									<strong>{model.name}</strong>
									{index === 0 ?
										<span className="model-row-chips">
											<span className="chip chip-quiet model-fit-good">Best so far</span>
										</span>
									:	null}
								</td>
								{TESTS.map((test) => (
									<td key={test.id}>
										<Score passed={scores[test.id]} of={test.count} />
									</td>
								))}
								<td>
									<strong>
										{passed(scores)}/{taken(scores)}
									</strong>
								</td>
							</tr>
						))}
					</tbody>
				</table>
			</div>
			{untested.length > 0 ?
				<p className="page-note">Not tested yet: {untested.map((model) => model.name).join(", ")}.</p>
			:	null}
		</section>
	);
}

function Score({ passed, of }: { passed: number | null; of: number }) {
	if (passed === null) return <span className="muted">—</span>;
	return (
		<span className={passed === of ? "model-fit-good" : undefined}>
			{passed}/{of}
		</span>
	);
}
