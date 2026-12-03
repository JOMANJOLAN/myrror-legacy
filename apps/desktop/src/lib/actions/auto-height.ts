import { UI } from "$lib/config/ui";
import { tick } from "svelte";

export function autoHeight(node: HTMLTextAreaElement, _value?: string | null) {
  let lastWidth = 0;
  let disposed = false;
  let resizeFrame: number | undefined;
  const resize = () => {
    node.style.height = "auto";
    const height = node.scrollHeight + node.offsetHeight - node.clientHeight;
    node.style.height = `${Math.min(height, UI.editor.maxHeight)}px`;
    node.style.overflowY = height > UI.editor.maxHeight ? "auto" : "hidden";
  };
  const observer = new ResizeObserver((entries) => {
    const width = entries[0]?.contentRect.width ?? 0;
    if (Math.abs(width - lastWidth) < 1) return;
    lastWidth = width;
    if (resizeFrame !== undefined) cancelAnimationFrame(resizeFrame);
    resizeFrame = requestAnimationFrame(() => {
      resizeFrame = undefined;
      if (!disposed) resize();
    });
  });

  resize();
  node.addEventListener("input", resize);
  window.addEventListener("resize", resize);
  observer.observe(node.parentElement ?? node);

  return {
    update(_value?: string | null) {
      void tick().then(() => {
        if (!disposed) resize();
      });
    },
    destroy() {
      disposed = true;
      if (resizeFrame !== undefined) cancelAnimationFrame(resizeFrame);
      node.removeEventListener("input", resize);
      window.removeEventListener("resize", resize);
      observer.disconnect();
    },
  };
}
