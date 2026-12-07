import assert from "node:assert/strict";
import fs from "node:fs";
import { pathToFileURL } from "node:url";
import { createRequire } from "node:module";
import ts from "typescript";
import { compileModule } from "svelte/compiler";

// Compile the real rune module for Node, substituting only its external services.
const require = createRequire(import.meta.url);
const source = fs.readFileSync(new URL("../src/lib/chat/chat.svelte.ts", import.meta.url), "utf8");
const stripped = ts.transpile(source, { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext });
const injected = stripped.replace(/import[\s\S]*?from\s+["'][^"']+["'];/g, "")
  .replace("export function createChat()", "export function createChat(desktop)");
let compiled = compileModule('const isDesktop = () => true; const UI = { chat: { pageSize: 20 } }; const t = () => ""; const desktopErrorMessage = error => error?.code ?? "";\n' + injected, { generate: "server" }).js.code;
compiled = compiled.replace(/['"']svelte\/internal\/server['"']/g, JSON.stringify(pathToFileURL(require.resolve("svelte/internal/server")).href));
const { createChat } = await import(`data:text/javascript;base64,${Buffer.from(compiled).toString("base64")}`);
const message = content => ({ role: "user", content });
const cursor = row_id => ({ created_at: 1, row_id });
const snapshot = (content, row = 10) => ({ status: { model_id: "test" }, pending: [], history: { messages: [message(content)], cursor: cursor(row), has_more: true } });
const deferred = () => { let resolve, reject; const promise = new Promise((done, fail) => { resolve = done; reject = fail; }); return { promise, resolve, reject }; };
let failed = 0;
async function test(name, run) {
  try { await run(); console.log(`PASS ${name}`); }
  catch (error) { failed++; console.error(`FAIL ${name}: ${error.message}`); }
}
await test("successful send is not restored as unsent when refresh fails", async () => {
  let reads = 0;
  const chat = createChat({ snapshot: async () => { if (reads++) throw { code: "storage" }; return snapshot("past"); }, send: async () => ({ kind: "completed", steps: 1, total_tokens: 1, messages: [message("past"), message("sent")] }) });
  await chat.refresh(); chat.input = "sent"; await chat.send();
  assert.equal(chat.input, "");
  assert.equal(chat.messages.at(-1).content, "sent");
});
await test("old-page responses cannot overwrite a newer snapshot", async () => {
  const older = deferred(); let reads = 0;
  const chat = createChat({ snapshot: async () => reads++ ? snapshot("fresh", 30) : snapshot("past"), historyPage: () => older.promise });
  await chat.refresh(); const request = chat.loadOlder(); await chat.refresh(true);
  older.resolve({ messages: [message("obsolete")], cursor: cursor(1), has_more: false }); await request;
  assert.deepEqual(chat.messages.map(item => item.content), ["fresh"]);
  assert.equal(chat.hasOlder, true);
});
await test("tool-only pages do not strand older visible history", async () => {
  let calls = 0;
  const chat = createChat({ snapshot: async () => snapshot("latest"), historyPage: async () => ++calls === 1 ? { messages: [], cursor: cursor(5), has_more: true } : { messages: [message("older")], cursor: cursor(1), has_more: false } });
  await chat.refresh(); await chat.loadOlder();
  assert.equal(calls, 2);
  assert.deepEqual(chat.messages.map(item => item.content), ["older", "latest"]);
});
await test("initial tool-only pages are skipped before presenting history", async () => {
  const chat = createChat({ snapshot: async () => ({ ...snapshot("unused"), history: { messages: [], cursor: cursor(10), has_more: true } }), historyPage: async () => ({ messages: [message("visible")], cursor: cursor(1), has_more: false }) });
  await chat.refresh();
  assert.deepEqual(chat.messages.map(item => item.content), ["visible"]);
  assert.equal(chat.hasOlder, false);
});
await test("prepend anchor captures the position after waiting for I/O", async () => {
  const older = deferred(); let position = 10; let captured;
  const chat = createChat({ snapshot: async () => snapshot("latest"), historyPage: () => older.promise });
  await chat.refresh();
  const request = chat.loadOlder(() => { captured = position; assert.equal(chat.messages.length, 1); });
  assert.equal(captured, undefined);
  position = 90;
  older.resolve({ messages: [message("older")], cursor: cursor(1), has_more: false });
  await request;
  assert.equal(captured, 90);
});
await test("pagination failures are surfaced without rejecting the scroll handler", async () => {
  const chat = createChat({ snapshot: async () => snapshot("latest"), historyPage: async () => { throw { code: "storage" }; } });
  await chat.refresh();
  assert.deepEqual(await chat.loadOlder(), { added: 0, failed: true });
  assert.equal(chat.loadingOlder, false);
  assert.deepEqual(chat.messages.map(item => item.content), ["latest"]);
});
await test("a stale refresh failure cannot overwrite newer success", async () => {
  const older = deferred(), newer = deferred(); let reads = 0;
  const chat = createChat({ snapshot: () => reads++ ? newer.promise : older.promise });
  const first = chat.refresh(), second = chat.refresh(true);
  newer.resolve(snapshot("fresh")); await second;
  older.reject({ code: "storage" }); await first;
  assert.equal(chat.error, "");
  assert.deepEqual(chat.messages.map(item => item.content), ["fresh"]);
});
await test("a stale refresh cannot clear the current refresh phase", async () => {
  const older = deferred(), newer = deferred(); let reads = 0;
  const chat = createChat({ snapshot: () => reads++ ? newer.promise : older.promise });
  const first = chat.refresh(), second = chat.refresh(true);
  older.reject({ code: "storage" }); await first;
  assert.equal(chat.phase, "initializing");
  newer.resolve(snapshot("fresh")); await second;
  assert.equal(chat.phase, "idle");
});
if (failed) process.exitCode = 1;
