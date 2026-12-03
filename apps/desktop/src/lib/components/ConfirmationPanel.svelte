<script lang="ts">
  import IconButton from "./IconButton.svelte";
  import { Check, X } from "@lucide/svelte";
  import type { PendingConfirmation } from "$lib/types";

  let {
    pending,
    busy,
    onDecide,
  }: {
    pending: PendingConfirmation[];
    busy: boolean;
    onDecide: (approved: boolean) => void;
  } = $props();

  function title(name: string): string {
    return (
      (
        {
          save_observation: "保存观察",
          save_profile_fact: "更新人物档案",
        } as Record<string, string>
      )[name] ?? name
    );
  }
</script>

<section class="confirmation-panel" aria-label="待确认操作">
  <div class="confirmation-heading">
    <span class="status-dot warning" aria-hidden="true"></span>
    <h3>有些内容，想先和你确认</h3>
  </div>
  {#each pending as item (item.tool_call_id)}
    <div class="confirmation-item">
      <strong>{title(item.name)}</strong>
      <p>{item.message}</p>
    </div>
  {/each}
  <div class="confirmation-actions">
    <span>确认后写入资料</span>
    <div class="flex items-center gap-2">
      <IconButton
        label={pending.length > 1 ? "全部拒绝" : "暂不保存"}
        variant="outline"
        onclick={() => onDecide(false)}
        disabled={busy}
      >
        <X size={18} />
      </IconButton>
      <IconButton
        label={pending.length > 1 ? "全部批准" : "确认保存"}
        variant="default"
        onclick={() => onDecide(true)}
        disabled={busy}
      >
        <Check size={18} />
      </IconButton>
    </div>
  </div>
</section>
