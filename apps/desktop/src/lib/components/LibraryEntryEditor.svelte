<script lang="ts">
  import { ArrowLeft, Plus, Quote } from "@lucide/svelte";
  import { Button } from "$lib/components/ui/button";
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
    kind,
    onBack,
  }: {
    kind: LibraryEntryKind;
    onBack: () => void;
  } = $props();

  const pageInfo: Record<
    LibraryEntryKind,
    { title: string; description: string }
  > = {
    people: {
      title: "新增人物档案条目",
      description: "记录你对一个人的事实与认识。",
    },
    diary: {
      title: "新增日记",
      description: "记下今天发生的事，以及你当时的想法。",
    },
    notes: {
      title: "新增随笔",
      description: "留下一点此刻的想法，不必整理成完整的故事。",
    },
    saved: {
      title: "新增收藏片段",
      description: "留下值得回看的文字。",
    },
  };

  let recordType = $state<RecordType>("note");
  let discardOpen = $state(false);
  let form = $state<Record<string, string>>({});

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

  function autoHeight(node: HTMLTextAreaElement) {
    let lastWidth = 0;
    const resize = () => {
      node.style.height = "auto";
      const height = node.scrollHeight;
      node.style.height = `${Math.min(height, 180)}px`;
      node.style.overflowY = height > 180 ? "auto" : "hidden";
    };
    const observer = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width ?? 0;
      if (Math.abs(width - lastWidth) < 1) return;
      lastWidth = width;
      resize();
    });

    resize();
    node.addEventListener("input", resize);
    window.addEventListener("resize", resize);
    observer.observe(node.parentElement ?? node);

    return {
      destroy() {
        node.removeEventListener("input", resize);
        window.removeEventListener("resize", resize);
        observer.disconnect();
      },
    };
  }

  let title = $derived(
    kind === "notes" && recordType === "manual"
      ? "新增线下经历"
      : pageInfo[kind].title,
  );
  let description = $derived(
    kind === "notes" && recordType === "manual"
      ? "补充聊天记录之外发生的事。"
      : pageInfo[kind].description,
  );

  let fields = $derived<Field[]>(
    (() => {
      switch (kind) {
        case "people":
          return [
            {
              key: "person",
              label: "人物",
              type: "text",
              placeholder: "姓名或会话标识",
            },
            {
              key: "fact",
              label: "事实或认识",
              type: "textarea",
              placeholder: "记录一件具体的事，或你对这个人的认识",
            },
          ];
        case "diary":
          return [
            { key: "written_at", label: "写作时间", type: "datetime" },
            {
              key: "title",
              label: "标题",
              type: "text",
              placeholder: "给这一天起个标题",
              optional: true,
            },
            { key: "content", label: "正文", type: "textarea" },
            {
              key: "tags",
              label: "标签",
              type: "text",
              placeholder: "例如：关系、工作、自我观察",
              optional: true,
            },
          ];
        case "notes":
          return recordType === "manual"
            ? [
                { key: "happened_at", label: "发生时间", type: "datetime" },
                { key: "title", label: "标题", type: "text", optional: true },
                { key: "content", label: "经过", type: "textarea" },
                {
                  key: "people",
                  label: "涉及人物",
                  type: "text",
                  placeholder: "多个人名用逗号分隔",
                  optional: true,
                },
                { key: "tags", label: "标签", type: "text", optional: true },
              ]
            : [
                { key: "created_at", label: "记录时间", type: "datetime" },
                { key: "content", label: "内容", type: "textarea" },
                { key: "tags", label: "标签", type: "text", optional: true },
              ];
        case "saved":
          return [
            { key: "title", label: "标题", type: "text", optional: true },
            { key: "content", label: "片段内容", type: "textarea" },
            {
              key: "source",
              label: "来源",
              type: "text",
              placeholder: "例如：某次对话、阅读或自己的记录",
              optional: true,
            },
            {
              key: "note",
              label: "我的备注",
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
    class="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-2 border-b border-border px-7 py-4"
  >
    <Button variant="ghost" size="sm" class="gap-1.5 px-2" onclick={onBack}>
      <ArrowLeft size={16} strokeWidth={1.6} />返回
    </Button>
    <span
      class="hidden h-6 w-px shrink-0 bg-border min-[720px]:block"
      aria-hidden="true"
    ></span>
    <div class="min-w-0">
      <h2
        class="truncate text-[17px] font-semibold leading-snug text-foreground"
      >
        {title}
      </h2>
      <p class="mt-1 text-xs leading-relaxed text-muted-foreground">
        {description}
      </p>
    </div>
  </header>

  <div class="min-h-0 flex-1 overflow-y-auto px-7 py-6 scrollbar-gutter-stable">
    <div class="mx-auto w-full max-w-215 pb-6">
      {#if kind === "notes"}
        <div class="mb-8 flex flex-wrap items-center gap-3">
          <span class="text-xs text-muted-foreground">记录类型</span>
          <div
            class="inline-flex items-center gap-0.5 rounded-lg border border-border bg-muted p-1"
            role="group"
            aria-label="记录类型"
          >
            <button
              type="button"
              aria-pressed={recordType === "note"}
              onclick={() => setRecordType("note")}
              class={`whitespace-nowrap rounded-md px-3.5 py-1.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${recordType === "note" ? "bg-card text-primary shadow-sm" : "text-muted-foreground hover:text-foreground"}`}
            >
              随笔
            </button>
            <button
              type="button"
              aria-pressed={recordType === "manual"}
              onclick={() => setRecordType("manual")}
              class={`whitespace-nowrap rounded-md px-3.5 py-1.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${recordType === "manual" ? "bg-card text-primary shadow-sm" : "text-muted-foreground hover:text-foreground"}`}
            >
              线下经历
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
                （选填）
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
                use:autoHeight></textarea>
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
            证据引用<span class="ml-1 font-normal opacity-70">（选填）</span>
          </span>
          <div
            class="rounded-lg border border-dashed border-input bg-muted px-4 py-8 text-center"
          >
            <Quote
              size={18}
              strokeWidth={1.5}
              class="mx-auto mb-2 text-[#9aab9b]"
            />
            <p class="text-xs text-muted-foreground">暂未添加引用</p>
          </div>
          <Button size="sm" variant="outline" class="mt-3">
            <Plus size={14} strokeWidth={1.8} />添加引用
          </Button>
        </div>
      {/if}
    </div>
  </div>

  <footer
    class="flex shrink-0 flex-wrap items-center justify-end gap-2 border-t border-border px-7 py-4"
  >
    <Button variant="outline" onclick={() => (discardOpen = true)}>丢弃</Button>
    <Button>保存</Button>
  </footer>
</div>

<Dialog.Root bind:open={discardOpen}>
  <Dialog.Content onOpenAutoFocus={focusDiscardCancel}>
    <Dialog.Header>
      <Dialog.Title>丢弃这次编辑？</Dialog.Title>
      <Dialog.Description>当前填写的内容将不会保留。</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button
        id="discard-cancel"
        variant="outline"
        onclick={() => (discardOpen = false)}
      >
        取消
      </Button>
      <Button
        onclick={() => {
          discardOpen = false;
          onBack();
        }}
      >
        确定丢弃
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
