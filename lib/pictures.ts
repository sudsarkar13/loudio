/** The longest side of a picture that is kept. */
const LONGEST = 1600;
const QUALITY = 0.85;

/** The part of a `data:` address after "base64,". */
export const asBase64 = (address: string): string => address.slice(address.indexOf(",") + 1);

/** Not by `fetch`: the window's rules allow no `data:` address there. */
export const pngFrom = (base64: string): File =>
	new File([Uint8Array.from(atob(base64), (letter) => letter.charCodeAt(0))], "picture.png", { type: "image/png" });

/**
 * A picture as a smaller JPEG, as a `data:` address. Drawn anew, so the place
 * and camera details a photo holds are left behind.
 */
export async function shrinkPicture(file: Blob): Promise<string> {
	const picture = await createImageBitmap(file);
	const scale = Math.min(1, LONGEST / Math.max(picture.width, picture.height));
	const canvas = document.createElement("canvas");
	canvas.width = Math.max(1, Math.round(picture.width * scale));
	canvas.height = Math.max(1, Math.round(picture.height * scale));
	const drawing = canvas.getContext("2d");
	if (!drawing) throw new Error("That picture could not be read.");
	// A JPEG has no see-through parts: they would turn black.
	drawing.fillStyle = "#fff";
	drawing.fillRect(0, 0, canvas.width, canvas.height);
	drawing.drawImage(picture, 0, 0, canvas.width, canvas.height);
	picture.close();
	return canvas.toDataURL("image/jpeg", QUALITY);
}
