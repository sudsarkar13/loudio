import { Fragment, type ReactNode } from "react";

/** **bold** and `code` inside a line. Everything else is shown as it is. */
function inline(text: string): ReactNode[] {
	return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).map((part, index) => {
		if (part.length > 4 && part.startsWith("**") && part.endsWith("**")) {
			return <strong key={index}>{part.slice(2, -2)}</strong>;
		}
		if (part.length > 2 && part.startsWith("`") && part.endsWith("`")) {
			return <code key={index}>{part.slice(1, -1)}</code>;
		}
		return <Fragment key={index}>{part}</Fragment>;
	});
}

const BULLET = /^\s*[-*•]\s+/;
const NUMBER = /^\s*\d+[.)]\s+/;
const HEADING = /^#{1,6}\s+/;

function block(text: string, key: string): ReactNode {
	const lines = text.split("\n").filter((line) => line.trim());
	if (lines.length === 0) return null;
	if (lines.every((line) => BULLET.test(line))) {
		return (
			<ul key={key}>
				{lines.map((line, index) => (
					<li key={index}>{inline(line.replace(BULLET, ""))}</li>
				))}
			</ul>
		);
	}
	if (lines.every((line) => NUMBER.test(line))) {
		return (
			<ol key={key} start={Number.parseInt(lines[0], 10) || 1}>
				{lines.map((line, index) => (
					<li key={index}>{inline(line.replace(NUMBER, ""))}</li>
				))}
			</ol>
		);
	}
	if (lines.length === 1 && HEADING.test(lines[0])) return <h3 key={key}>{inline(lines[0].replace(HEADING, ""))}</h3>;
	// A heading or sentence right above its list.
	const cut = lines.findIndex((line, index) => index > 0 && isOther(lines[index - 1], line));
	if (cut > 0) {
		return (
			<Fragment key={key}>
				{block(lines.slice(0, cut).join("\n"), "a")}
				{block(lines.slice(cut).join("\n"), "b")}
			</Fragment>
		);
	}
	return (
		<p key={key}>
			{lines.map((line, index) => (
				<Fragment key={index}>
					{index > 0 ?
						<br />
					:	null}
					{inline(line)}
				</Fragment>
			))}
		</p>
	);
}

function kind(line: string): string {
	if (BULLET.test(line)) return "bullet";
	if (NUMBER.test(line)) return "number";
	return HEADING.test(line) ? "heading" : "text";
}

function isOther(before: string, line: string): boolean {
	return kind(before) !== kind(line) || kind(line) === "heading";
}

/** The model's plain Markdown as elements. Nothing in it is ever run as HTML. */
export function RichText({ text }: { text: string }) {
	const parts = text.split(/^```[^\n]*\n?/m);
	return (
		<div className="rich-text">
			{parts.map((part, index) =>
				index % 2 === 1 ?
					<pre key={index}>{part.replace(/\n$/, "")}</pre>
				:	<Fragment key={index}>{part.split(/\n\s*\n/).map((one, at) => block(one, `${index}-${at}`))}</Fragment>,
			)}
		</div>
	);
}
