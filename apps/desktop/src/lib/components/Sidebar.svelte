<script lang="ts">
  import { UI } from "$lib/config/ui";
  import { assets } from "$app/paths";
  import { Tween } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import * as Accordion from "$lib/components/ui/accordion";
  import { Button } from "$lib/components/ui/button";
  import {
    BookOpen,
    FileText,
    Bookmark,
    Users,
    MessageCircle,
    Plus,
    Settings,
  } from "@lucide/svelte";

  let {
    onOpenEntry,
    onNavigateChat,
    onSettings,
  }: {
    onOpenEntry: (id: string) => void;
    onNavigateChat: () => void;
    onSettings: () => void;
  } = $props();

  const sections = [
    {
      id: "people",
      title: "人物档案",
      icon: Users,
      description: "人物资料接入后，会显示在这里。",
      addLabel: "新增人物档案条目",
    },
    {
      id: "diary",
      title: "日记",
      icon: BookOpen,
      description: "日记资料接入后，会显示在这里。",
      addLabel: "新增日记",
    },
    {
      id: "notes",
      title: "随笔",
      icon: FileText,
      description: "随笔资料接入后，会显示在这里。",
      addLabel: "新增随笔",
    },
    {
      id: "saved",
      title: "收藏片段",
      icon: Bookmark,
      description: "收藏功能接入后，会显示在这里。",
      addLabel: "新增收藏片段",
    },
  ];
  let expandedSection = $state("");
  const growth = new Tween(
    sections.map(() => 0),
    { duration: UI.sidebar.animationMs, easing: cubicOut },
  );

  $effect(() => {
    void growth.set(
      sections.map((section) => (section.id === expandedSection ? 1 : 0)),
      {
        duration: window.matchMedia("(prefers-reduced-motion: reduce)").matches
          ? 0
          : UI.sidebar.animationMs,
      },
    );
  });
</script>

<div class="sidebar-content">
  <div class="brand">
    <img
      class="brand-mark"
      src={`${assets}/favicon.png`}
      alt=""
      aria-hidden="true"
    />
    <strong>Myrror</strong>
    <nav class="brand-nav" aria-label="工作空间">
      <Button
        size="icon"
        variant="ghost"
        class="icon-button brand-nav-button size-7"
        onclick={onNavigateChat}
        aria-label="对话复盘"
        title="对话复盘"
      >
        <MessageCircle size={17} strokeWidth={1.6} />
      </Button>
    </nav>
  </div>
  <Accordion.Root
    type="single"
    bind:value={expandedSection}
    class="library-accordion"
  >
    {#each sections as section, index (section.id)}
      <Accordion.Item
        value={section.id}
        class="library-item"
        style={`flex-grow: ${growth.current[index]};`}
      >
        <div class="library-title-row">
          <Accordion.Trigger class="library-trigger min-w-0">
            <span class="flex min-w-0 items-center gap-3">
              <section.icon size={17} strokeWidth={1.6} class="shrink-0" />
              <span class="truncate">{section.title}</span>
            </span>
          </Accordion.Trigger>
          <Button
            size="icon"
            variant="ghost"
            class="library-add size-7"
            onclick={() => onOpenEntry(section.id)}
            aria-label={section.addLabel}
            title={section.addLabel}
          >
            <Plus size={15} strokeWidth={1.8} />
          </Button>
        </div>
        <Accordion.Content
          class="library-content"
          forceMount
          inert={expandedSection !== section.id}
          aria-hidden={expandedSection !== section.id}
          style={`opacity: ${Math.min(1, growth.current[index] * 2)};`}
        >
          <div class="library-panel">
            <p class="library-placeholder">{section.description}</p>
          </div>
        </Accordion.Content>
      </Accordion.Item>
    {/each}
  </Accordion.Root>
  <div class="sidebar-footer">
    <Button
      size="icon"
      variant="ghost"
      class="icon-button sidebar-settings size-8"
      onclick={onSettings}
      aria-label="设置"
      title="设置"
    >
      <Settings size={17} strokeWidth={1.6} />
    </Button>
  </div>
</div>
