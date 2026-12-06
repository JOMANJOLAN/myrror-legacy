// 界面尺寸统一维护；用户偏好单独保存在本机。
export const UI = {
  sidebar: {
    defaultWidth: 248,
    minWidth: 200,
    collapsedWidth: 0,
    maxRatio: 0.5,
    keyboardStep: 16,
    animationMs: 220,
  },
  editor: { minHeight: 36, maxHeight: 180 },
  chat: { followThreshold: 100, loadThreshold: 120, pageSize: 20 },
} as const;

type UiPreferences = { sidebarWidth: number; collapsed: boolean };
const preferenceKey = "myrror.ui.preferences";

export function readUiPreferences(): UiPreferences {
  const defaults = { sidebarWidth: UI.sidebar.defaultWidth, collapsed: false };
  try {
    const value = JSON.parse(localStorage.getItem(preferenceKey) ?? "null");
    if (!value || typeof value !== "object") return defaults;
    return {
      sidebarWidth:
        typeof value.sidebarWidth === "number" &&
          Number.isFinite(value.sidebarWidth)
          ? Math.max(UI.sidebar.minWidth, value.sidebarWidth)
          : defaults.sidebarWidth,
      collapsed: typeof value.collapsed === "boolean" ? value.collapsed : false,
    };
  } catch {
    return defaults;
  }
}

export function saveUiPreferences(value: UiPreferences): void {
  try {
    localStorage.setItem(preferenceKey, JSON.stringify(value));
  } catch {
    // 偏好写入不可用时，当前窗口仍可正常操作。
  }
}
