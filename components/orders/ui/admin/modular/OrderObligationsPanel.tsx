/** What an order still owes, on the order page: every agreed step with its state, who owes it, when it is due and the next action this member may take. */
import {
  Badge,
  Button,
  Card,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import { useState } from "react";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import { useRecordText } from "./record-i18n";
import RecordActions from "./RecordActions";
import type { Offer, RecordKind } from "./record-lists";
import "../../../../../frontend/src/shared/glass/glass.css";

type Obligation = {
  nodeKey: string;
  type: string;
  state: string;
  debtor: string;
  creditor: string;
  /** The open steps that come first. */
  waitsFor: string[];
  dueAt: number | null;
  /** When the shop itself marked the step overdue. */
  overdueAt: number | null;
  record: {
    kind: RecordKind;
    id: string;
    /** What the record is about, such as the rented machine. */
    name: string | null;
    state: string | null;
  } | null;
  actions: Offer[];
};
export type OrderObligations = {
  orderId: string;
  /** Without an agreement nothing is recorded about what the order owes. */
  agreed: boolean;
  model: { id: string; version: string; title?: string } | null;
  open: number;
  obligations: Obligation[];
  create: Offer[];
  withheld: string[];
};

/** The order page keeps its own controls below; a step taken there shows up here with the next read. */
const REFRESH = 15_000;
/** Steps of payment and delivery, which the order page itself offers. */
const onOrderPage = [
  "veyndo:allocation:reserve",
  "veyndo:ledger:receivable",
  "veyndo:effect:psp.capture",
  "veyndo:obligation:shipment",
  "veyndo:attest:delivery",
  "veyndo:commitment:deliver",
];
const tone: Record<string, "accent" | "positive" | "neutral"> = {
  ready: "accent",
  satisfied: "positive",
};
/** What can be done now comes first, and among that what is due earliest. */
const byUrgency = (a: Obligation, b: Obligation) =>
  Number(b.state === "ready") - Number(a.state === "ready") ||
  (a.dueAt ?? Infinity) - (b.dueAt ?? Infinity) ||
  0;
const isOpen = (step: Obligation) =>
  step.state === "ready" || step.state === "pending";

export default function OrderObligationsPanel({
  context: { orderId },
}: {
  context: { orderId: string };
}) {
  const { request } = useStudio();
  const { r, dutyName, dutyState, partyName } = useRecordText();
  const { m, stateName, modelName } = useModularText();
  const { date } = useLocale();
  const [done, setDone] = useState("");
  const read = useRead<OrderObligations>(
    request,
    `/api/merchant/commerce/orders/${encodeURIComponent(orderId)}/obligations`,
    { refetchMs: REFRESH },
  );
  const reload = () => void read.refetch();
  const owed = read.status === "error" ? undefined : read.data;
  const nameOf = (key: string) => {
    const step = owed?.obligations.find((one) => one.nodeKey === key);
    return step ? dutyName(step.type) : key;
  };
  const steps = (offers: Offer[], name: string) => (
    <RecordActions
      offers={offers}
      name={name}
      request={request}
      onDone={(step) => {
        setDone(r("done", { step: `${step} (${name})` }));
        reload();
      }}
      onStale={reload}
    />
  );
  const row = (step: Obligation) => {
    const open = isOpen(step);
    return (
      <tr key={step.nodeKey} data-obligation={step.type}>
        <td>
          {dutyName(step.type)}
          {step.record && (
            <small className="grid-secondary">
              {[
                step.record.name,
                step.record.state && stateName(step.record.state),
              ]
                .filter(Boolean)
                .join(" · ")}
            </small>
          )}
        </td>
        <td data-label={r("dutyState")}>
          <Badge tone={tone[step.state] ?? "neutral"}>
            {dutyState(step.state)}
          </Badge>
          {open && step.waitsFor.length > 0 && (
            <small className="grid-secondary">
              {r("waitsFor", {
                steps: step.waitsFor.map(nameOf).join(", "),
              })}
            </small>
          )}
        </td>
        <td data-label={r("dutyParty")}>{partyName(step.debtor)}</td>
        <td data-label={r("dutyDue")}>
          {step.dueAt
            ? date(new Date(step.dueAt * 1000).toISOString())
            : r("noDate")}
          {step.overdueAt && (
            <small className="grid-secondary">
              {r("markedOverdue", {
                date: date(new Date(step.overdueAt * 1000).toISOString()),
              })}
            </small>
          )}
        </td>
        <td data-label={r("actions")}>
          {step.actions.length
            ? steps(step.actions, step.record?.name ?? dutyName(step.type))
            : step.state === "ready" && onOrderPage.includes(step.type)
              ? r("elsewhere")
              : r("noStep")}
        </td>
      </tr>
    );
  };
  const table = (list: Obligation[]) => (
    <div style={{ overflowX: "auto" }}>
      <table className="vy-pat-table is-cards">
        <thead>
          <tr>
            {[
              r("duty"),
              r("dutyState"),
              r("dutyParty"),
              r("dutyDue"),
              r("actions"),
            ].map((label) => (
              <th key={label} scope="col">
                {label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>{list.map(row)}</tbody>
      </table>
    </div>
  );
  const open = (owed?.obligations.filter(isOpen) ?? []).sort(byUrgency);
  const closed = owed?.obligations.filter((step) => !isOpen(step)) ?? [];
  return (
    <Card
      level={2}
      title={r("owedTitle")}
      aria-label={r("owedTitle")}
      actions={
        owed &&
        steps(
          owed.create,
          owed.model ? owed.model.title || modelName(owed.model.id) : "",
        )
      }
    >
      <Stack>
        {read.status === "error" ? (
          <Notice
            tone="danger"
            title={r("owedFailed")}
            action={
              <Button type="button" onClick={reload}>
                {m("retry")}
              </Button>
            }
          >
            {read.error instanceof Error
              ? read.error.message
              : String(read.error)}
          </Notice>
        ) : !owed ? (
          <Spinner label={r("loadingOwed")} />
        ) : !owed.agreed ? (
          <p>{r("owedNoAgreement")}</p>
        ) : (
          <>
            {done && <Notice tone="positive">{done}</Notice>}
            <p>
              {open.length
                ? r("owedCount", {
                    open: open.length,
                    all: owed.obligations.length,
                  })
                : r("owedNone")}
            </p>
            {open.length > 0 && table(open)}
            {owed.withheld.includes("splits") &&
              open.some((step) => /settlement/.test(step.type)) && (
                <p>{r("owedWithheld")}</p>
              )}
            {closed.length > 0 && (
              <details>
                <summary>{r("owedDone", { count: closed.length })}</summary>
                {table(closed)}
              </details>
            )}
          </>
        )}
      </Stack>
    </Card>
  );
}
