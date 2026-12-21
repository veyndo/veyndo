/** Shared canonical reader for backend-compiled `offerPlan.lines` returned by `/store-api/commerce/models`. */
export type OfferPlanLineRef = {
  lineId: string;
  commitment: string;
  resourceKey?: string;
};

type RawModelSummary = {
  source?: unknown;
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
      });
    }
  }
  return out;
}

/** Extracts active model `offerPlan.lines` for Experience Designer (`preferCustom` falls back to first declared model). */
export function extractActiveOfferPlanLines(
  payload: unknown,
  options?: { customOnly?: boolean },
): OfferPlanLineRef[] {
  const models = (payload as { models?: unknown } | null)?.models;
  if (!Array.isArray(models)) return [];
  const list = models as RawModelSummary[];
  const custom = list.find(
    (m) => m?.source !== "builtin" && readLines(m).length > 0,
  );
  if (custom) return readLines(custom);
  if (options?.customOnly) return [];
  const firstDeclared = list.find((m) => readLines(m).length > 0);
  return readLines(firstDeclared);
}

/** Unique commitment identifiers used to prioritize dynamic Admin navigation tabs without hardcoding model names. */
export function extractActiveCommitments(
  lines: readonly OfferPlanLineRef[],
): string[] {
  return [...new Set(lines.map((l) => l.commitment))];
}
