import messages from "../i18n/messages/zh-CN.json" with { type: "json" };

export type CommandErrorCode = keyof typeof messages.errors;
export type CommandErrorPayload = { code: CommandErrorCode };

/** IPC 只接受当前错误协议；旧字符串、message 和未知错误码均属于协议错误。 */
export function parseCommandError(error: unknown): CommandErrorPayload {
  if (typeof error !== "object" || error === null || Array.isArray(error)
    || Object.keys(error).length !== 1 || !("code" in error)
    || typeof error.code !== "string" || !Object.hasOwn(messages.errors, error.code)) {
    throw new TypeError("Invalid desktop command error payload");
  }
  return { code: error.code as CommandErrorCode };
}
