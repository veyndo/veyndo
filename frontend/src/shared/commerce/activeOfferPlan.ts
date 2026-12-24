/** Shared canonical reader for the backend-compiled `offerPlan.lines` of the shop's published and active business models. */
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

/** The declared lines of several models in a stable order; more than one model qualifies each line with its version. */
function portfolioLines(models: RawModelSummary[]): OfferPlanLineRef[] {
  const declared = models.filter((m) => readLines(m).length > 0);
  return declared
    .sort((a, b) => (a.id ?? "").localeCompare(b.id ?? "", "en"))
    .flatMap((m) =>
      readLines(m).map((line) =>
        declared.length === 1
          ? line
          : { ...line, lineId: m.id + "@" + m.version + ":" + line.lineId },
      ),
    );
}

function modelList(payload: unknown): RawModelSummary[] {
  const models = (payload as { models?: unknown } | null | undefined)?.models;
  return Array.isArray(models) ? models : [];
}

/** The offer lines of the models the shop activated (`/api/merchant/commerce/models/active`), built-in ones included. */
export const activeBusinessLines = (payload: unknown) =>
  portfolioLines(modelList(payload));

/** Resolve an explicit Studio focus or the full tenant portfolio of `/store-api/commerce/models`. */
export function extractActiveOfferPlanLines(
  payload: unknown,
  options?: { modelId?: string },
): OfferPlanLineRef[] {
  const list = modelList(payload);
  if (options?.modelId)
    return readLines(list.find((m) => m.id === options.modelId));
  // With no explicit focus, expose every deployed custom model in a stable order.
  // Never pick a business because it happened to be first in a database response.
  const custom = portfolioLines(list.filter((m) => m?.source !== "builtin"));
  if (custom.length) return custom;
  const declared = list.filter((m) => readLines(m).length > 0);
  return declared.length === 1 ? readLines(declared[0]) : [];
}

/** Unique commitment identifiers; the Studio registry orders the sidebar by them without knowing model names. */
export function extractActiveCommitments(
  lines: readonly OfferPlanLineRef[],
): string[] {
  return [...new Set(lines.map((l) => l.commitment))];
}
