<script lang="ts">
  import type { HTMLTextareaAttributes } from "svelte/elements";
  import { cn } from "$lib/utils";
  let {
    ref = $bindable<HTMLTextAreaElement | undefined>(),
    value = $bindable(""),
    class: className,
    ...rest
  }: HTMLTextareaAttributes & { ref?: HTMLTextAreaElement } = $props();
</script>

<textarea
  bind:this={ref}
  bind:value
  class={cn(
    "w-full rounded-md border border-input bg-background px-3 py-2 text-sm placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-60",
    className,
  )}
  {...rest}></textarea>
