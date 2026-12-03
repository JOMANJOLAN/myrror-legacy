<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { Button } from "$lib/components/ui/button";

  let {
    label,
    children,
    variant = "ghost",
    ...rest
  }: Omit<ComponentProps<typeof Button>, "size" | "title" | "aria-label"> & {
    label: string;
  } = $props();
</script>

<Button {...rest} size="icon" {variant} aria-label={label} title={label}>
  {@render children?.()}
</Button>
