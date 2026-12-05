import { formatLocalizedMessage, type MessageValues } from "./formatter";
import { addMessages, init, locale as runtimeLocale, dictionary } from "svelte-i18n";
import { get } from "svelte/store";
import type { UiLocale } from "$lib/types";
import zh from "./messages/zh-CN.json";
import en from "./messages/en.json";

type LeafPaths<T> = {
  [K in keyof T & string]: T[K] extends string ? K : `${K}.${LeafPaths<T[K]>}`;
}[keyof T & string];
export type MessageKey = LeafPaths<typeof zh>;
export { type MessageValues } from "./formatter";
export type UiMessage = { messageKey: MessageKey; values?: MessageValues };

export function isUiLocale(value: unknown): value is UiLocale {
  return value === "system" || value === "zh-CN" || value === "en";
}

function resolveLocale(preference: UiLocale): "zh-CN" | "en" {
  if (preference !== "system") return preference;
  if (typeof navigator !== "undefined") {
    for (const candidate of navigator.languages) {
      if (candidate.toLowerCase().startsWith("zh")) return "zh-CN";
      if (candidate.toLowerCase().startsWith("en")) return "en";
    }
  }
  return "zh-CN";
}

let initial: UiLocale = "system";
try {
  if (typeof localStorage !== "undefined") {
    const cached = localStorage.getItem("myrror.ui.locale");
    if (isUiLocale(cached)) initial = cached;
  }
} catch {
  // 缓存仅减少启动时的语言闪烁，禁用本地存储不影响应用启动。
}

export const language = $state({ preference: initial, locale: resolveLocale(initial) });
addMessages("zh-CN", zh);
addMessages("en", en);
init({ fallbackLocale: "zh-CN", initialLocale: language.locale });

export function applyLocale(preference: UiLocale): void {
  language.preference = preference;
  language.locale = resolveLocale(preference);
  runtimeLocale.set(language.locale);
  try {
    if (typeof localStorage !== "undefined") localStorage.setItem("myrror.ui.locale", preference);
  } catch {
    // 桌面持久化以 app.json 为准，不因缓存失败回滚已保存的语言。
  }
}

export function hasMessage(key: string): key is MessageKey {
  let current: unknown = zh;
  for (const segment of key.split(".")) {
    if (current === null || typeof current !== "object" || !(segment in current)) return false;
    current = (current as Record<string, unknown>)[segment];
  }
  return typeof current === "string";
}

export function t(key: MessageKey, values?: MessageValues): string {
  // 显式读取 rune 状态，使组件表达式和派生提示随语言变化重新计算。
  const activeLocale = language.locale;
  const catalogs = get(dictionary);
  const read = (catalog: unknown): unknown => key.split(".").reduce<unknown>((current, segment) =>
    current !== null && typeof current === "object" ? (current as Record<string, unknown>)[segment] : undefined, catalog);
  const text = read(catalogs[activeLocale]) ?? read(catalogs["zh-CN"]);
  return formatLocalizedMessage(typeof text === "string" ? text : key, activeLocale, values);
}

export function message(messageKey: MessageKey, values?: MessageValues): UiMessage {
  return { messageKey, values };
}
