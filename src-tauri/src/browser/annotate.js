// The bar at the foot of a page in Loudio's browser: point at a thing, draw,
// put a box or words on the page, and hand the notes to the chat. It is part of
// the page and has no way to Loudio: Loudio asks it for the notes (page.js).
(() => {
	if (window.__loudioNotes || !document.body) return;

	const host = document.createElement("loudio-notes");
	host.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none";
	const root = host.attachShadow({ mode: "closed" });
	const CSS = `
		*{box-sizing:border-box;font:13px/1.4 system-ui,sans-serif}
		svg.ink{position:absolute;inset:0;width:100%;height:100%;overflow:visible}
		svg.ink.on{pointer-events:auto;cursor:crosshair;touch-action:none}
		.mark{fill:none;stroke:#e5484d;stroke-width:3;stroke-linecap:round;stroke-linejoin:round}
		.pin{position:absolute;min-width:20px;height:20px;margin:-10px 0 0 -10px;padding:0 5px;border-radius:10px;background:#e5484d;color:#fff;font-weight:600;text-align:center;line-height:20px;font-size:12px}
		.words{position:absolute;width:max-content;max-width:260px;padding:3px 8px;border-radius:7px;background:#fff6bf;color:#3b3208;border:1px solid #e2cf6a;white-space:pre-wrap}
		.box{position:absolute;border:2px solid #2f81f7;background:rgba(47,129,247,.12);border-radius:3px}
		.name{position:absolute;padding:2px 7px;border-radius:5px;background:#1f6feb;color:#fff;font-size:11px;white-space:nowrap;max-width:280px;overflow:hidden;text-overflow:ellipsis}
		.bar{position:absolute;left:50%;bottom:14px;width:max-content;transform:translateX(-50%);display:flex;align-items:center;gap:2px;padding:5px;border:1px solid #39465a;border-radius:13px;background:#161b22;box-shadow:0 8px 26px rgba(0,0,0,.35);pointer-events:auto}
		.bar button,.ask button{display:grid;place-items:center;min-width:32px;height:32px;padding:0 7px;border:0;border-radius:9px;background:none;color:#c6d0db;cursor:pointer}
		.bar button:hover{background:#263140;color:#fff}.bar button[aria-pressed=true]{background:#24405f;color:#cfe5ff}.bar button:disabled{color:#4d5967;cursor:default;background:none}
		.bar button:focus-visible,.ask :focus-visible{outline:2px solid #2f81f7}
		.bar i{width:1px;height:20px;margin:0 4px;background:#39465a}.bar .send{background:#2f81f7;color:#fff;grid-auto-flow:column;gap:6px;font-weight:550}.bar .send:hover{background:#1f6feb}
		.ask{position:absolute;display:flex;gap:5px;padding:6px;border:1px solid #39465a;border-radius:11px;background:#161b22;box-shadow:0 8px 26px rgba(0,0,0,.35);pointer-events:auto}
		.ask input{width:230px;height:30px;padding:0 9px;border:1px solid #39465a;border-radius:8px;background:#0b0f15;color:#e6edf3}.ask button{background:#2f81f7;color:#fff;height:30px}`;
	try {
		const sheet = new CSSStyleSheet();
		sheet.replaceSync(CSS);
		root.adoptedStyleSheets = [sheet];
	} catch {
		const style = document.createElement("style");
		style.textContent = CSS;
		root.append(style);
	}

	const NS = "http://www.w3.org/2000/svg";
	const make = (tag, name, parent = root) => {
		const element = document.createElement(tag);
		if (name) element.className = name;
		parent.append(element);
		return element;
	};
	const icon = (d) => {
		const svg = document.createElementNS(NS, "svg");
		for (const [key, value] of Object.entries({ width: 17, height: 17, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": 2, "stroke-linecap": "round", "stroke-linejoin": "round" })) svg.setAttribute(key, value);
		const path = document.createElementNS(NS, "path");
		path.setAttribute("d", d);
		svg.append(path);
		return svg;
	};
	const ICONS = {
		open: "M12 20h9M16.4 3.6a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z",
		select: "M12.6 12.6 19 15l-3 1-1 3ZM19 11V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h6",
		pen: "M3 17c3-6 5-9 7-9s0 6 2 6 3-4 5-4 2 3 4 3",
		box: "M4 5h16v14H4Z",
		text: "M5 6V4h14v2M12 4v16M9 20h6",
		undo: "M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
		clear: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
		hide: "M6 9l6 6 6-6",
		send: "M12 19V5M5 12l7-7 7 7",
	};

	const clean = (text) => (text || "").replace(/\s+/g, " ").trim();
	const cut = (text, most) => (text.length > most ? text.slice(0, most - 1) + "…" : text);
	// Enough to find it again in the page's source.
	const where = (element) => {
		const parts = [];
		for (let now = element; now && now !== document.body && parts.length < 4; now = now.parentElement) {
			if (now.id) {
				parts.unshift(`#${CSS_escape(now.id)}`);
				break;
			}
			const classes = [...now.classList].slice(0, 2).map((name) => `.${CSS_escape(name)}`).join("");
			parts.unshift(now.tagName.toLowerCase() + classes);
		}
		return parts.join(" > ");
	};
	const CSS_escape = (name) => (window.CSS?.escape ? window.CSS.escape(name) : name);
	// Small things are called by their words. A large one is called by its place
	// only: its words are the page's, some of them perhaps hidden, and the name
	// goes into what the person says.
	const nameOf = (element) => {
		if (element === document.body) return "the page";
		const isSmall = element.childElementCount <= 1 && !element.querySelector("input, select, textarea, iframe");
		const isSeen = Number(getComputedStyle(element).opacity) > 0.2;
		const text = isSmall && isSeen ? clean(element.getAttribute("aria-label") || element.innerText || element.alt || element.placeholder || "") : "";
		return `${element.tagName.toLowerCase()}${text ? ` “${cut(text, 40)}”` : ""}`;
	};
	const under = (x, y) => document.elementsFromPoint(x, y).find((element) => element !== host && element !== document.documentElement) || document.body;

	let notes = [];
	let tool = null;
	let isSent = false;
	let asking = null;

	const ink = document.createElementNS(NS, "svg");
	ink.setAttribute("class", "ink");
	const drawn = document.createElementNS(NS, "g");
	ink.append(drawn);
	root.append(ink);
	const marks = make("div");
	const hover = make("div", "box");
	const hoverName = make("div", "name");
	const bar = make("div", "bar");
	bar.setAttribute("role", "toolbar");
	bar.setAttribute("aria-label", "Notes on this page");
	hover.hidden = hoverName.hidden = true;
	hover.style.display = hoverName.style.display = "none";

	// Notes stay on the things they are about while the page scrolls.
	const follow = () => {
		drawn.setAttribute("transform", `translate(${-scrollX},${-scrollY})`);
		marks.style.cssText = `position:absolute;transform:translate(${-scrollX}px,${-scrollY}px)`;
	};
	const paint = () => {
		drawn.replaceChildren();
		marks.replaceChildren();
		notes.forEach((note, index) => {
			if (note.path) {
				const path = document.createElementNS(NS, "path");
				path.setAttribute("class", "mark");
				path.setAttribute("d", note.path);
				drawn.append(path);
			}
			if (note.kind === "element") {
				const box = make("div", "box", marks);
				box.style.cssText = `left:${note.x}px;top:${note.y}px;width:${note.width}px;height:${note.height}px`;
			}
			const pin = make("div", "pin", marks);
			pin.textContent = String(index + 1);
			pin.style.cssText = `left:${note.x}px;top:${note.y}px`;
			if (note.text) {
				const words = make("div", "words", marks);
				words.textContent = note.text;
				words.style.cssText = `left:${note.x + 14}px;top:${note.y - 12}px`;
			}
		});
		follow();
		draw();
	};

	const closeAsk = () => {
		asking?.remove();
		asking = null;
	};
	/** Words for a note, if the person has any. */
	const askWords = (note) => {
		closeAsk();
		const box = make("div", "ask");
		asking = box;
		const input = make("input", "", box);
		input.placeholder = note.kind === "words" ? "Write on the page" : "What about this? (optional)";
		input.setAttribute("aria-label", input.placeholder);
		input.maxLength = 300;
		const ok = make("button", "", box);
		ok.textContent = "OK";
		box.style.left = `${Math.max(8, Math.min(note.x - scrollX, innerWidth - 310))}px`;
		box.style.top = `${Math.max(8, Math.min(note.y + (note.height || 0) - scrollY + 12, innerHeight - 110))}px`;
		const done = () => {
			if (asking !== box) return;
			note.text = clean(input.value);
			closeAsk();
			if (note.kind === "words" && !note.text) notes = notes.filter((one) => one !== note);
			paint();
		};
		ok.onclick = done;
		for (const kind of ["keydown", "keyup", "keypress"]) {
			input.addEventListener(kind, (event) => {
				event.stopPropagation();
				if (kind !== "keydown") return;
				if (event.key === "Enter") done();
				if (event.key === "Escape") {
					input.value = "";
					done();
				}
			});
		}
		input.focus();
	};
	const add = (note) => {
		notes.push(note);
		isSent = false;
		paint();
		askWords(note);
	};

	const choose = (next) => {
		closeAsk();
		tool = tool === next ? null : next;
		ink.setAttribute("class", tool && tool !== "select" ? "ink on" : "ink");
		hover.style.display = hoverName.style.display = "none";
		draw();
	};

	// Drawing: the pen, a box, or a place for words.
	let path = null;
	ink.addEventListener("pointerdown", (event) => {
		const [x, y] = [event.clientX + scrollX, event.clientY + scrollY];
		if (tool === "text") {
			event.preventDefault();
			add({ kind: "words", x, y, about: nameOf(under(event.clientX, event.clientY)), at: where(under(event.clientX, event.clientY)) });
			return;
		}
		ink.setPointerCapture(event.pointerId);
		const line = document.createElementNS(NS, "path");
		line.setAttribute("class", "mark");
		drawn.append(line);
		path = { line, tool, points: [[x, y]] };
	});
	ink.addEventListener("pointermove", (event) => {
		if (!path) return;
		const [x, y] = [event.clientX + scrollX, event.clientY + scrollY];
		if (path.tool === "box") path.points[1] = [x, y];
		else if (path.points.length < 3000) path.points.push([x, y]);
		path.line.setAttribute("d", shapeOf(path));
	});
	ink.addEventListener("pointerup", () => {
		if (!path) return;
		const now = path;
		path = null;
		now.line.remove();
		const xs = now.points.map((point) => point[0]);
		const ys = now.points.map((point) => point[1]);
		const [x, y] = [Math.min(...xs), Math.min(...ys)];
		const [width, height] = [Math.max(...xs) - x, Math.max(...ys) - y];
		if (width + height < 8) return;
		const things = [0, 14].map((up) => under(x + width / 2 - scrollX, y + height / 2 - scrollY - up));
		// A line under words is about the words above it.
		const isLine = now.tool === "pen" && height < 24;
		const about = (isLine && things.find((element) => nameOf(element).includes("“"))) || things[0];
		add({ kind: now.tool, path: shapeOf(now), x, y, width, height, about: nameOf(about), at: where(about) });
	});
	const shapeOf = ({ tool, points }) => {
		if (tool !== "box") return points.map(([x, y], index) => `${index ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join("");
		const [[ax, ay], [bx, by] = [0, 0]] = points;
		return points.length < 2 ? "" : `M${ax} ${ay}H${bx}V${by}H${ax}Z`;
	};

	// Pointing at a thing. The page must not act on the press.
	const aim = (event) => {
		if (tool !== "select" || event.composedPath().includes(host)) return null;
		return under(event.clientX, event.clientY);
	};
	addEventListener(
		"pointermove",
		(event) => {
			const element = aim(event);
			if (!element) return;
			const box = element.getBoundingClientRect();
			hover.style.cssText = `left:${box.left}px;top:${box.top}px;width:${box.width}px;height:${box.height}px`;
			hoverName.style.cssText = `left:${Math.max(2, box.left)}px;top:${box.top > 26 ? box.top - 24 : box.bottom + 4}px`;
			hoverName.textContent = nameOf(element);
		},
		true,
	);
	for (const kind of ["pointerdown", "mousedown", "mouseup", "pointerup", "click"]) {
		addEventListener(
			kind,
			(event) => {
				const element = aim(event);
				if (!element) return;
				event.preventDefault();
				event.stopImmediatePropagation();
				if (kind !== "click") return;
				const box = element.getBoundingClientRect();
				choose("select");
				add({ kind: "element", x: box.left + scrollX, y: box.top + scrollY, width: box.width, height: box.height, about: nameOf(element), at: where(element) });
			},
			true,
		);
	}

	let isOpen = false;
	const draw = () => {
		bar.replaceChildren();
		const button = (name, label, doing, options = {}) => {
			const one = make("button", options.className || "", bar);
			one.title = label;
			one.setAttribute("aria-label", label);
			one.append(icon(ICONS[name]));
			if (options.text) one.append(options.text);
			if (options.tool) one.setAttribute("aria-pressed", String(tool === options.tool));
			one.disabled = !!options.disabled;
			one.onclick = doing;
		};
		if (!isOpen) {
			button("open", "Write and draw on this page", () => {
				isOpen = true;
				draw();
			});
			return;
		}
		button("select", "Select an element", () => choose("select"), { tool: "select" });
		button("pen", "Pen", () => choose("pen"), { tool: "pen" });
		button("box", "Box", () => choose("box"), { tool: "box" });
		button("text", "Text", () => choose("text"), { tool: "text" });
		make("i", "", bar);
		button("undo", "Undo", () => { closeAsk(); notes.pop(); paint(); }, { disabled: !notes.length });
		button("clear", "Clear all", () => { closeAsk(); notes = []; paint(); }, { disabled: !notes.length });
		make("i", "", bar);
		button("send", "Add to the chat", () => { closeAsk(); isSent = true; paint(); }, { className: "send", text: notes.length ? `Add ${notes.length}` : "Add", disabled: !notes.length });
		button("hide", "Hide", () => { if (tool) choose(tool); isOpen = false; draw(); });
	};

	addEventListener("scroll", follow, { passive: true, capture: true });
	addEventListener("keydown", (event) => {
		if (event.key === "Escape" && tool) choose(tool);
	});

	const KIND = { element: "About", pen: "Drawn over", box: "A box around", words: "Written at" };
	window.__loudioNotes = {
		/** The notes, once the person pressed Add; then they are gone here. */
		take() {
			if (!isSent) return { sent: false, count: notes.length };
			const told = notes.map((note, index) => `${index + 1}. ${KIND[note.kind]} ${note.about}${note.at ? ` (${note.at})` : ""}${note.text ? `: ${note.text}` : ""}`);
			isSent = false;
			notes = [];
			paint();
			return { sent: true, url: location.href, notes: told };
		},
		show(isShown) {
			host.style.display = isShown ? "" : "none";
			if (!isShown && tool) choose(tool);
		},
	};
	document.documentElement.append(host);
	paint();
})();
