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
  const models = (read.data?.models ?? []).map((model) => ({
    ...model,
    title: sold.data?.models?.find(({ id }) => id === model.id)?.title,
  }));
  return { ...read, models };
}
