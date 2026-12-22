/** Shared canonical reader for backend-compiled `offerPlan.lines` returned by `/store-api/commerce/models`. */
export type OfferPlanLineRef = {
  /** Unique in the list: prefixed with its model where several offers are shown. */
  lineId: string;
  commitment: string;
  resourceKey?: string;
  /** The offer and the line as the model declares them, for references that must resolve again later. */
  modelId: string;
  modelLineId: string;
};

type RawModelSummary = {
  source?: unknown;
  id?: string;
  version?: string;
  offerPlan?: {
    authority?: unknown;
    lines?: Array<{
      lineId?: unknown;
      commitment?: unknown;
      resourceKey?: unknown;
    }>;
  } | null;
};

function readLines(model: RawModelSummary | undefined): OfferPlanLineRef[] {
  const plan = model?.offerPlan;
  if (
    !model?.id ||
    !plan ||
    plan.authority !== "declared_model" ||
    !Array.isArray(plan.lines)
  )
    return [];
  const out: OfferPlanLineRef[] = [];
  for (const line of plan.lines) {
    if (
      typeof line?.lineId === "string" &&
      typeof line.commitment === "string"
    ) {
      out.push({
        lineId: line.lineId,
        commitment: line.commitment,
        ...(typeof line.resourceKey === "string"
          ? { resourceKey: line.resourceKey }
          : {}),
        modelId: model.id,
        modelLineId: line.lineId,
      });
    }
  }
  return out;
}

/** Resolve an explicit Studio focus or the full tenant portfolio. */
export function extractActiveOfferPlanLines(
  payload: unknown,
  options?: { customOnly?: boolean; modelId?: string },
): OfferPlanLineRef[] {
  const models = (payload as { models?: unknown } | null)?.models;
  if (!Array.isArray(models)) return [];
  const list = models as RawModelSummary[];
  if (options?.modelId)
    return readLines(list.find((m) => m.id === options.modelId));
  const custom = list.filter(
    (m) => m?.source !== "builtin" && readLines(m).length > 0,
  );
  // With no explicit focus, expose every deployed custom model in a stable order.
  // Never pick a business because it happened to be first in a database response.
  if (custom.length)
    return custom
      .sort((a, b) => (a.id ?? "").localeCompare(b.id ?? "", "en"))
      .flatMap((m) =>
        readLines(m).map((line) =>
          custom.length === 1
            ? line
            : { ...line, lineId: m.id + "@" + m.version + ":" + line.lineId },
        ),
      );
  if (options?.customOnly) return [];
  const declared = list.filter((m) => readLines(m).length > 0);
  return declared.length === 1 ? readLines(declared[0]) : [];
}

/** Unique commitment identifiers used to prioritize dynamic Admin navigation tabs without hardcoding model names. */
export function extractActiveCommitments(
  lines: readonly OfferPlanLineRef[],
): string[] {
  return [...new Set(lines.map((l) => l.commitment))];
}
