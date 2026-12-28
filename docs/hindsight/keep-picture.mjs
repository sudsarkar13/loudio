// Turns the pictures that testers' Loudio sends as text into real files.
//
// A comment on one fixed issue ("Pictures on their way") holds a part of a picture:
//   <!-- loudio-picture <32 hex digits> <part>/<parts>
//   <base64>
//   -->
// or asks for one to be removed:
//   <!-- loudio-picture <32 hex digits> remove -->
//
// It does not go by the comment that started it but reads them all, so a run that GitHub
// skips loses nothing. Comments are by anyone: they are only ever read as data.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const MAX_PARTS = 6;
const MAX_PART = 64_000;
const HOUR = 60 * 60 * 1000;
const HEAD = /^<!-- loudio-picture ([0-9a-f]{32}) (?:([1-9])\/([1-9])|(remove))(?:\n([A-Za-z0-9+/=]+)\n| )-->$/;

export function read(body) {
	const found = typeof body === "string" && body.length < MAX_PART + 200 ? HEAD.exec(body.replaceAll("\r\n", "\n").trim()) : null;
	if (!found) return null;
	const [, id, part, parts, remove, text] = found;
	if (remove) return text ? null : { id, remove: true };
	if (!text || +parts > MAX_PARTS || +part > +parts) return null;
	return { id, part: +part, parts: +parts, text };
}

/** The picture without where and with what it was taken, or null when it is no JPEG. */
export function cleanJpeg(bytes) {
	if (bytes.length < 4 || bytes.readUInt16BE(0) !== 0xffd8 || bytes.readUInt16BE(bytes.length - 2) !== 0xffd9) return null;
	const kept = [bytes.subarray(0, 2)];
	let at = 2;
	while (at + 4 <= bytes.length) {
		if (bytes[at] !== 0xff) return null;
		const kind = bytes[at + 1];
		if (kind === 0xda) return Buffer.concat([...kept, bytes.subarray(at)]);
		const end = at + 2 + bytes.readUInt16BE(at + 2);
		if (end <= at + 3 || end > bytes.length) return null;
		// Notes of cameras and programs are APP1 to APP13, APP15 and COM.
		const isNote = (kind >= 0xe1 && kind <= 0xef && kind !== 0xee) || kind === 0xfe;
		if (!isNote) kept.push(bytes.subarray(at, end));
		at = end;
	}
	return null;
}

/** What to save, what to remove and which comments are done with. */
export function sort(comments, senders, now = Date.now()) {
	const files = new Map();
	const removed = new Set();
	const done = [];
	const groups = new Map();
	for (const { id: comment, user, body, created_at } of comments) {
		const note = senders.includes(user?.login) ? read(body) : null;
		if (!note) {
			done.push(comment);
			continue;
		}
		// The sender is part of the name, so nobody can replace or remove another's.
		const name = `${user.id}-${note.id}.jpg`;
		if (note.remove) {
			removed.add(name);
			done.push(comment);
			continue;
		}
		const group = groups.get(name) ?? { parts: note.parts, texts: new Map(), comments: [], last: 0 };
		if (note.parts === group.parts) group.texts.set(note.part, note.text);
		group.comments.push(comment);
		group.last = Math.max(group.last, Date.parse(created_at));
		groups.set(name, group);
	}
	for (const [name, group] of groups) {
		if (group.texts.size === group.parts) {
			const text = Array.from({ length: group.parts }, (_, i) => group.texts.get(i + 1)).join("");
			const picture = cleanJpeg(Buffer.from(text, "base64"));
			if (picture) files.set(name, picture);
			done.push(...group.comments);
		} else if (removed.has(name) || now - group.last > HOUR) {
			// The rest never came.
			done.push(...group.comments);
		}
	}
	for (const name of removed) files.delete(name);
	return { files, removed, done };
}

/** Saves to the branch as its only commit, so a removed picture is in no history. */
export function save(remote, files, removed, branch = "pictures") {
	const folder = mkdtempSync(join(tmpdir(), "pictures-"));
	const git = (...args) => execFileSync("git", ["-C", folder, ...args], { stdio: ["ignore", "pipe", "pipe"] }).toString().trim();
	try {
		git("init", "-q");
		const has = git("ls-remote", remote, `refs/heads/${branch}`);
		if (has) {
			git("fetch", "-q", "--depth=1", remote, branch);
			git("checkout", "-q", "FETCH_HEAD");
		}
		git("checkout", "-q", "--orphan", "new");
		mkdirSync(folder, { recursive: true });
		for (const [name, bytes] of files) writeFileSync(join(folder, name), bytes);
		for (const name of removed) rmSync(join(folder, name), { force: true });
		writeFileSync(join(folder, "README.md"), "Pictures from Loudio's testers, shown in the issues. Kept by the Pictures workflow.\n");
		git("add", "-A");
		git("-c", "user.name=github-actions[bot]", "-c", "user.email=41898282+github-actions[bot]@users.noreply.github.com", "commit", "-q", "-m", "Pictures from the testers");
		git("push", "-q", "--force", remote, `HEAD:refs/heads/${branch}`);
	} finally {
		rmSync(folder, { recursive: true, force: true });
	}
}

export async function run({ api, repo, issue, senders, token, remote }) {
	const call = async (path, method = "GET") => {
		const answer = await fetch(`${api}/repos/${repo}${path}`, {
			method,
			headers: { accept: "application/vnd.github+json", authorization: `Bearer ${token}` },
		});
		// Deleted already is as good.
		if (!answer.ok && !(method === "DELETE" && answer.status === 404)) throw new Error(`${method} ${path}: ${answer.status}`);
		return method === "GET" ? answer.json() : null;
	};
	const comments = [];
	for (let page = 1; ; page++) {
		const some = await call(`/issues/${issue}/comments?per_page=100&page=${page}`);
		comments.push(...some);
		if (some.length < 100) break;
	}
	const { files, removed, done } = sort(comments, senders);
	// Saved first: if that fails, the parts are still there for the next run.
	if (files.size || removed.size) save(remote, files, removed);
	for (const id of done) await call(`/issues/comments/${id}`, "DELETE");
	console.log(`${files.size} saved, ${removed.size} removed, ${done.length} comments cleared`);
}

if (process.env.PICTURES_ISSUE) {
	const { GITHUB_API_URL: api, GITHUB_REPOSITORY: repo, GITHUB_TOKEN: token, PICTURES_ISSUE: issue } = process.env;
	const senders = JSON.parse(process.env.PICTURE_SENDERS || "[]");
	const remote = process.env.PICTURES_REMOTE ?? `https://x-access-token:${token}@github.com/${repo}.git`;
	await run({ api, repo, issue, senders, token, remote });
}
