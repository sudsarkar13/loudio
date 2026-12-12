import type { Example } from "@/lib/types";

/** One approved example to a line, which is what training tools read. */
export function writeExamples(examples: Example[]): string {
	return examples
		.filter((example) => example.approved)
		.map(({ said, written, tone, model, edited }) => JSON.stringify({ said, written, tone, model, edited }) + "\n")
		.join("");
}
