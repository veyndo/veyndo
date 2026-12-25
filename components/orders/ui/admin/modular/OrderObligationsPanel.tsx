/** What an order still owes, on the order page: every agreed step with its state, who owes it, when it is due and the next action this member may take. */
import {
  Badge,
  Button,
  Card,
  Notice,
  Spinner,
  Stack,
} from "../../../../../frontend/src/kit/ui";
import {
  dueDayText,
  momentText,
  periodText,
} from "../../../../../frontend/src/kit/storefront";
import { useState } from "react";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import { useRead } from "../../../../../frontend/src/admin/shell/useRead";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useModularText } from "./modular-i18n";
import PartnerAccountNotes from "./PartnerAccountNotes";
import { usePartyName } from "./partner-companies";
import { useRecordText } from "./record-i18n";
import RecordActions from "./RecordActions";
import type { Offer, RecordKind, SplitShare } from "./record-lists";
import "../../../../../frontend/src/shared/glass/glass.css";

type Obligation = {
  nodeKey: string;
  type: string;
  state: string;
  debtor: string;
  creditor: string;
  /** The partner companies that do the step for the shop. */
  partners?: string[];
  /** The open steps that come first. */
  waitsFor: string[];
  dueAt: number | null;
  /** The day it is due, for a step promised for a day and not for a moment. */
  dueOn?: string;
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
/** A part of the offer the order was sold as. */
type Part = {
  part: string;
  /** What the buyer read; a part a fact added later was never in the cart. */
  title?: string;
  lines: string[];
  state: "waiting" | "running" | "fulfilled" | "ended" | "withdrawn";
  since?: string;
  /** The part it ended with. */
  because?: string;
  actions: Offer[];
};
export type OrderObligations = {
  orderId: string;
  /** Without an agreement nothing is recorded about what the order owes. */
  agreed: boolean;
  model: { id: string; version: string; title?: string } | null;
  open: number;
  obligations: Obligation[];
  /** Only for an offer with several parts. */
  parts?: Part[];
  /** Partners whose account goes on after the payout, because money of the order was refunded or a debt was set off. */
  afterPayout?: (SplitShare & { periodKey?: string; currency: string })[];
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
/** A hire of a composed offer, and the step of its own that hands the thing over where access or use begins with it. */
const LOAN = "veyndo:commitment:loan_and_return";
const HAND_OVER = "veyndo:rental:handover";
const tone: Record<string, "accent" | "positive" | "neutral"> = {
  ready: "accent",
  satisfied: "positive",
};
/** What can be done now comes first, and among that what is due earliest. */
const byUrgency = (a: Obligation, b: Obligation) =>
  Number(standing(b) === "ready") - Number(standing(a) === "ready") ||
  (a.dueAt ?? Infinity) - (b.dueAt ?? Infinity) ||
  0;
const isOpen = (step: Obligation) =>
  step.state === "ready" || step.state === "pending";
/** How a step stands for the reader: nothing can be done about one that waits for another. */
const standing = (step: Obligation) =>
  step.state === "ready" && step.waitsFor.length ? "pending" : step.state;

export default function OrderObligationsPanel({
  context: { orderId },
}: {
  context: { orderId: string };
}) {
  const { request } = useStudio();
  const { r, dutyName, dutyState, partState, partyName } = useRecordText();
  const { m, stateName, modelName, partName: named } = useModularText();
  const { locale } = useLocale();
  const [done, setDone] = useState("");
  const read = useRead<OrderObligations>(
    request,
    `/api/merchant/commerce/orders/${encodeURIComponent(orderId)}/obligations`,
    { refetchMs: REFRESH },
  );
  const reload = () => void read.refetch();
  const owed = read.status === "error" ? undefined : read.data;
  const obligations = owed?.obligations ?? [];
  /** What is to do. A hire that is handed over in a step of its own is only taken back in the other one. */
  const stepName = (step: Obligation) =>
    step.type === LOAN &&
    obligations.some(
      (one) =>
        one.type === HAND_OVER && one.nodeKey.startsWith(`${step.nodeKey}:`),
    )
      ? r("takeBack")
      : dutyName(step.type);
  const nameOf = (key: string) => {
    const step = obligations.find((one) => one.nodeKey === key);
    return step ? stepName(step) : key;
  };
  /** A moment of the order. It can lie in another year than today, so it always names its own. */
  const moment = (seconds: number) =>
    momentText(locale, seconds, { year: true });
  const since = (at: string) => moment(Date.parse(at) / 1000);
  const parts = owed?.parts ?? [];
  const afterPayout = owed?.afterPayout ?? [];
  const partner = usePartyName(
    request,
    afterPayout.length > 0 ||
      (owed?.obligations.some((step) => step.partners?.length) ?? false),
  );
  const sold = owed?.model?.title;
  const partName = (id: string) => {
    const title = parts.find((one) => one.part === id)?.title;
    if (!title) return named(id);
    // Every part belongs to the offer of this order, so its name is not repeated in front of each.
    return sold && title.startsWith(`${sold} – `)
      ? title.slice(sold.length + 3)
      : title;
  };
  /** What a step is about: the parts as the buyer read them, and the thing of the shop where no part names it. */
  const about = (step: Obligation) => {
    const named = parts
      .filter((one) => one.lines.includes(step.nodeKey))
      .map((one) => partName(one.part));
    const thing = step.record?.name;
    return thing &&
      !named.some((name) => name.toLowerCase().includes(thing.toLowerCase()))
      ? [...named, thing]
      : named;
  };
  const steps = (offers: Offer[], name: string) => (
    <RecordActions
      offers={offers}
      name={name}
      partName={partName}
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
          {stepName(step)}
          {(step.record || parts.length > 0) && (
            <small className="grid-secondary">
              {[
                ...about(step),
                step.record?.state && stateName(step.record.state),
              ]
                .filter(Boolean)
                .join(" · ")}
            </small>
          )}
        </td>
        <td data-label={r("dutyState")}>
          <Badge tone={tone[standing(step)] ?? "neutral"}>
            {dutyState(standing(step))}
          </Badge>
          {open && step.waitsFor.length > 0 && (
            <small className="grid-secondary">
              {r("waitsFor", {
                steps: step.waitsFor.map(nameOf).join(", "),
              })}
            </small>
          )}
        </td>
        <td data-label={r("dutyParty")}>
          {step.partners?.length ? (
            <>
              {step.partners
                .map((id) => partner(id, r("partnerCompany")))
                .join(", ")}
              <small className="grid-secondary">{r("forTheShop")}</small>
            </>
          ) : (
            partyName(step.debtor)
          )}
        </td>
        <td data-label={r("dutyDue")}>
          {step.dueOn
            ? dueDayText(locale, step.dueOn)
            : step.dueAt
              ? moment(step.dueAt)
              : r("noDate")}
          {step.overdueAt && (
            <small className="grid-secondary">
              {r("markedOverdue", {
                date: moment(step.overdueAt),
              })}
            </small>
          )}
        </td>
        <td data-label={r("actions")}>
          {step.actions.length
            ? steps(step.actions, about(step).at(-1) ?? stepName(step))
            : standing(step) === "ready" && onOrderPage.includes(step.type)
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
  const partRow = (one: Part) => (
    <tr key={one.part} data-part={one.part}>
      <td>{partName(one.part)}</td>
      <td>
        <Badge tone={one.state === "running" ? "accent" : "neutral"}>
          {partState(one.state)}
        </Badge>
        {one.since && (
          <small className="grid-secondary">
            {one.because
              ? r("partSinceWith", {
                  date: since(one.since),
                  part: partName(one.because),
                })
              : r("partSince", { date: since(one.since) })}
          </small>
        )}
      </td>
      <td>
        {one.actions.length
          ? steps(one.actions, partName(one.part))
          : r("noStep")}
      </td>
    </tr>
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
            {parts.length > 0 && (
              <div style={{ overflowX: "auto" }}>
                <table className="vy-pat-table" aria-label={r("parts")}>
                  <thead>
                    <tr>
                      {[r("part"), r("dutyState"), r("actions")].map(
                        (label) => (
                          <th key={label} scope="col">
                            {label}
                          </th>
                        ),
                      )}
                    </tr>
                  </thead>
                  <tbody>{parts.map(partRow)}</tbody>
                </table>
              </div>
            )}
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
            {afterPayout.length > 0 && (
              <section aria-label={r("afterPayout")}>
                <h3>{r("afterPayout")}</h3>
                <Stack gap="2" role="list">
                  {afterPayout.map((share) => (
                    <Stack
                      key={`${share.partyId}:${share.periodKey ?? ""}`}
                      role="listitem"
                      direction="row"
                      align="center"
                      gap="3"
                      wrap
                    >
                      <span>
                        <strong>{partner(share.partyId)}</strong>
                        {share.periodKey && (
                          <small className="grid-secondary">
                            {r("useOf", {
                              period: periodText(locale, share.periodKey),
                            })}
                          </small>
                        )}
                      </span>
                      <span>
                        <Badge
                          tone={
                            share.state === "to_recover" ? "accent" : "neutral"
                          }
                        >
                          {stateName(share.state)}
                        </Badge>
                        <PartnerAccountNotes
                          account={share}
                          state={share.state}
                          currency={share.currency}
                        />
                      </span>
                      {steps(share.actions, partner(share.partyId))}
                    </Stack>
                  ))}
                </Stack>
              </section>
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
