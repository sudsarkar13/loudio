let shared: AudioContext | undefined;
// A player can be connected to Web Audio once only, and then plays through it.
const sources = new WeakMap<HTMLAudioElement, MediaElementAudioSourceNode>();

/**
 * Plays a note's recording with both sides in both ears. The kept file has your
 * voice on the left and the call on the right, which telling speakers apart
 * needs, but which is hard to listen to.
 *
 * A ref callback: returns what undoes it when the player goes away.
 */
export function playInBothEars(player: HTMLAudioElement | null): (() => void) | undefined {
	if (!player) return undefined;
	try {
		shared ??= new AudioContext();
		const context = shared;
		let source = sources.get(player);
		if (!source) {
			source = context.createMediaElementSource(player);
			sources.set(player, source);
		}
		const sides = context.createChannelSplitter(2);
		// One channel, so the two sides are added together; the speakers then
		// get it in both ears.
		const mix = context.createGain();
		mix.channelCount = 1;
		mix.channelCountMode = "explicit";
		source.connect(sides);
		sides.connect(mix, 0);
		sides.connect(mix, 1);
		mix.connect(context.destination);

		const resume = () => void context.resume();
		player.addEventListener("play", resume);
		return () => {
			player.removeEventListener("play", resume);
			source.disconnect();
			mix.disconnect();
		};
	} catch {
		// Without Web Audio it plays as recorded.
		return undefined;
	}
}
