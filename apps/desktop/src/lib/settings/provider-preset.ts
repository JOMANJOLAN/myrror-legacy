import type { ProviderDraft } from "./types";

/** Fill a preset without overwriting an edited name or an existing endpoint. */
export function applyProviderPreset(
  provider: Pick<ProviderDraft, "name" | "baseUrl">,
  preset: { name: string; url: string } | undefined,
  generatedName: string | undefined,
): void {
  if (!preset) return;
  if (!provider.baseUrl) provider.baseUrl = preset.url;
  // Compare the original creation label, independently of the current locale.
  if (generatedName !== undefined && provider.name === generatedName) {
    provider.name = preset.name;
  }
}
