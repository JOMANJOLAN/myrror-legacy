<script lang="ts">
  import { Accordion } from "bits-ui";
  import { ChevronDown } from "@lucide/svelte";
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
      "flex w-full items-center justify-between py-3 text-left font-medium transition-all [&[data-state=open]>svg]:rotate-180",
      className,
    )}
    {...rest}
  >
    {@render children?.()}
    <ChevronDown
      size={15}
      class="shrink-0 transition-transform"
      aria-hidden="true"
    />
  </Accordion.Trigger>
</Accordion.Header>
