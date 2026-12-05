<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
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
          save_observation: t("confirmation_panel.save_observation"),
          save_profile_fact: t("confirmation_panel.update_person_profile"),
        } as Record<string, string>
      )[name] ?? name
    );
  }
</script>

<section class="confirmation-panel" aria-label={t("confirmation_panel.actions_awaiting_approval")}>
  <div class="confirmation-heading">
    <span class="status-dot warning" aria-hidden="true"></span>
    <h3>{t("confirmation_panel.please_review_these_changes")}</h3>
  </div>
  {#each pending as item (item.tool_call_id)}
    <div class="confirmation-item">
      <strong>{title(item.name)}</strong>
      <p>{item.message}</p>
    </div>
  {/each}
  <div class="confirmation-actions">
    <span>{t("confirmation_panel.saved_to_your_materials_after_approval")}</span>
    <div class="flex items-center gap-2">
      <IconButton
        label={pending.length > 1 ? t("confirmation_panel.reject_all") : t("confirmation_panel.do_not_save")}
        variant="outline"
        onclick={() => onDecide(false)}
        disabled={busy}
      >
        <X size={18} />
      </IconButton>
      <IconButton
        label={pending.length > 1 ? t("confirmation_panel.approve_all") : t("confirmation_panel.confirm_and_save")}
        variant="default"
        onclick={() => onDecide(true)}
        disabled={busy}
      >
        <Check size={18} />
      </IconButton>
    </div>
  </div>
</section>
