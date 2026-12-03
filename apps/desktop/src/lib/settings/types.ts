import type {
  ProviderView,
  ProviderModel,
  RouteConfig,
  TargetView,
} from "$lib/types";

export type ModelDraft = ProviderModel & { extraBodyText: string };
export type ProviderDraft = Omit<ProviderView, "models"> & {
  apiKey: string;
  clearApiKey: boolean;
  models: ModelDraft[];
};
export type RouteDraft = RouteConfig & { id: string };

export function modelKey(providerId: string, modelId: string): string {
  return `model:${providerId}:${modelId}`;
}
export function targetsFor(
  providers: ProviderDraft[],
  routes: RouteDraft[] = [],
): TargetView[] {
  return [
    ...providers.flatMap((provider) =>
      provider.models.map((model) => ({
        key: modelKey(provider.id, model.id),
        label: `${provider.name || "未命名供应商"} / ${model.model || "未填写模型"}`,
        isRoute: false,
      })),
    ),
    ...routes.map((route) => ({
      key: `route:${route.id}`,
      label: route.name || "未命名路由",
      isRoute: true,
    })),
  ];
}
