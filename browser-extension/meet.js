// Reads who is on a Google Meet call and who is speaking.
//
// Meet draws a small voice-level indicator on each person's tile and moves it
// many times a second while they speak. Its class names are scrambled and
// change, so they are not used: a wordless part of a tile that keeps changing
// is the indicator, whatever it is called. A wrong moment does no harm, since
// Loudio matches names to voices over the whole call.

/** This many changes to one element... */
const CHANGES = 2;
/** ...within this long (ms) is a moving indicator. Meet moves it gently: with
 *  3 changes in 0.9 s, a real sentence of 2 s was seen for only 0.4 s. */
const WITHIN = 1200;
/** Speech goes on until the indicator has been still for this long (ms). */
const STILL_AFTER = 1200;
const TILE = "[data-participant-id]";

/** Everyone seen on this call, by name. */
const people = new Map();
/** Speech not yet sent: who, and from when to when. */
let spoken = [];
const changes = new WeakMap();
let taken = false;
let ticks = 0;

function callCode() {
	return /^\/([a-z]{3}-[a-z]{4}-[a-z]{3})\b/.exec(location.pathname)?.[1] ?? null;
}

function nameOn(tile) {
	const found =
		tile.querySelector("span.notranslate")?.textContent ||
		tile.querySelector("[data-self-name]")?.getAttribute("data-self-name") ||
		tile.getAttribute("data-self-name") ||
		(tile.getAttribute("role") === "listitem" ? tile.getAttribute("aria-label") : "") ||
		"";
	const name = found.replace(/\s+/g, " ").trim();
	// Meet's own ids show for a moment before a name loads.
	if (name.length < 1 || name.length > 80 || /^(spaces|devices)\/|^Google Participant \(/.test(name)) {
		return null;
	}
	return name;
}

function isYou(tile) {
	return tile.hasAttribute("data-self-name") || tile.querySelector("[data-self-name]") !== null;
}

function personOn(tile) {
	const name = nameOn(tile);
	if (!name) return null;
	let person = people.get(name);
	if (!person) {
		person = { name, you: false, since: 0, last: 0 };
		people.set(name, person);
	}
	person.you ||= isYou(tile);
	return person;
}

function changed(element, now) {
	if (element.matches("video, audio, canvas, img") || element.textContent.trim() !== "") return;
	const tile = element.closest(TILE);
	if (!tile || tile === element) return;
	const recent = (changes.get(element) ?? []).filter((at) => now - at < WITHIN);
	recent.push(now);
	changes.set(element, recent);
	if (recent.length < CHANGES) return;
	const person = personOn(tile);
	if (!person) return;
	if (!person.since) person.since = recent[0];
	person.last = now;
}

/** Moves finished and ongoing speech into `spoken`. */
function collect(now) {
	for (const person of people.values()) {
		if (!person.since) continue;
		if (person.last > person.since) {
			spoken.push({ name: person.name, from: person.since, to: person.last });
		}
		person.since = now - person.last > STILL_AFTER ? 0 : person.last;
	}
}

function look() {
	const call = callCode();
	if (!call) {
		people.clear();
		spoken = [];
		return;
	}
	const tiles = document.querySelectorAll(TILE);
	// The page before joining has none.
	if (tiles.length === 0) return;
	const here = new Set();
	for (const tile of tiles) {
		const person = personOn(tile);
		if (person) here.add(person.name);
	}
	collect(Date.now());
	// Ask less often while Loudio is not taking notes.
	ticks += 1;
	if (!taken && ticks % 3 !== 0) return;

	const seen = {
		call,
		people: [...people.values()].map(({ name, you }) => ({ name, you, here: here.has(name) })),
		spoken,
	};
	spoken = [];
	// Fails once the extension has been updated or removed under this page.
	chrome.runtime
		.sendMessage(seen)
		.then((answer) => {
			taken = answer?.taken === true;
		})
		.catch(() => {
			taken = false;
		});
}

new MutationObserver((records) => {
	const now = Date.now();
	// One change can be reported twice, as a class and a style.
	for (const element of new Set(records.map((record) => record.target))) changed(element, now);
}).observe(document.documentElement, {
	subtree: true,
	attributes: true,
	attributeFilter: ["class", "style"],
});
setInterval(look, 1000);
