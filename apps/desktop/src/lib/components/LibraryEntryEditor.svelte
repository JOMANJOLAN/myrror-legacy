<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { autoHeight } from "$lib/actions/auto-height";
  import {
    ArrowLeft,
    Plus,
    Quote,
    FolderCheck,
    Trash2,
    X,
  } from "@lucide/svelte";
  import IconButton from "./IconButton.svelte";
  import * as Dialog from "$lib/components/ui/dialog";
  import type { LibraryEntryKind } from "$lib/types";

  type RecordType = "note" | "manual";
  type Field = {
    key: string;
    label: string;
    type: "text" | "textarea" | "datetime";
    placeholder?: string;
    optional?: boolean;
  };

  let {
    active = true,
    kind,
    onBack,
  }: {
    active?: boolean;
    kind: LibraryEntryKind;
    onBack: () => void;
  } = $props();

  const pageInfo: Record<
    LibraryEntryKind,
    { title: string; description: string }
  > = $derived({
    people: {
      title: t("library_entry_editor.add_a_profile_entry"),
      description: t("library_entry_editor.record_facts_and_observations_about_a_person"),
    },
    diary: {
      title: t("library_entry_editor.add_a_diary_entry"),
      description: t("library_entry_editor.write_about_your_day_and_what_you_were_thinking"),
    },
    notes: {
      title: t("library_entry_editor.add_a_note"),
      description: t("library_entry_editor.capture_a_thought_without_having_to_tell_a_complete_story"),
    },
    saved: {
      title: t("library_entry_editor.save_a_passage"),
      description: t("library_entry_editor.keep_words_you_would_like_to_revisit"),
    },
  });

  let recordType = $state<RecordType>("note");
  let discardOpen = $state(false);
  let form = $state<Record<string, string>>({});
  let scrollArea: HTMLDivElement | undefined = $state();

  function localNow(): string {
    const now = new Date();
    const pad = (value: number) => String(value).padStart(2, "0");
    return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(now.getHours())}:${pad(now.getMinutes())}`;
  }

  function blankForm(): Record<string, string> {
    switch (kind) {
      case "people":
        return { person: "", fact: "" };
      case "diary":
        return { written_at: localNow(), title: "", content: "", tags: "" };
      case "notes":
        return recordType === "manual"
          ? {
              happened_at: localNow(),
              title: "",
              content: "",
              people: "",
              tags: "",
            }
          : { created_at: localNow(), content: "", tags: "" };
      case "saved":
        return { title: "", content: "", source: "", note: "" };
    }
  }

  form = blankForm();

  $effect(() => {
    if (!active) discardOpen = false;
  });

  function resetForm() {
    recordType = "note";
    form = blankForm();
    if (scrollArea) scrollArea.scrollTop = 0;
  }

  let title = $derived(
    kind === "notes" && recordType === "manual"
      ? t("library_entry_editor.add_an_offline_experience")
      : pageInfo[kind].title,
  );
  let description = $derived(
    kind === "notes" && recordType === "manual"
      ? t("library_entry_editor.record_experiences_beyond_your_chat_history")
      : pageInfo[kind].description,
  );

  let fields = $derived<Field[]>(
    (() => {
      switch (kind) {
        case "people":
          return [
            {
              key: "person",
              label: t("library_entry_editor.person"),
              type: "text",
              placeholder: t("library_entry_editor.name_or_conversation_identifier"),
            },
            {
              key: "fact",
              label: t("library_entry_editor.fact_or_observation"),
              type: "textarea",
              placeholder: t("library_entry_editor.record_a_specific_event_or_an_observation_about_this_person"),
            },
          ];
        case "diary":
          return [
            { key: "written_at", label: t("library_entry_editor.written_at"), type: "datetime" },
            {
              key: "title",
              label: t("library_entry_editor.title"),
              type: "text",
              placeholder: t("library_entry_editor.give_this_day_a_title"),
              optional: true,
            },
            { key: "content", label: t("library_entry_editor.body"), type: "textarea" },
            {
              key: "tags",
              label: t("library_entry_editor.tags"),
              type: "text",
              placeholder: t("library_entry_editor.for_example_relationships_work_self_reflection"),
              optional: true,
            },
          ];
        case "notes":
          return recordType === "manual"
            ? [
                { key: "happened_at", label: t("library_entry_editor.occurred_at"), type: "datetime" },
                { key: "title", label: t("library_entry_editor.title"), type: "text", optional: true },
                { key: "content", label: t("library_entry_editor.what_happened"), type: "textarea" },
                {
                  key: "people",
                  label: t("library_entry_editor.people_involved"),
                  type: "text",
                  placeholder: t("library_entry_editor.separate_names_with_commas"),
                  optional: true,
                },
                { key: "tags", label: t("library_entry_editor.tags"), type: "text", optional: true },
              ]
            : [
                { key: "created_at", label: t("library_entry_editor.recorded_at"), type: "datetime" },
                { key: "content", label: t("library_entry_editor.content"), type: "textarea" },
                { key: "tags", label: t("library_entry_editor.tags"), type: "text", optional: true },
              ];
        case "saved":
          return [
            { key: "title", label: t("library_entry_editor.title"), type: "text", optional: true },
            { key: "content", label: t("library_entry_editor.passage"), type: "textarea" },
            {
              key: "source",
              label: t("library_entry_editor.source"),
              type: "text",
              placeholder: t("library_entry_editor.for_example_a_conversation_reading_or_your_own_notes"),
              optional: true,
            },
            {
              key: "note",
              label: t("library_entry_editor.my_notes"),
              type: "textarea",
              optional: true,
            },
          ];
      }
    })(),
  );

  function setRecordType(next: RecordType) {
    if (next === recordType) return;
    recordType = next;
    form = blankForm();
  }

  function focusDiscardCancel(event: Event) {
    event.preventDefault();
    document.getElementById("discard-cancel")?.focus();
  }
</script>

<div class="entry-page flex h-full min-h-0 flex-col">
  <header
    class="flex h-[var(--app-header-height)] shrink-0 items-center gap-x-3 border-b border-border px-4"
  >
    <IconButton label={t("library_entry_editor.back_to_conversation")} onclick={onBack}>
      <ArrowLeft size={18} />
    </IconButton>
    <span
      class="hidden h-6 w-px shrink-0 bg-border min-[720px]:block"
      aria-hidden="true"
    ></span>
    <div class="flex min-w-0 items-baseline gap-3">
      <h2
        class="truncate text-[17px] font-semibold leading-snug text-foreground"
      >
        {title}
      </h2>
      <p class="hidden truncate text-xs leading-relaxed text-muted-foreground min-[720px]:block">
        {description}
      </p>
    </div>
  </header>

  <div
    class="min-h-0 flex-1 overflow-y-auto px-7 py-6 scrollbar-gutter-stable"
    bind:this={scrollArea}
  >
    <div class="mx-auto w-full max-w-215 pb-6">
      {#if kind === "notes"}
        <div class="mb-8 flex flex-wrap items-center gap-3">
          <span class="text-xs text-muted-foreground">{t("library_entry_editor.entry_type")}</span>
          <div
            class="inline-flex items-center gap-0.5 rounded-lg border border-border bg-muted p-1"
            role="group"
            aria-label={t("library_entry_editor.entry_type")}
          >
            <button
              type="button"
              aria-pressed={recordType === "note"}
              onclick={() => setRecordType("note")}
              class={`whitespace-nowrap rounded-md px-3.5 py-1.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${recordType === "note" ? "bg-card text-primary shadow-sm" : "text-muted-foreground hover:text-foreground"}`}
            >
              {t("library_entry_editor.notes")}
            </button>
            <button
              type="button"
              aria-pressed={recordType === "manual"}
              onclick={() => setRecordType("manual")}
              class={`whitespace-nowrap rounded-md px-3.5 py-1.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${recordType === "manual" ? "bg-card text-primary shadow-sm" : "text-muted-foreground hover:text-foreground"}`}
            >
              {t("library_entry_editor.offline_experience")}
            </button>
          </div>
        </div>
      {/if}

      {#each fields as field (field.key)}
        <div class="mb-7 last:mb-0">
          <label
            class="mb-2.5 block text-xs font-medium text-muted-foreground"
            for={`entry-${field.key}`}
          >
            {field.label}{#if field.optional}<span
                class="ml-1 font-normal opacity-70"
              >
                {t("library_entry_editor.optional")}
              </span>{/if}
          </label>
          <div class="entry-field-surface">
            {#if field.type === "textarea"}
              <textarea
                id={`entry-${field.key}`}
                bind:value={form[field.key]}
                rows={2}
                placeholder={field.placeholder ?? ""}
                class="entry-field-control entry-field-control--multiline"
                use:autoHeight={form[field.key]}></textarea>
            {:else}
              <input
                id={`entry-${field.key}`}
                type={field.type === "datetime" ? "datetime-local" : "text"}
                bind:value={form[field.key]}
                placeholder={field.placeholder ?? ""}
                class="entry-field-control"
              />
            {/if}
          </div>
        </div>
      {/each}

      {#if kind === "people"}
        <div class="mt-8">
          <span class="mb-2.5 block text-xs font-medium text-muted-foreground">
            {t("library_entry_editor.evidence_references")}<span class="ml-1 font-normal opacity-70">{t("library_entry_editor.optional")}</span>
          </span>
          <div
            class="rounded-lg border border-dashed border-input bg-muted px-4 py-8 text-center"
          >
            <Quote
              size={18}
              strokeWidth={1.5}
              class="mx-auto mb-2 text-[#9aab9b]"
            />
            <p class="text-xs text-muted-foreground">{t("library_entry_editor.no_references_added")}</p>
          </div>
          <IconButton label={t("library_entry_editor.add_reference")} variant="outline" class="mt-3">
            <Plus size={16} />
          </IconButton>
        </div>
      {/if}
    </div>
  </div>

  <footer
    class="flex min-h-9 shrink-0 flex-wrap items-center justify-end gap-1.5 border-t border-border px-1.5"
  >
    <IconButton
      class="size-7"
      label={t("library_entry_editor.discard_changes")}
      variant="outline"
      onclick={() => (discardOpen = true)}
    >
      <Trash2 size={16} />
    </IconButton>
    <IconButton class="size-7" label={t("library_entry_editor.save")} variant="default">
      <FolderCheck size={16} />
    </IconButton>
  </footer>
</div>

<Dialog.Root bind:open={discardOpen}>
  <Dialog.Content onOpenAutoFocus={focusDiscardCancel}>
    <Dialog.Header>
      <Dialog.Title>{t("library_entry_editor.discard_these_changes")}</Dialog.Title>
      <Dialog.Description>{t("library_entry_editor.your_current_changes_will_not_be_saved")}</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <IconButton
        label={t("library_entry_editor.keep_editing")}
        id="discard-cancel"
        variant="outline"
        onclick={() => (discardOpen = false)}
      >
        <X size={18} />
      </IconButton>
      <IconButton
        label={t("library_entry_editor.confirm_discard")}
        variant="default"
        onclick={() => {
          discardOpen = false;
          resetForm();
          onBack();
        }}
      >
        <Trash2 size={18} />
      </IconButton>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
