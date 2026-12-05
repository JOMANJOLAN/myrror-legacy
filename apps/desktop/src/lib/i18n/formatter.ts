import { IntlMessageFormat } from "intl-messageformat";

export type MessageValues = Record<string, string | number | Date>;
const cache = new Map<string, IntlMessageFormat>();

/** 按语言和内容缓存，避免同一 ICU 文案在不同语言间复用错误的复数/数字规则。 */
export function formatLocalizedMessage(text: string, locale: string, values?: MessageValues): string {
  const key = JSON.stringify([locale, text]);
  let formatter = cache.get(key);
  if (!formatter) {
    formatter = new IntlMessageFormat(text, locale, undefined, { ignoreTag: true });
    cache.set(key, formatter);
  }
  return String(formatter.format(values ?? {}));
}
