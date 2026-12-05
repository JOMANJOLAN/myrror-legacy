<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { UI } from "$lib/config/ui";
  import { ArrowUp } from "@lucide/svelte";
  import { Button } from "$lib/components/ui/button";
  import { Textarea } from "$lib/components/ui/textarea";
  import ModelSwitcher from "./ModelSwitcher.svelte";

  let {
    value = $bindable(""),
    meta = "",
    model = "",
    disabled = false,
    busy = false,
    onSend,
    onModelChanged,
  }: {
    value?: string;
    meta?: string;
    model?: string;
    disabled?: boolean;
    busy?: boolean;
    onSend: () => void;
    onModelChanged: () => Promise<void>;
  } = $props();

  let inputEl: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    value;
    if (!inputEl) return;
    inputEl.style.height = "auto";
    const height = inputEl.scrollHeight;
    inputEl.style.height = `${Math.min(height, UI.editor.maxHeight)}px`;
    inputEl.style.overflowY = height > UI.editor.maxHeight ? "auto" : "hidden";
  });

  function send(event: SubmitEvent) {
    event.preventDefault();
    if (!disabled && !busy && value.trim()) onSend();
  }

  function keydown(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      if (!disabled && !busy && value.trim()) onSend();
    }
  }
</script>

<form class="composer-wrap" onsubmit={send}>
  <div class="composer-surface">
    <Textarea
      bind:ref={inputEl}
      bind:value
      onkeydown={keydown}
      rows={2}
      placeholder={t("composer.write_about_an_experience_or_a_question_you_are_still_exploring")}
      aria-label={t("composer.enter_a_reflection_message")}
      class="composer-textarea"
      {disabled}
    />
    <div class="composer-toolbar">
      <span class="composer-shortcut">
        <kbd>Ctrl</kbd> + <kbd>Enter</kbd> {t("composer.send")}
      </span>
      <div class="composer-actions">
        <ModelSwitcher {model} {disabled} {busy} onChanged={onModelChanged} />
        <Button
          type="submit"
          size="icon"
          class="send-button"
          disabled={disabled || busy || value.trim() === ""}
          aria-label={busy ? t("composer.processing") : t("composer.send")}
          title={busy ? t("composer.processing") : t("composer.send")}
        >
          {#if busy}
            <span class="loading-spinner" aria-hidden="true"></span>
          {:else}
            <ArrowUp size={16} strokeWidth={2} aria-hidden="true" />
          {/if}
        </Button>
      </div>
    </div>
  </div>
  {#if meta}<div class="composer-foot"><span>{meta}</span></div>{/if}
</form>
