<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween } from "svelte/motion";

  const MIN_SIDEBAR_WIDTH = 200;
  const librarySections = [
    { title: "人物档案" },
    { title: "日记" },
    { title: "随笔" },
    { title: "收藏片段" },
  ];

  const sectionGrowth = new Tween(
    librarySections.map(() => 0),
    { duration: 220, easing: cubicOut },
  );

  let sidebarCollapsed = $state(false);
  let sidebarWidth = $state(248);
  let resizingSidebar = $state(false);
  let expandedSection = $state<string | null>(null);

  $effect(() => {
    if (typeof document === "undefined") return;
    document.body.classList.toggle("resizing", resizingSidebar);
    return () => document.body.classList.remove("resizing");
  });

  function maxSidebarWidth(): number {
    return typeof window === "undefined"
      ? 360
      : Math.floor(window.innerWidth / 2);
  }

  function startResize() {
    if (sidebarCollapsed) return;
    resizingSidebar = true;
  }

  function resizeSidebar(event: PointerEvent) {
    if (!resizingSidebar) return;
    sidebarWidth = Math.min(
      maxSidebarWidth(),
      Math.max(MIN_SIDEBAR_WIDTH, event.clientX),
    );
  }

  function stopResize() {
    resizingSidebar = false;
  }

  function resizeWithKey(event: KeyboardEvent) {
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      sidebarWidth = Math.max(MIN_SIDEBAR_WIDTH, sidebarWidth - 16);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      sidebarWidth = Math.min(maxSidebarWidth(), sidebarWidth + 16);
    }
  }

  function toggleSection(title: string, index: number) {
    const expanding = expandedSection !== title;
    expandedSection = expanding ? title : null;
    void sectionGrowth.set(
      librarySections.map((_, i) => (expanding && i === index ? 1 : 0)),
    );
  }
</script>

<svelte:window
  onpointermove={resizeSidebar}
  onpointerup={stopResize}
  onpointercancel={stopResize}
/>

<aside
  class="sidebar"
  class:collapsed={sidebarCollapsed}
  style:width={sidebarCollapsed ? "52px" : `${sidebarWidth}px`}
  aria-label="资料列表"
>
  {#if sidebarCollapsed}
    <div class="rail">
      <button
        type="button"
        onclick={() => (sidebarCollapsed = false)}
        aria-label="展开侧边栏"
        title="展开侧边栏"
      >
        »
      </button>
      <span class="rail-label">资料库</span>
    </div>
  {:else}
    <div class="sidebar-head">
      <div>
        <strong>资料库</strong>
        <small>人物 · 日记 · 随笔</small>
      </div>
      <button
        type="button"
        onclick={() => (sidebarCollapsed = true)}
        aria-label="收起侧边栏"
        title="收起侧边栏"
      >
        «
      </button>
    </div>
    <div class="sidebar-body">
      {#each librarySections as section, index (section.title)}
        <section
          class="library-section"
          class:expanded={expandedSection === section.title}
          style:flex-grow={sectionGrowth.current[index]}
        >
          <button
            type="button"
            class="section-title"
            aria-expanded={expandedSection === section.title}
            onclick={() => toggleSection(section.title, index)}
          >
            <span>{section.title}</span>
            <span aria-hidden="true">
              {expandedSection === section.title ? "−" : "+"}
            </span>
          </button>
          <div
            class="library-list-wrap"
            class:expanded={expandedSection === section.title}
            style:opacity={Math.min(1, sectionGrowth.current[index] * 2)}
          >
            <div class="library-list"></div>
          </div>
        </section>
      {/each}
    </div>
    <p class="sidebar-foot">界面占位，尚未接入数据</p>
    <button
      type="button"
      class="resize-handle"
      aria-label="调整侧边栏宽度"
      title={`宽度 ${sidebarWidth}px，可左右拖动或用方向键调整`}
      onpointerdown={startResize}
      onkeydown={resizeWithKey}
    ></button>
  {/if}
</aside>

<style>
  :global(body.resizing) {
    cursor: col-resize;
    user-select: none;
  }

  .sidebar {
    position: relative;
    box-sizing: border-box;
    flex: 0 0 auto;
    min-width: 52px;
    max-width: 50vw;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border-right: 1px solid #e0ddd6;
    background: #eeece6;
    transition: width 180ms ease;
  }

  :global(body.resizing) .sidebar {
    transition: none;
  }

  .sidebar button {
    padding: 4px 9px;
    border: 1px solid #d9d5cc;
    border-radius: 6px;
    background: #fff;
    font-size: 15px;
    line-height: 1.2;
  }

  .sidebar-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 8px;
    padding: 22px 14px 14px;
  }

  .sidebar-head strong {
    font-size: 15px;
  }

  .sidebar-head small {
    display: block;
    margin-top: 4px;
    color: #8a857c;
    font-size: 11px;
  }

  .sidebar-body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    overflow: hidden;
    padding: 0 12px 12px;
  }

  .library-section {
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    min-height: 0;
  }

  .sidebar .section-title {
    display: flex;
    width: 100%;
    justify-content: space-between;
    align-items: center;
    padding: 7px 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: #6e6a62;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
  }

  .sidebar .section-title:hover {
    background: #e4e1da;
  }

  .library-list-wrap {
    display: flex;
    flex-direction: column;
    flex: 1 1 auto;
    min-height: 0;
    overflow: hidden;
    pointer-events: none;
  }

  .library-list-wrap.expanded {
    pointer-events: auto;
  }

  .library-list {
    box-sizing: border-box;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    border: 1px dashed #d7d3ca;
    border-radius: 8px;
    background: rgb(255 255 255 / 40%);
    transition:
      background-color 180ms ease,
      border-color 180ms ease;
  }

  .library-section.expanded .library-list {
    border-color: #dfc993;
    background: #f7edd6;
  }

  .sidebar-foot {
    margin: 0;
    padding: 10px 16px 14px;
    border-top: 1px solid #e0ddd6;
    color: #8a857c;
    font-size: 11px;
  }

  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 18px;
    padding-top: 22px;
  }

  .rail-label {
    color: #6e6a62;
    font-size: 12px;
    letter-spacing: 0.2em;
    writing-mode: vertical-rl;
  }

  .sidebar .resize-handle {
    position: absolute;
    top: 0;
    right: 0;
    z-index: 2;
    width: 10px;
    height: 100%;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    cursor: col-resize;
  }

  .sidebar .resize-handle:hover,
  .sidebar .resize-handle:focus-visible {
    background: rgb(47 93 138 / 18%);
    outline: none;
  }
</style>
