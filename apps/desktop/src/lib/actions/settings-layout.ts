/** 平滑设置页跨列数断点的位置变化；不重建字段或改变焦点。 */
export function settingsLayout(node: HTMLDivElement) {
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const animations = new Set<Animation>();
  // 外层列表与表单使用同一较短时序，避免高度补偿继续拖着表单移动。
  const splitTiming = { duration: 120, easing: "ease-out" };
  let previous = new Map<HTMLElement, {
    left: number;
    top: number;
    width: number;
    height: number;
  }>();
  let splitColumns = 0;
  let fieldColumns = 0;
  let frame: number | undefined;

  const columns = (element: Element | null) =>
    element ? getComputedStyle(element).gridTemplateColumns.trim().split(/\s+/).length : 0;
  // 字段按各自表单的内容坐标测量，独立滚动不会被误当成断点位移。
  const position = (element: HTMLElement) => {
    const scroller = element.parentElement?.closest<HTMLElement>(".settings-form") ?? node;
    const origin = scroller.getBoundingClientRect();
    const rect = element.getBoundingClientRect();
    return {
      left: rect.left - origin.left + scroller.scrollLeft,
      top: rect.top - origin.top + scroller.scrollTop,
      width: rect.width,
      height: rect.height,
    };
  };
  const cancelAnimations = () => {
    for (const animation of animations) animation.cancel();
    animations.clear();
  };
  const measure = () => {
    frame = undefined;
    const nextSplitColumns = columns(node);
    const nextFieldColumns = columns(node.querySelector(".settings-two-columns"));
    const splitChanged = splitColumns !== nextSplitColumns;
    const fieldsChanged = fieldColumns !== nextFieldColumns;
    if (splitChanged || fieldsChanged) cancelAnimations();

    const next = new Map(
      Array.from(
        node.querySelectorAll<HTMLElement>(
          ".settings-list, .settings-form, .settings-two-columns > *",
        ),
        element => [element, position(element)] as const,
      ),
    );
    if (previous.size && !reducedMotion.matches && (splitChanged || fieldsChanged)) {
      // 同时跨过两个断点时只移动外层，避免父子元素的位移相互叠加。
      const track = (animation: Animation) => {
        animations.add(animation);
        animation.onfinish = () => animations.delete(animation);
      };
      if (splitChanged) {
        const list = node.querySelector<HTMLElement>(".settings-list");
        const before = list && previous.get(list);
        const after = list && next.get(list);
        if (list && before && after) {
          // 改变真实宽高，让列表背景、边框与内容一起变化，避免缩放文字。
          track(list.animate(
            [
              { width: `${before.width}px`, height: `${before.height}px` },
              { width: `${after.width}px`, height: `${after.height}px` },
            ],
            splitTiming,
          ));
        }
      }
      const selector = splitChanged
        ? ".settings-form"
        : ".settings-two-columns > *";
      for (const element of node.querySelectorAll<HTMLElement>(selector)) {
        const before = previous.get(element);
        if (!before) continue;
        // 列表高度开始过渡后再测表单，避免正常文档流移动与位移动画重复计算。
        const after = position(element);
        const x = before.left - after.left;
        const y = before.top - after.top;
        if (Math.abs(x) < 1 && Math.abs(y) < 1) continue;
        const animation = element.animate(
          [{ transform: `translate(${x}px, ${y}px)` }, { transform: "translate(0, 0)" }],
          splitChanged ? splitTiming : { duration: 240, easing: "ease" },
        );
        track(animation);
      }
    }
    previous = next;
    splitColumns = nextSplitColumns;
    fieldColumns = nextFieldColumns;
  };
  const schedule = () => {
    if (frame === undefined) frame = requestAnimationFrame(measure);
  };
  const resizeObserver = new ResizeObserver(schedule);
  const mutationObserver = new MutationObserver(schedule);
  resizeObserver.observe(node);
  mutationObserver.observe(node, { childList: true, subtree: true });
  window.addEventListener("resize", schedule);
  reducedMotion.addEventListener("change", cancelAnimations);
  schedule();

  return {
    destroy() {
      if (frame !== undefined) cancelAnimationFrame(frame);
      window.removeEventListener("resize", schedule);
      reducedMotion.removeEventListener("change", cancelAnimations);
      resizeObserver.disconnect();
      mutationObserver.disconnect();
      cancelAnimations();
    },
  };
}
