// Runs in the page Loudio's browser shows: tells what is on it, and presses or
// fills one thing. It decides nothing; the rules are in rules.rs. Everything it
// returns comes from the page and is never trusted.
(() => {
	const ask = __ASK__;

	const SKIP = new Set(["LOUDIO-NOTES", "LOUDIO-CURSOR", "SCRIPT", "STYLE", "NOSCRIPT", "TEMPLATE", "SVG", "CANVAS", "HEAD", "OBJECT", "EMBED"]);
	const ROLES = /^(button|link|option|menuitem|menuitemradio|menuitemcheckbox|tab|checkbox|radio|switch|combobox|searchbox|textbox|gridcell|spinbutton)$/;
	const BLOCK = /^(block|flex|grid|list-item|table|table-row|flow-root)$/;
	const ROBOT = /captcha|turnstile|arkoselabs|not-a-robot/i;

	const clean = (text) => (text || "").replace(/\s+/g, " ").trim();
	const cut = (text, most) => (text.length > most ? text.slice(0, most - 1) + "…" : text);

	// What nobody can see is not told: a hidden text is a favourite place for a trick.
	const isSeen = (element) => {
		const style = getComputedStyle(element);
		if (style.display === "none" || style.visibility !== "visible" || Number(style.opacity) < 0.1) return style.display === "contents";
		const box = element.getBoundingClientRect();
		return style.display === "contents" || box.width * box.height > 4 || element.childElementCount > 0;
	};

	// A label around a list would otherwise name every choice in it.
	const wordsOf = (node) =>
		node.nodeType === Node.TEXT_NODE ? node.textContent
		: /^(SELECT|TEXTAREA|BUTTON|SCRIPT|STYLE)$/.test(node.tagName || "") ? ""
		: [...node.childNodes].map(wordsOf).join(" ");

	const labelOf = (element) => {
		const by = element.getAttribute("aria-labelledby");
		const labelled = by && by.split(/\s+/).map((id) => element.ownerDocument.getElementById(id)?.innerText || "").join(" ");
		const isField = /^(INPUT|SELECT|TEXTAREA)$/.test(element.tagName);
		const own =
			isField ?
				(element.labels?.[0] && clean(wordsOf(element.labels[0]))) || element.placeholder ||
				(/^(submit|button|reset)$/.test(element.type) ? element.value : "") || element.alt
			:	clean(element.innerText) || element.querySelector("img[alt]")?.alt;
		const text = clean(element.getAttribute("aria-label") || labelled || own || element.title || element.name || "");
		return cut(text, 90);
	};

	const kindOf = (element) => {
		const role = element.getAttribute("role");
		const tag = element.tagName;
		if (tag === "SELECT") return "list";
		if (tag === "TEXTAREA" || element.isContentEditable) return "text box";
		if (tag === "INPUT") {
			const type = (element.type || "text").toLowerCase();
			if (type === "hidden") return null;
			if (/^(submit|button|reset|image)$/.test(type)) return "button";
			if (/^(checkbox|radio)$/.test(type)) return type === "radio" ? "choice" : "checkbox";
			return type === "file" ? "file" : "text box";
		}
		if (role && ROLES.test(role)) {
			if (role === "combobox" || role === "searchbox" || role === "textbox" || role === "spinbutton") return "text box";
			return role === "checkbox" || role === "switch" ? "checkbox" : role === "radio" ? "choice" : role === "link" ? "link" : "button";
		}
		if (tag === "A" && element.hasAttribute("href")) return "link";
		if (tag === "BUTTON" || tag === "SUMMARY" || element.hasAttribute("onclick")) return "button";
		// Many sites make buttons of anything, and say so only with the pointer.
		if (getComputedStyle(element).cursor === "pointer") {
			const above = element.parentElement;
			if (!above || getComputedStyle(above).cursor !== "pointer") return "button";
		}
		return null;
	};

	// A card's MM/YY is in the DD/MM/YYYY of a journey too.
	const isPart = (text) =>
		/card.?(number|no\b)|cardnumber|\bcvv\b|\bcvc\b|security code|expiry|mm ?\/ ?yy/i.test(text.replace(/dd ?\/ ?mm ?\/ ?yy/gi, ""));
	const facts = (element) => {
		const form = element.form || element.closest?.("form");
		const fields = form ? [...form.querySelectorAll("input")] : [];
		const tag = element.tagName;
		return {
			kind: kindOf(element) || "button",
			label: labelOf(element),
			input: tag === "INPUT" ? element.type.toLowerCase() : "",
			autocomplete: (element.getAttribute("autocomplete") || "").toLowerCase(),
			name: cut(`${element.name || ""} ${element.id || ""}`.trim(), 80),
			submits:
				(tag === "BUTTON" && !!form && (element.type || "submit") === "submit") ||
				(tag === "INPUT" && /^(submit|image)$/.test(element.type)),
			form_gets: !form || (form.method || "get").toLowerCase() === "get",
			form_password: fields.some((field) => field.type === "password"),
			form_card: fields.some((field) => /^cc-/.test(field.autocomplete || "") || isPart(`${field.name} ${field.id} ${field.placeholder}`)),
			href: tag === "A" ? cut(element.href || "", 300) : "",
			leaves: tag === "A" && /^https?:$/.test(element.protocol) && element.host !== location.host,
		};
	};

	const isRobotCheck = () =>
		[...document.querySelectorAll("iframe, [class*=captcha], [id*=captcha], img[alt*=captcha i], input[name*=captcha i], input[placeholder*=captcha i]")].some(
			(element) => ROBOT.test(`${element.src || ""} ${element.className} ${element.id} ${element.alt || ""} ${element.name || ""} ${element.placeholder || ""}`) && element.getClientRects().length > 0 && element.getBoundingClientRect().height > 20,
		);

	// Where a card is asked for, here or in the frame of a payment service.
	const isPaying = () =>
		[...document.querySelectorAll("input, iframe")].some(
			(element) =>
				(element.autocomplete === "cc-number" ||
					/\bcvv\b|\bcvc\b|card (payment|number) input|payment input/i.test(
						`${labelOf(element)} ${element.name} ${element.id} ${element.placeholder || ""} ${element.title}`,
					)) &&
				element.getBoundingClientRect().height > 10,
		);

	const look = () => {
		const things = [];
		const out = [];
		let line = "";
		const flush = () => {
			const text = clean(line);
			if (text) out.push(text);
			line = "";
		};
		const tell = (element, kind) => {
			const number = things.push(element);
			const label = labelOf(element);
			let state = "";
			if (kind === "text box") {
				const isSecret = element.type === "password";
				const value = isSecret ? (element.value ? "•••" : "") : clean(element.value ?? element.innerText);
				const wanted = element.type === "date" ? "YYYY-MM-DD" : clean(element.placeholder);
				state =
					value && value !== label ? ` = "${cut(value, 60)}"`
					: wanted && wanted !== label ? ` like ${cut(wanted, 40)}`
					: "";
			} else if (kind === "list") {
				const options = [...element.options].map((option) => clean(option.text)).filter(Boolean);
				state = ` = "${cut(clean(element.selectedOptions[0]?.text), 40)}" of ${cut(options.slice(0, 12).join(" / "), 220)}`;
			} else if (kind === "checkbox" || kind === "choice") {
				state = (element.checked ?? element.getAttribute("aria-checked") === "true") ? " (on)" : " (off)";
			}
			if (element.disabled || element.getAttribute("aria-disabled") === "true") state += " (not available)";
			line += ` [${number} ${kind} "${label}"${state}] `;
		};
		const walk = (node) => {
			if (things.length > 600 || out.length > 3000) return;
			if (node.nodeType === Node.TEXT_NODE) {
				line += node.textContent;
				return;
			}
			if (node.nodeType !== Node.ELEMENT_NODE || SKIP.has(node.tagName.toUpperCase()) || !isSeen(node)) return;
			if (node.getAttribute("aria-hidden") === "true") return;
			const isBlock = BLOCK.test(getComputedStyle(node).display);
			if (isBlock) flush();
			if (node.tagName === "IFRAME") {
				let inside = null;
				try {
					inside = node.contentDocument?.body;
				} catch {}
				if (inside) walk(inside);
				else if (node.getBoundingClientRect().height > 40) line += ` (a part from another site that cannot be read here) `;
				return;
			}
			const kind = kindOf(node);
			const inner = kind && kind !== "list" && node.querySelector?.("a[href], button, input, select, textarea");
			if (kind && !inner) tell(node, kind);
			else for (const child of (node.shadowRoot || node).childNodes) walk(child);
			if (node.tagName === "TD" || node.tagName === "TH") line += " | ";
			if (isBlock) flush();
		};
		const dialogs = [...document.querySelectorAll("dialog[open], [role=dialog], [role=alertdialog], [aria-modal=true]")].filter(
			(element) => isSeen(element) && element.getBoundingClientRect().height > 60,
		);
		const top = dialogs.at(-1);
		walk(top || document.body);
		flush();
		window.__loudioThings = things;
		return { text: out.join("\n"), dialog: !!top, robot: isRobotCheck(), pays: isPaying() };
	};

	const thing = (number) => {
		const element = (window.__loudioThings || [])[number - 1];
		return element && element.isConnected && isSeen(element) ? element : null;
	};

	// Loudio's own cursor. It shows what Loudio is about to use; the person's
	// mouse is never moved.
	const cursor = () => {
		if (window.__loudioCursor) return window.__loudioCursor;
		const host = document.createElement("loudio-cursor");
		host.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483646;pointer-events:none;transition:opacity .35s;opacity:0";
		const root = host.attachShadow({ mode: "closed" });
		const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
		const part = (css) => {
			const element = document.createElement("div");
			element.style.cssText = css;
			root.append(element);
			return element;
		};
		part("position:absolute;inset:0;box-shadow:inset 0 0 0 2px rgba(0,183,255,.75),inset 0 0 26px rgba(0,140,255,.45)");
		const ring = part("position:absolute;width:34px;height:34px;margin:-17px 0 0 -17px;border:2px solid #00c8ff;border-radius:50%;opacity:0");
		const arrow = part(`position:absolute;left:0;top:0;filter:drop-shadow(0 0 5px rgba(0,200,255,.95)) drop-shadow(0 0 14px rgba(0,120,255,.7));${still ? "" : "transition:transform .38s cubic-bezier(.2,.8,.2,1)"}`);
		const NS = "http://www.w3.org/2000/svg";
		const svg = document.createElementNS(NS, "svg");
		for (const [key, value] of Object.entries({ width: 24, height: 28, viewBox: "0 0 24 28" })) svg.setAttribute(key, value);
		const shape = document.createElementNS(NS, "path");
		for (const [key, value] of Object.entries({ d: "M3 2 L3 21 L8.2 16.4 L11.8 24.6 L15.4 23 L11.9 15 L19 14.6 Z", fill: "#0a84ff", stroke: "#dff6ff", "stroke-width": 1.6, "stroke-linejoin": "round" })) shape.setAttribute(key, value);
		svg.append(shape);
		arrow.append(svg);
		const name = document.createElement("div");
		name.textContent = "Loudio";
		name.style.cssText = "position:absolute;left:19px;top:20px;padding:1px 7px;border-radius:9px;background:#0a84ff;color:#fff;font:600 11px/1.5 system-ui,sans-serif";
		arrow.append(name);
		document.documentElement.append(host);
		let hiding = 0;
		let at = [innerWidth / 2, innerHeight / 2];
		arrow.style.transform = `translate(${at[0]}px,${at[1]}px)`;
		window.__loudioCursor = {
			moveTo(element) {
				const box = element.getBoundingClientRect();
				at = [box.left + Math.min(box.width / 2, 120), box.top + box.height / 2];
				host.style.opacity = "1";
				arrow.getBoundingClientRect();
				arrow.style.transform = `translate(${at[0] - 3}px,${at[1] - 2}px)`;
				clearTimeout(hiding);
				hiding = setTimeout(() => this.rest(), 8000);
			},
			press() {
				ring.style.left = `${at[0]}px`;
				ring.style.top = `${at[1]}px`;
				ring.animate?.([{ opacity: 1, transform: "scale(.3)" }, { opacity: 0, transform: "scale(1.5)" }], { duration: 420, easing: "ease-out" });
			},
			rest() {
				clearTimeout(hiding);
				host.style.opacity = "0";
			},
		};
		return window.__loudioCursor;
	};

	const setValue = (element, text) => {
		element.focus();
		if (element.isContentEditable) {
			element.textContent = text;
		} else {
			const owner = element.tagName === "TEXTAREA" ? HTMLTextAreaElement : HTMLInputElement;
			Object.getOwnPropertyDescriptor(owner.prototype, "value").set.call(element, text);
		}
		for (const kind of ["input", "change"]) element.dispatchEvent(new Event(kind, { bubbles: true }));
		element.dispatchEvent(new KeyboardEvent("keyup", { bubbles: true, key: text.at(-1) || "Backspace" }));
	};

	const run = () => {
		if (ask.do === "state") return { ready: document.readyState === "complete", url: location.href, title: document.title };
		if (ask.do === "notes") return window.__loudioNotes?.take() || { sent: false, count: 0 };
		if (ask.do === "rest") {
			window.__loudioCursor?.rest();
			return { done: true };
		}
		if (ask.do === "look") return { ...look(), url: location.href, title: cut(clean(document.title), 120) };
		const element = thing(ask.number);
		if (!element) return { gone: true };
		if (ask.do === "facts") return { ...facts(element), robot: isRobotCheck() };
		// Between the OK and now the page may have put something else there.
		if (labelOf(element) !== ask.label) return { gone: true };
		if (ask.do === "aim") {
			element.scrollIntoView({ block: "center", behavior: "instant" });
			cursor().moveTo(element);
			return { done: true };
		}
		cursor().press();
		if (ask.do === "click") {
			element.click();
			return { done: true };
		}
		if (ask.do === "fill") {
			setValue(element, ask.text);
			return { done: true };
		}
		if (ask.do === "choose" && element.tagName === "SELECT") {
			const wanted = clean(ask.text).toLowerCase();
			const options = [...element.options];
			const option = options.find((one) => clean(one.text).toLowerCase() === wanted) || options.find((one) => clean(one.text).toLowerCase().includes(wanted));
			if (!option) return { missing: true };
			element.value = option.value;
			for (const kind of ["input", "change"]) element.dispatchEvent(new Event(kind, { bubbles: true }));
			return { done: true };
		}
		return { missing: true };
	};

	try {
		return JSON.stringify(run());
	} catch (error) {
		return JSON.stringify({ error: String(error).slice(0, 200) });
	}
})();
