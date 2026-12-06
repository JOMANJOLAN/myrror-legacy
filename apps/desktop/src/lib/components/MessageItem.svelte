<script lang="ts">
  import type { ChatMessage } from "$lib/types";
  import MarkdownContent from "./MarkdownContent.svelte";

  let { message, index }: { message: ChatMessage; index?: number } = $props();
</script>

<article
  data-message-index={index}
  class:message-user={message.role === "user"}
  class:message-assistant={message.role === "assistant"}
>
  {#if message.role === "assistant"}
    <MarkdownContent content={message.content} />
  {:else}
    <p class="user-content">{message.content}</p>
  {/if}
</article>
