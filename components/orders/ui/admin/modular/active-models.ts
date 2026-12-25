/** The business models the shop runs, each with the name buyers read on its offer. */
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import type { DynamicModelSummary } from "./DynamicModelWorkspace";

/** `models` stays empty until the active ones are read; an offer without a name of its own has no title. */
export function useActiveModels(request: RequestFn) {
  const read = useRead<{ models: DynamicModelSummary[] }>(
    request,
    "/api/merchant/commerce/models/active",
  );
  // The active models come without a name; the offers on sale carry it.
  const sold = useRead<{ models?: DynamicModelSummary[] }>(
    request,
    "/store-api/commerce/models",
  );
  const listed = sold.data?.models ?? [];
  const models = (read.data?.models ?? []).map((model) => ({
    ...model,
    title: listed.find(({ id }) => id === model.id)?.title,
  }));
  // A built-in model is switched on for the pages it brings; without a product of its own nobody buys it.
  const unsold = new Set(
    listed
      .filter(
        ({ source, buyable }) => source === "builtin" && buyable === false,
      )
      .map(({ id }) => id),
  );
  /** What the shop sells: its own offers, also while one of them lacks something, and the built-in models customers can buy. */
  const offers = [
    ...models.filter(({ id }) => !unsold.has(id)),
    ...listed.filter(
      ({ id, source }) =>
        source === "custom" && !models.some((model) => model.id === id),
    ),
  ];
  // Until the shop's offers are read nobody knows which built-in model is one.
  return {
    ...read,
    models,
    offers: sold.data || sold.status === "error" ? offers : [],
  };
}
