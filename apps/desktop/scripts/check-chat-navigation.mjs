import assert from "node:assert/strict";
import { buildRailTurns } from "../src/lib/chat/rail-turns.ts";
const pair = [{ role: "user", content: "Again" }, { role: "assistant", content: "Yes" }];
const turns = buildRailTurns([...pair, ...pair]);
assert.equal(new Set(turns.map(turn => turn.key)).size, turns.length, "Repeated turns need distinct DOM identities");
const prepended = buildRailTurns([...pair, ...pair, ...pair]);
assert.deepEqual(prepended.slice(1).map(turn => turn.key), turns.map(turn => turn.key), "Prepending repeated turns keeps existing identities");
assert.deepEqual(prepended.map(turn => turn.index), [0, 2, 4]);
assert.equal(buildRailTurns([{ role: "assistant", content: "continued" }])[0].answer, "continued");
console.log("Chat navigation regression checks passed");

// Run the actual component script with explicit rune/effect shims and a synthetic viewport.
// This checks async visibility boundaries without opening the app or a browser.
import fs from "node:fs";
import ts from "typescript";
const source = fs.readFileSync(new URL("../src/lib/components/ChatThread.svelte", import.meta.url), "utf8");
const script = ts.transpile(source.match(/<script[^>]*>([\s\S]*?)<\/script>/)[1], { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext })
  .replace(/import[\s\S]*?from\s+["'][^"']+["'];/g, "");
function threadHarness(active, load) {
  const effects = [], ticks = []; let loads = 0;
  const services = {
    $props: () => ({ active, messages: pair, pending: [], hasOlder: true, busy: false, viewKey: "chat", onLoadOlder: async beforePrepend => { loads++; return load ? load(beforePrepend) : { added: 0 }; } }),
    $state: value => value, $derived: value => value, $effect: run => effects.push(run), untrack: run => run(),
    tick: () => new Promise(resolve => ticks.push(resolve)), t: () => "", buildRailTurns,
    UI: { chat: { followThreshold: 100, loadThreshold: 120 } },
  };
  const scope = new Proxy(services, { has: () => true, get: (target, key) => key === Symbol.unscopables ? undefined : key in target ? target[key] : globalThis[key] ?? (() => {}) });
  const thread = Function("scope", `with (scope) { ${script}; return { setActive(value) { active = value; }, setViewport(value) { viewport = value; }, maybeLoadOlder }; }`)(scope);
  const viewport = { scrollHeight: 100, clientHeight: 200, scrollTop: 17 };
  thread.setViewport(viewport);
  return { ...thread, viewport, runEffects: () => effects.forEach(run => run()), flush: async () => { ticks.splice(0).forEach(resolve => resolve()); await Promise.resolve(); await Promise.resolve(); }, get loads() { return loads; } };
}
const hidden = threadHarness(false);
hidden.runEffects(); await hidden.flush(); await hidden.maybeLoadOlder();
assert.equal(hidden.loads, 0, "Hidden settings/library views cannot start history requests");
assert.equal(hidden.viewport.scrollTop, 17, "Hidden views must preserve their saved scroll position");
const hiding = threadHarness(true);
hiding.runEffects(); hiding.setActive(false); await hiding.flush();
assert.equal(hiding.loads, 0, "A view hidden while tick is pending must not fetch history");
assert.equal(hiding.viewport.scrollTop, 17, "A view hidden while tick is pending must not jump to the bottom");
let finish;
const inFlight = threadHarness(true, async beforePrepend => {
  await new Promise(resolve => { finish = resolve; });
  beforePrepend();
  return { added: 1 };
});
const loading = inFlight.maybeLoadOlder();
inFlight.setActive(false); inFlight.viewport.scrollHeight = 300; finish();
await new Promise(resolve => setImmediate(resolve)); await inFlight.flush(); await loading;
assert.equal(inFlight.viewport.scrollTop, 17, "A history response arriving while hidden cannot restore an anchor");
console.log("Hidden chat navigation checks passed");
