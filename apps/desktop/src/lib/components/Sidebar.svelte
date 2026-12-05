<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { untrack } from "svelte";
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

  const sections = $derived([
    {
      id: "people",
      title: t("sidebar.people"),
      icon: Users,
      description: t("sidebar.person_profiles_will_appear_here_when_connected"),
      addLabel: t("library_entry_editor.add_a_profile_entry"),
    },
    {
      id: "diary",
      title: t("sidebar.diary"),
      icon: BookOpen,
      description: t("sidebar.diary_entries_will_appear_here_when_connected"),
      addLabel: t("library_entry_editor.add_a_diary_entry"),
    },
    {
      id: "notes",
      title: t("library_entry_editor.notes"),
      icon: FileText,
      description: t("sidebar.notes_will_appear_here_when_connected"),
      addLabel: t("library_entry_editor.add_a_note"),
    },
    {
      id: "saved",
      title: t("sidebar.saved_passages"),
      icon: Bookmark,
      description: t("sidebar.saved_passages_will_appear_here_when_connected"),
      addLabel: t("library_entry_editor.save_a_passage"),
    },
  ]);
  let expandedSection = $state("");
  const growth = new Tween(
    untrack(() => sections.map(() => 0)),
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
    <nav class="brand-nav" aria-label={t("sidebar.workspace")}>
      <Button
        size="icon"
        variant="ghost"
        class="icon-button brand-nav-button size-7"
        onclick={onNavigateChat}
        aria-label={t("sidebar.conversation_reflection")}
        title={t("sidebar.conversation_reflection")}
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
      aria-label={t("settings.settings")}
      title={t("settings.settings")}
    >
      <Settings size={17} strokeWidth={1.6} />
    </Button>
  </div>
</div>
