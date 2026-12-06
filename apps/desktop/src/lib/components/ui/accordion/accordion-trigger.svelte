<script lang="ts">
  import { Accordion } from "bits-ui";
  import type { ComponentProps } from "svelte";
  import { cn } from "$lib/utils";
  let {
    class: className,
    children,
    ...rest
  }: ComponentProps<typeof Accordion.Trigger> = $props();
</script>

<Accordion.Header>
  <Accordion.Trigger
    class={cn(
      "flex w-full items-center text-left transition-colors",
      className,
    )}
    {...rest}
  >
    {@render children?.()}
  </Accordion.Trigger>
</Accordion.Header>
