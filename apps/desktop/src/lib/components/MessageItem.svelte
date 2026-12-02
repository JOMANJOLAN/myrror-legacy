<script lang="ts">
  import type { ChatMessage } from "$lib/types";
  import MarkdownContent from "./MarkdownContent.svelte";

  let { message }: { message: ChatMessage } = $props();
</script>

<article
  class:message-user={message.role === "user"}
  class:message-assistant={message.role === "assistant"}
>
  {#if message.role === "assistant"}
    <MarkdownContent content={message.content} />
  {:else}
    <p class="user-content">{message.content}</p>
  {/if}
</article>
