import assert from "node:assert/strict";
import { applyProviderPreset } from "../src/lib/settings/provider-preset.ts";
import { formatLocalizedMessage } from "../src/lib/i18n/formatter.ts";

const preset = { type: "deepseek", name: "DeepSeek", url: "https://api.deepseek.com" };
for (const [locale, template] of [["zh-CN", "新供应商 {number}"], ["en", "New provider {number}"]]) {
  const generatedName = formatLocalizedMessage(template, locale, { number: 2 });
  const provider = { name: generatedName, baseUrl: "" };
  // The captured creation label remains valid after changing locale or list order.
  applyProviderPreset(provider, preset, generatedName);
  assert.equal(provider.name, "DeepSeek");
  assert.equal(provider.baseUrl, preset.url);
}
const edited = { name: "My endpoint", baseUrl: "https://custom.example/v1" };
applyProviderPreset(edited, preset, "New provider 2");
assert.deepEqual(edited, { name: "My endpoint", baseUrl: "https://custom.example/v1" });
const loaded = { name: "New provider 2", baseUrl: "" };
applyProviderPreset(loaded, preset, undefined);
assert.equal(loaded.name, "New provider 2");
const unknown = { name: "Custom", baseUrl: "" };
applyProviderPreset(unknown, undefined, "Custom");
assert.deepEqual(unknown, { name: "Custom", baseUrl: "" });
console.log("Provider preset regression checks passed");
