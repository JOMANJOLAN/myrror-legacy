import assert from "node:assert/strict";
import fs from "node:fs";
import { addMessages, init, format } from "svelte-i18n";
import { get } from "svelte/store";
import { formatLocalizedMessage } from "../src/lib/i18n/formatter.ts";

const read = locale => JSON.parse(fs.readFileSync(new URL(`../src/lib/i18n/messages/${locale}.json`, import.meta.url), "utf8"));
const flatten = (value, prefix = "") => Object.fromEntries(Object.entries(value).flatMap(([key, entry]) => {
  const path = prefix ? `${prefix}.${key}` : key;
  return typeof entry === "string" ? [[path, entry]] : Object.entries(flatten(entry, path));
}));
const zh = read("zh-CN"), en = read("en");
const source = flatten(zh), target = flatten(en);
assert.deepEqual(Object.keys(source).sort(), Object.keys(target).sort(), "Locale message keys differ");
const parameters = text => [...new Set([...text.matchAll(/\{([a-zA-Z][a-zA-Z0-9_]*)(?=\s*[,}])/gu)].map(match => match[1]))].sort();
addMessages("zh-CN", zh); addMessages("en", en);
init({ fallbackLocale: "zh-CN", initialLocale: "zh-CN" });
for (const [key, text] of Object.entries(source)) {
  assert.ok(text.trim() && target[key].trim(), `Empty locale message: ${key}`);
  assert.deepEqual(parameters(text), parameters(target[key]), `Message parameters differ: ${key}`);
  const values = Object.fromEntries(parameters(text).map(name => [name, name === "name" ? "Example" : 2]));
  for (const locale of ["zh-CN", "en"]) {
    const result = formatLocalizedMessage(locale === "en" ? target[key] : text, locale, values);
    assert.notEqual(result, key, `Message failed to format: ${locale}:${key}`);
  }
}
assert.equal(formatLocalizedMessage(target["chat.usage"], "en", { steps: 1, tokens: 12 }), "1 step · 12 tokens");
assert.equal(formatLocalizedMessage(target["chat.usage"], "en", { steps: 2, tokens: 12 }), "2 steps · 12 tokens");


const shared = "{count, plural, one {one} other {other}}";
assert.equal(formatLocalizedMessage(shared, "zh-CN", { count: 1 }), "other");
assert.equal(formatLocalizedMessage(shared, "en", { count: 1 }), "one");
assert.equal(formatLocalizedMessage(shared, "zh-CN", { count: 1 }), "other");

console.log(`i18n check passed: ${Object.keys(source).length} messages, matching keys and parameters, both locales and plurals.`);
