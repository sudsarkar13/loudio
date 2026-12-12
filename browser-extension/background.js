// Hands what the Meet tab sees to Loudio on this computer. Loudio listens only
// while it is taking notes; the rest of the time nothing is there to answer.
const LOUDIO = "http://127.0.0.1:47823/meet";

async function send(seen) {
	try {
		const answer = await fetch(LOUDIO, {
			method: "POST",
			headers: { "Content-Type": "application/json" },
			body: JSON.stringify(seen),
		});
		return answer.ok;
	} catch {
		return false;
	}
}

chrome.runtime.onMessage.addListener((seen, sender, reply) => {
	const tabId = sender.tab?.id;
	if (sender.id !== chrome.runtime.id || tabId === undefined) return false;
	void send(seen).then((taken) => {
		void chrome.action.setBadgeText({ tabId, text: taken ? "ON" : "" });
		void chrome.action.setTitle({
			tabId,
			title: taken ? "Loudio is taking notes with names" : "Loudio is not taking notes",
		});
		reply({ taken });
	});
	// The reply comes later.
	return true;
});
