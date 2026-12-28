import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { cleanJpeg, read, run, sort } from "./keep-picture.mjs";

const PART = 64_000;
const part = (tag, body) => Buffer.concat([Buffer.from([0xff, tag]), Buffer.from([(body.length + 2) >> 8, (body.length + 2) & 255]), body]);
const jpeg = (size) => Buffer.concat([Buffer.from([0xff, 0xd8]), part(0xe0, Buffer.from("JFIF\0")), part(0xe1, Buffer.from("Exif\0\0GPS 19.07 72.87")), part(0xfe, Buffer.from("a note")), part(0xda, Buffer.from([1])), randomBytes(size).map((b) => b & 0x7f), Buffer.from([0xff, 0xd9])]);
const newId = () => randomBytes(16).toString("hex");
const cut = (id, bytes) => {
	const text = bytes.toString("base64");
	const parts = Math.ceil(text.length / PART);
	return Array.from({ length: parts }, (_, i) => `<!-- loudio-picture ${id} ${i + 1}/${parts}\n${text.slice(i * PART, (i + 1) * PART)}\n-->`);
};
const ana = { login: "ana", id: 11 }, ben = { login: "ben", id: 22 }, stranger = { login: "stranger", id: 99 };
const now = () => new Date().toISOString();
let n = 0;
const by = (user, body, created_at = now()) => ({ id: ++n, user, body, created_at });

test("whole journey: parts, saved, taken back, gone from the history", async () => {
	const remote = mkdtempSync(join(tmpdir(), "remote-")), git = (...a) => execFileSync("git", ["-C", remote, ...a]);
	git("init", "-q", "--bare");
	let comments = [];
	const server = createServer((q, r) => {
		assert.equal(q.headers.authorization, "Bearer t");
		if (q.method === "DELETE") { comments = comments.filter((c) => c.id !== +q.url.split("/").at(-1)); return r.writeHead(204).end(); }
		const page = +new URL(q.url, "http://x").searchParams.get("page");
		r.end(JSON.stringify(comments.slice((page - 1) * 100, page * 100)));
	}).listen(0, "127.0.0.1");
	await new Promise((r) => server.once("listening", r));
	const go = () => run({ api: `http://127.0.0.1:${server.address().port}`, repo: "o/r", issue: 7, senders: ["ana", "ben"], token: "t", remote });
	const a = newId(), b = newId(), first = process.env.PICTURE ? readFileSync(process.env.PICTURE) : jpeg(110_000), second = jpeg(20_000);
	const bodies = cut(a, first);
	assert.ok(bodies.length > 1 && bodies.every((x) => x.length <= 65_536));

	comments.push(by(ana, bodies[1]));
	await go();
	assert.equal(comments.length, 1, "waits for the rest");
	comments.push(...bodies.filter((_, i) => i !== 1).reverse().map((x) => by(ana, x)), ...cut(b, second).map((x) => by(ben, x)));
	await go();
	assert.equal(comments.length, 0);
	const show = (f) => git("show", `pictures:${f}`);
	assert.deepEqual(show(`11-${a}.jpg`), cleanJpeg(first));
	assert.deepEqual(show(`22-${b}.jpg`), cleanJpeg(second));
	const old = git("rev-parse", "pictures").toString().trim();

	comments.push(by(ben, `<!-- loudio-picture ${a} remove -->`));
	await go();
	assert.ok(show(`11-${a}.jpg`).length, "another tester cannot remove it");
	comments.push(by(ana, `<!-- loudio-picture ${a} remove -->`));
	await go();
	assert.throws(() => show(`11-${a}.jpg`));
	assert.ok(show(`22-${b}.jpg`).length);
	assert.equal(git("rev-list", "--count", "pictures").toString().trim(), "1");
	assert.notEqual(git("rev-parse", "pictures").toString().trim(), old);
	server.close();
	rmSync(remote, { recursive: true });
});

test("camera notes are cut out, other files refused", () => {
	const clean = cleanJpeg(jpeg(500));
	assert.ok(!clean.includes("GPS") && !clean.includes("a note") && clean.includes("JFIF"));
	for (const bad of ["<svg onload=alert(1)>", "", "\xff\xd8", "MZ...."]) assert.equal(cleanJpeg(Buffer.from(bad, "latin1")), null);
	const broken = jpeg(500); broken.writeUInt16BE(60000, 4);
	assert.equal(cleanJpeg(broken), null);
});

test("strangers, wrong shapes and parts that never came", () => {
	const id = newId(), whole = cut(id, jpeg(900))[0];
	assert.equal(sort([by(stranger, whole)], ["ana"]).files.size, 0);
	for (const bad of [whole + "\nrm -rf /", `<!-- loudio-picture ../../x 1/1\nAAAA\n-->`, `<!-- loudio-picture ${id} 3/2\nAAAA\n-->`, `<!-- loudio-picture ${id} 1/9\nAAAA\n-->`, `<!-- loudio-picture ${id} 1/1\n$(id)\n-->`, null, "hello"]) assert.equal(read(bad), null);
	const half = cut(newId(), jpeg(90_000))[0];
	assert.equal(sort([by(ana, half)], ["ana"]).done.length, 0);
	assert.equal(sort([by(ana, half, new Date(Date.now() - 2 * 3600e3).toISOString())], ["ana"]).done.length, 1);
	assert.equal(sort([by(ana, whole.replaceAll("\n", "\r\n"))], ["ana"]).files.size, 1);
});
