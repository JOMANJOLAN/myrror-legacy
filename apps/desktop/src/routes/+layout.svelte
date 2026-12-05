<script lang="ts">
  import "../app.css";
  import { onMount } from "svelte";
  import { language } from "$lib/i18n/catalog.svelte";
  import { loadLocale, followSystemLanguage } from "$lib/i18n/preferences";
  onMount(() => {
    void loadLocale().catch(() => { /* 启动失败时保留缓存或系统语言；设置页可重试。 */ });
    return followSystemLanguage();
  });
  $effect(() => { document.documentElement.lang = language.locale; });
  let { children } = $props();
</script>

{@render children()}
