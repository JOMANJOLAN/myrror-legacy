<script lang="ts">
  import { Accordion } from "bits-ui";
  import type { ComponentProps } from "svelte";
  import { cn } from "$lib/utils";
  let { class: className, ...rest }: ComponentProps<typeof Accordion.Item> =
    $props();
</script>

<Accordion.Item class={cn("border-b", className)} {...rest} />
