<script lang="ts">
  import { t } from "$lib/i18n/catalog.svelte";
  import { Dialog } from "bits-ui";
  import { X } from "@lucide/svelte";
  import type { ComponentProps } from "svelte";
  import { cn } from "$lib/utils";
  let {
    class: className,
    children,
    ...rest
  }: ComponentProps<typeof Dialog.Content> = $props();
</script>

<Dialog.Portal>
  <Dialog.Overlay class="fixed inset-0 z-40 bg-black/25 backdrop-blur-[2px]" />
  <Dialog.Content
    class={cn(
      "fixed left-1/2 top-1/2 z-50 grid max-h-[85dvh] w-[calc(100%-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-xl border bg-background p-6 shadow-xl",
      className,
    )}
    {...rest}
  >
    {@render children?.()}
    <Dialog.Close
      class="absolute right-4 top-4 rounded-md p-1 text-muted-foreground hover:bg-accent"
      aria-label={t("dialog_content.close")}
    >
      <X size={16} aria-hidden="true" />
    </Dialog.Close>
  </Dialog.Content>
</Dialog.Portal>
