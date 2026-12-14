const BLOCKS = new Set(["P", "H1", "H2", "H3", "UL", "OL", "PRE", "DIV", "DETAILS", "SUMMARY", "SECTION"]);
const LEFT_OUT = new Set(["BUTTON", "SVG", "I"]);

function write(node: Node): string {
	if (node instanceof Text) return node.data;
	if (node instanceof Element && LEFT_OUT.has(node.tagName.toUpperCase())) return "";
	const inside = [...node.childNodes].map(write).join("");
	if (!(node instanceof Element)) return inside;
	if (node.tagName === "BR") return "\n";
	// A numbered line keeps its number even when its list was not chosen whole.
	if (node.tagName === "LI") return `${node.hasAttribute("value") ? `${node.getAttribute("value")}.` : "•"} ${inside.trim()}\n`;
	return BLOCKS.has(node.tagName) ? `${inside}\n\n` : inside;
}

/** Text as it is seen, with the numbers and dots of its lists, which a browser
 *  leaves out when it copies. */
export function shownText(node: Node): string {
	return write(node)
		.replace(/\n{3,}/g, "\n\n")
		.trim();
}
