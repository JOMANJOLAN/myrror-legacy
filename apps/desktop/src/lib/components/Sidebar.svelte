<script lang="ts">
  import { Tween } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import * as Accordion from "$lib/components/ui/accordion";
  import {
    BookOpen,
    FileText,
    Bookmark,
    Users,
    MessageCircle,
  } from "@lucide/svelte";

  const sections = [
    {
      id: "people",
      title: "人物档案",
      icon: Users,
      description: "人物资料接入后，会显示在这里。",
    },
    {
      id: "diary",
      title: "日记",
      icon: BookOpen,
      description: "日记资料接入后，会显示在这里。",
    },
    {
      id: "notes",
      title: "随笔",
      icon: FileText,
      description: "随笔资料接入后，会显示在这里。",
    },
    {
      id: "saved",
      title: "收藏片段",
      icon: Bookmark,
      description: "收藏功能接入后，会显示在这里。",
    },
  ];
  let expandedSection = $state("");
  const growth = new Tween(
    sections.map(() => 0),
    { duration: 220, easing: cubicOut },
  );

  $effect(() => {
    void growth.set(
      sections.map((section) => (section.id === expandedSection ? 1 : 0)),
      {
        duration: window.matchMedia("(prefers-reduced-motion: reduce)").matches
          ? 0
          : 220,
      },
    );
  });
</script>

<div class="sidebar-content">
  <div class="brand">
    <span class="brand-mark" aria-hidden="true">m.</span>
    <div><strong>Myrror</strong><span>个人复盘空间</span></div>
  </div>
  <nav aria-label="工作空间">
    <a class="nav-current" href="/" aria-current="page">
      <MessageCircle size={17} strokeWidth={1.6} />对话复盘
    </a>
  </nav>
  <div class="library-heading">我的资料</div>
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
        <Accordion.Trigger class="library-trigger">
          <span class="flex items-center gap-3">
            <section.icon size={17} strokeWidth={1.6} />{section.title}
          </span>
        </Accordion.Trigger>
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
</div>
