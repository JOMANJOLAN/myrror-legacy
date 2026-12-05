import { hasMessage, t, type MessageValues } from "$lib/i18n/catalog.svelte";
import { parseCommandError } from "./error-protocol";

export type { CommandErrorPayload } from "./error-protocol";

/** 在渲染时翻译；本地 UI 描述与 IPC 错误码都不保存旧语言的显示字符串。 */
export function desktopErrorMessage(error: unknown): string {
  if (error === null || error === undefined || error === "") return "";
  if (typeof error === "object" && "messageKey" in error && typeof error.messageKey === "string" && hasMessage(error.messageKey)) {
    const values = "values" in error ? error.values as MessageValues | undefined : undefined;
    return t(error.messageKey, values);
  }
  const { code } = parseCommandError(error);
  return t(`errors.${code}`);
}
