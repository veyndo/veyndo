/** What the published offer of a business model promises, line by line, with the number of its records in the shop and the way to them. */
import { Button } from "../../../../../frontend/src/kit/ui";
import { withQuery } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import type { StatedRelation } from "./RelationStates";
import { recordHeading } from "./record-columns";
import {
  kindOfCommitment,
  type RecordKind,
  type RecordPage,
} from "./record-lists";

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
  /** The version on sale. */
  version?: string;
  /** The highest version the shop published itself. */
  latestVersion?: string;
  source?: string;
  /** What the shop published with the model; the parts of a composition can state relations. */
  parameters?: { relations?: StatedRelation[] };
  offerPlan?: {
    authority?: string;
    lines?: DynamicOfferLine[];
  } | null;
};

function chargeLabel(line: DynamicOfferLine): string {
  const parts = [line.charge];
  if (line.period) parts.push(line.period);
  if (line.timing) parts.push(line.timing);
  return parts.join(" · ");
}

/** The exact number the list of these records has, or why there is none. It is never guessed as zero. */
function RecordTotal({
  kind,
  model,
  request,
  changes,
}: {
  kind: RecordKind;
  model: string;
  request: RequestFn;
  changes?: number;
}) {
  const { m } = useModularText();
  const { number } = useLocale();
  const page = useRead<RecordPage>(
    request,
    withQuery(`/api/merchant/commerce/records/${kind}`, { model, limit: 1 }),
    { version: changes },
  );
  if (page.status === "error")
    return m(
      (page.error as { status?: number }).status === 403
        ? "recordsWithheld"
        : "recordsUnavailable",
    );
  return typeof page.data?.total === "number"
    ? number(page.data.total)
    : m("loading");
}

export function DynamicModelWorkspace({
  models,
  commitments,
  request,
  changes,
  onOpen,
}: {
  /** The models whose offers are shown; their lines carry the model's name when there are several. */
  models: DynamicModelSummary[];
  /** Only lines with one of these promises. */
  commitments?: string[];
  request: RequestFn;
  /** A new number counts again. */
  changes?: number;
  /** Opens the records behind a line. */
  onOpen?: (kind: RecordKind, model: string) => void;
}) {
  const { m, modelName } = useModularText();
  const lines = models.flatMap((model) =>
    model.offerPlan?.authority === "declared_model"
      ? (model.offerPlan.lines ?? [])
          .filter(
            (line) => !commitments || commitments.includes(line.commitment),
          )
          .map((line) => ({ model, line }))
      : [],
  );
  return (
    <section className="panel" aria-label={m("workspaceHeading")}>
      <h2>{m("workspaceHeading")}</h2>
      <p>{m("workspaceHint")}</p>
      {lines.length === 0 ? (
        <p>{m("workspaceEmpty")}</p>
      ) : (
        <ul className="dynamic-model-workspace-grid">
          {lines.map(({ model, line }) => {
            const kind = kindOfCommitment(line.commitment);
            return (
              <li
                key={`${model.id}:${line.lineId}`}
                data-commitment={line.commitment}
                data-charge={line.charge}
              >
                <strong>
                  {models.length > 1
                    ? `${modelName(model.id, model.title)}: ${line.lineId}`
                    : line.lineId}
                </strong>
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
                  <span>{m(recordHeading[kind])}: </span>
                  <strong>
                    <RecordTotal
                      kind={kind}
                      model={model.id}
                      request={request}
                      changes={changes}
                    />
                  </strong>
                </div>
                {onOpen && (
                  <Button type="button" onClick={() => onOpen(kind, model.id)}>
                    {m("workspaceOpenRecords")}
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
