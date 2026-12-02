<script lang="ts">
  import DOMPurify from "dompurify";
  import { marked } from "marked";

  let { content }: { content: string } = $props();
  const html = $derived(
    DOMPurify.sanitize(marked.parse(content, { async: false })),
  );
</script>

<div class="markdown-content">{@html html}</div>
