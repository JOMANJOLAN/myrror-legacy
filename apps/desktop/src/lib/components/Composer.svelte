<script lang="ts">
  const MAX_INPUT_HEIGHT = 160;

  let {
    value = $bindable(""),
    meta = "",
    disabled = false,
    busy = false,
    onSend,
  }: {
    value?: string;
    meta?: string;
    disabled?: boolean;
    busy?: boolean;
    onSend: () => void;
  } = $props();

  let inputEl: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    value;
    if (!inputEl) return;
    inputEl.style.height = "auto";
    const style = getComputedStyle(inputEl);
    const borders =
      parseFloat(style.borderTopWidth) + parseFloat(style.borderBottomWidth);
    const contentHeight = inputEl.scrollHeight + borders;
    inputEl.style.height = `${Math.min(contentHeight, MAX_INPUT_HEIGHT)}px`;
    inputEl.style.overflowY =
      contentHeight > MAX_INPUT_HEIGHT ? "auto" : "hidden";
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    onSend();
  }
</script>

<form class="content-width" onsubmit={submit}>
  <div class="composer">
    <textarea
      bind:this={inputEl}
      bind:value
      rows="1"
      placeholder="写下你想复盘的一件事…"
      aria-label="输入消息"
      {disabled}></textarea>
    <div class="composer-row">
      <span class="meta">{meta}</span>
      <button
        type="submit"
        class="primary send-button"
        disabled={disabled || busy || value.trim() === ""}
      >
        {busy ? "处理中…" : "发送"}
      </button>
    </div>
  </div>
</form>

<style>
  .content-width {
    box-sizing: border-box;
    width: 100%;
    max-width: 860px;
    margin-right: auto;
    margin-left: auto;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid #e3e0d9;
  }

  .composer {
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border: 1px solid #d9d5cc;
    border-radius: 8px;
    background: #fff;
  }

  .composer:focus-within {
    border-color: #9bb7cf;
    box-shadow: 0 0 0 2px rgb(47 93 138 / 12%);
  }

  textarea {
    box-sizing: border-box;
    display: block;
    width: 100%;
    resize: none;
    overflow-y: hidden;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    line-height: 1.5;
    max-height: 160px;
  }

  textarea:focus {
    outline: none;
  }

  .composer-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .composer button {
    padding: 8px 18px;
    border: 1px solid #d9d5cc;
    border-radius: 8px;
    background: #fff;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .composer button.primary {
    border-color: #3f6b52;
    background: #3f6b52;
    color: #fff;
  }

  .composer button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .send-button {
    padding: 6px 16px;
  }

  .meta {
    color: #8a857c;
    font-size: 12px;
  }
</style>
