<script lang="ts">
  import { Accordion } from "bits-ui";
  import type { ComponentProps } from "svelte";
  import { cn } from "$lib/utils";
  let {
    class: className,
    children,
    ...rest
  }: ComponentProps<typeof Accordion.Content> = $props();
</script>

<Accordion.Content class={cn("overflow-hidden text-sm", className)} {...rest}>
  {@render children?.()}
</Accordion.Content>
