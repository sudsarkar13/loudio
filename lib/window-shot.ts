import { shrinkPicture } from "@/lib/pictures";
import { shootWindow } from "@/lib/tauri/hindsight";

/** Loudio's own words. All other text is covered, so that what a new page shows
 *  is covered too, until it is named here. */
const OWN_WORDS = [
	".app-nav",
	".window-bar",
	// A page's own heading. In Code, a heading can be the name of a project.
	"[data-own-words]",
	".intro-banner",
	".work-tabs",
	".settings-tabs",
	".section-heading h2",
	".setting-group-title",
	".empty-state",
	".label",
	".btn",
].join(",");

const COVER = "#5b6675";

/** Where the window shows words or pictures that can be the person's. */
function privatePlaces(within: Element, except?: Element): DOMRect[] {
	const places: DOMRect[] = [];
	const add = (place: DOMRect) => {
		const isSeen =
			place.width > 0 && place.height > 0 && place.bottom > 0 && place.right > 0 &&
			place.top < window.innerHeight && place.left < window.innerWidth;
		if (isSeen) places.push(place);
	};
	const walker = document.createTreeWalker(within, NodeFilter.SHOW_TEXT);
	const range = document.createRange();
	for (let node = walker.nextNode(); node; node = walker.nextNode()) {
		if (!node.nodeValue?.trim() || node.parentElement?.closest(OWN_WORDS) || except?.contains(node)) continue;
		range.selectNodeContents(node);
		[...range.getClientRects()].forEach(add);
	}
	for (const one of within.querySelectorAll("input, textarea, img, video, canvas, iframe")) {
		if (!one.closest(".app-nav") && !except?.contains(one)) add(one.getBoundingClientRect());
	}
	return places;
}

/**
 * Loudio's window as a small JPEG, as a `data:` address, with everything covered
 * that can be the person's own: chats, dictations, names, files.
 */
export async function takeWindowShot(): Promise<string> {
	const look = () => {
		// What lies behind an open panel must not be covered through it.
		const panel = [...document.querySelectorAll('[role="dialog"][aria-modal="true"]')].at(-1);
		return {
			behind: privatePlaces(document.body, panel),
			panel: panel?.getBoundingClientRect(),
			inPanel: panel ? privatePlaces(panel) : [],
		};
	};
	// Before and after: something may move meanwhile.
	const before = look();
	const png = await shootWindow();
	const after = look();

	// Not by `fetch`: the window's rules allow no `data:` address there.
	const bytes = Uint8Array.from(atob(png), (letter) => letter.charCodeAt(0));
	const picture = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
	const canvas = document.createElement("canvas");
	canvas.width = picture.width;
	canvas.height = picture.height;
	const drawing = canvas.getContext("2d");
	if (!drawing) throw new Error("The picture could not be drawn.");
	// The window is see-through in places.
	drawing.fillStyle = "#0d1117";
	drawing.fillRect(0, 0, canvas.width, canvas.height);
	drawing.drawImage(picture, 0, 0);
	picture.close();
	drawing.scale(canvas.width / window.innerWidth, canvas.height / window.innerHeight);
	drawing.fillStyle = COVER;
	const cover = (places: DOMRect[]) =>
		places.forEach(({ x, y, width, height }) => drawing.fillRect(x - 1, y - 1, width + 2, height + 2));
	for (const { behind, panel, inPanel } of [before, after]) {
		drawing.save();
		if (panel) {
			drawing.beginPath();
			drawing.rect(0, 0, window.innerWidth, window.innerHeight);
			drawing.rect(panel.x, panel.y, panel.width, panel.height);
			drawing.clip("evenodd");
		}
		cover(behind);
		drawing.restore();
		cover(inPanel);
	}
	const covered = await new Promise<Blob | null>((done) => canvas.toBlob(done));
	if (!covered) throw new Error("The picture could not be drawn.");
	return shrinkPicture(covered);
}
