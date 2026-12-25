/** What the published offer of a business model promises, line by line, with the number of its records in the shop and the way to them. */
import { Button, Card } from "../../../../../frontend/src/kit/ui";
import { withQuery } from "../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import type { ModelRelation } from "./model-relation";
import type { MissingForSale } from "./NotForSale";
import { usePromiseText } from "./promise-i18n";
import { recordHeading } from "./record-columns";
import {
  kindOfCommitment,
  type RecordKind,
  type RecordPage,
} from "./record-lists";
import "./modular.css";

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
  /** Whether customers can buy it now, and for a merchant what it lacks for that. */
  buyable?: boolean;
  missing?: MissingForSale[];
  /** What the shop published with the model; the parts of a composition can state relations. */
  parameters?: { relations?: ModelRelation[] };
  offerPlan?: {
    authority?: string;
    lines?: DynamicOfferLine[];
  } | null;
};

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
  /** The models whose offers are shown; their lines carry the name of the offer when there are several, and the ID of the model where two offers have one name. */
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
  const { lineName, billing, resource } = usePromiseText();
  const lines = models.flatMap((model) =>
    model.offerPlan?.authority === "declared_model"
      ? (model.offerPlan.lines ?? [])
          .filter(
            (line) => !commitments || commitments.includes(line.commitment),
          )
          .map((line) => ({ model, line }))
      : [],
  );
  const names = models.map((model) => modelName(model.id, model.title));
  const heading = m(
    models.length > 1 ? "workspaceHeadingAll" : "workspaceHeading",
  );
  return (
    <Card level={2} title={heading} aria-label={heading}>
      <p>{m("workspaceHint")}</p>
      {lines.length === 0 ? (
        <p>{m("workspaceEmpty")}</p>
      ) : (
        <ul className="model-list">
          {lines.map(({ model, line }) => {
            const kind = kindOfCommitment(line.commitment);
            return (
              <li
                key={`${model.id}:${line.lineId}`}
                data-commitment={line.commitment}
                data-charge={line.charge}
              >
                <strong>
                  {models.length > 1 && `${modelName(model.id, model.title)}: `}
                  {lineName(line, model.offerPlan?.lines ?? [])}
                </strong>
                {names.filter(
                  (name) => name === modelName(model.id, model.title),
                ).length > 1 && (
                  <>
                    {" "}
                    <code>{model.id}</code>
                  </>
                )}
                <ul className="model-facts">
                  <li>
                    {m("workspaceCharge")}: <strong>{billing(line)}</strong>
                  </li>
                  {line.resourceType && (
                    <li>
                      {m("workspaceResource")}:{" "}
                      <strong>
                        {resource(line.resourceType, line.resourceKey)}
                      </strong>
                    </li>
                  )}
                  {line.requiresSlot && <li>{m("workspaceSlotRequired")}</li>}
                  <li>
                    {m(recordHeading[kind])}:{" "}
                    <strong>
                      <RecordTotal
                        kind={kind}
                        model={model.id}
                        request={request}
                        changes={changes}
                      />
                    </strong>
                  </li>
                </ul>
                {onOpen && (
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => onOpen(kind, model.id)}
                  >
                    {m("workspaceOpenRecords")}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}
