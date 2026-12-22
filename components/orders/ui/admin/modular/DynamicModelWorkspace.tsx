/** Schema-driven Admin workspace panel generated directly from a compiled model's `offerPlan.lines` and live entity counts (V5 ADM2). */
import { Button } from "../../../../../frontend/src/kit/ui";
import type { DynamicOverviewCounts, RecordCount } from "./business-overview";
import { useModularText } from "./modular-i18n";

export type DynamicOfferLine = {
  lineId: string;
  commitment: string;
  charge: string;
  period?: string | null;
  timing?: string | null;
  resourceType?: string | null;
  resourceKey?: string | null;
  requiresSlot?: boolean;
  tariff?: Record<string, unknown> | null;
};

export type DynamicModelSummary = {
  id: string;
  title?: string;
  version?: string;
  source?: string;
  offerPlan?: {
    authority?: string;
    lines?: DynamicOfferLine[];
  } | null;
};

function countForCommitment(
  commitment: string,
  counts: DynamicOverviewCounts,
): RecordCount {
  switch (commitment) {
    case "loan_and_return":
      return counts.rentals;
    case "reserve_window":
      return counts.pools;
    case "grant_access":
      return counts.entitlements;
    case "meter_usage":
      return counts.usagePeriods;
    case "split_settlement":
      return counts.splits;
    default:
      return counts.agreements;
  }
}

function chargeLabel(line: DynamicOfferLine): string {
  const parts = [line.charge];
  if (line.period) parts.push(line.period);
  if (line.timing) parts.push(line.timing);
  return parts.join(" · ");
}

export function DynamicModelWorkspace({
  model,
  counts,
  onFocusCommitment,
}: {
  model?: DynamicModelSummary | null;
  counts: DynamicOverviewCounts;
  onFocusCommitment?: (commitment: string, resourceKey?: string | null) => void;
}) {
  const { m } = useModularText();
  const lines =
    model?.offerPlan?.authority === "declared_model"
      ? (model.offerPlan.lines ?? [])
      : [];
  return (
    <section className="panel" aria-label={m("workspaceHeading")}>
      <h2>{m("workspaceHeading")}</h2>
      <p>{m("workspaceHint")}</p>
      {lines.length === 0 ? (
        <p>{m("workspaceEmpty")}</p>
      ) : (
        <ul className="dynamic-model-workspace-grid">
          {lines.map((line) => {
            const liveCount = countForCommitment(line.commitment, counts);
            return (
              <li
                key={line.lineId}
                data-commitment={line.commitment}
                data-charge={line.charge}
              >
                <strong>{line.lineId}</strong>
                <div>
                  <span>{m("workspaceCommitment")}: </span>
                  <code>{line.commitment}</code>
                </div>
                <div>
                  <span>{m("workspaceCharge")}: </span>
                  <code>{chargeLabel(line)}</code>
                </div>
                {line.resourceType && (
                  <div>
                    <span>{m("workspaceResource")}: </span>
                    <code>
                      {line.resourceKey
                        ? `${line.resourceType}:${line.resourceKey}`
                        : line.resourceType}
                    </code>
                  </div>
                )}
                {line.requiresSlot && <div>{m("workspaceSlotRequired")}</div>}
                <div>
                  <span>{m("workspaceLiveRecords")}: </span>
                  <strong>
                    {typeof liveCount === "number"
                      ? liveCount
                      : m(
                          liveCount === "withheld"
                            ? "recordsWithheld"
                            : "recordsUnavailable",
                        )}
                  </strong>
                </div>
                {onFocusCommitment && (
                  <Button
                    type="button"
                    tone="secondary"
                    onClick={() =>
                      onFocusCommitment(line.commitment, line.resourceKey)
                    }
                  >
                    {m("workspaceFocusAction")}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
