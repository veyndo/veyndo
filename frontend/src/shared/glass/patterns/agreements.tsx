/** Interface patterns over quotes, agreements and what they owe: reviewing, consenting, changing, and following them. */
import { useState } from "react";
import {
  Badge,
  Button,
  Checkbox,
  Field,
  Select,
  TextArea,
  TextInput,
} from "../../../kit/ui";
import { storefrontText } from "../../../kit/storefront";
import { tariffText } from "../../commerce/agreed-terms";
import { useOperationsText } from "../../i18n/operations-i18n";
import {
  RECORD_KINDS,
  changedPositions,
  laneOf,
  type AgreementView,
  type Duty,
  type RecordRow,
  type TermPosition,
} from "../pattern-data";
import { attestationArgs } from "../pattern-input";
import {
  Empty,
  Meter,
  PatternTable,
  PatternValues,
  Remainder,
  Shown,
  usePatternFormat,
  usePatternView,
} from "../pattern-view";

const isOwed = (duty: Duty) =>
  duty.state === "ready" || duty.state === "pending";
const isAsked = (duty: Duty) => duty.state !== "cancelled";

/** An obligation by its type; one without a word of its own keeps the key the agreement gives it. */
function useDutyName() {
  const { o } = useOperationsText();
  return (duty: Pick<Duty, "type" | "key">) => {
    const name = o(duty.type);
    return name === duty.type ? duty.key : name;
  };
}

export function QuoteReview() {
  const { t, money, time } = usePatternFormat();
  const { data, actions, busy, shows, consents, run } = usePatternView();
  const commit = actions.find(
    (action) => action.executable && action.verb === "commit_agreement",
  );
  return (
    <Shown
      source={data.quote}
      empty="noQuote"
      isEmpty={(quote) => quote === null}
    >
      {(quote) => {
        const agreed =
          !shows("consent_acceptance") || consents.has(`quote:${quote!.id}`);
        return (
          <div className="vy-pat-list" data-quote={quote!.id}>
            <PatternValues
              rows={[
                ...quote!.lines.map((line) => ({
                  label: t("quoteLine", {
                    quantity: line.quantity,
                    price: money(line.unit),
                  }),
                  value: money(line.total),
                })),
                ...(quote!.tax.minor
                  ? [{ label: t("tax"), value: money(quote!.tax) }]
                  : []),
                {
                  label: <strong>{t("total")}</strong>,
                  value: <strong>{money(quote!.total)}</strong>,
                },
              ]}
            />
            <p className="vy-glass-action-desc">
              {t("validUntil", { time: time(quote!.validUntil) })}
            </p>
            {commit && (
              <Button
                type="button"
                tone="primary"
                disabled={busy || !agreed}
                onClick={() => void run(commit, { quoteId: quote!.id })}
              >
                {t("acceptQuote")}
              </Button>
            )}
            {commit && !agreed && (
              <p className="vy-glass-action-desc">{t("consentFirst")}</p>
            )}
          </div>
        );
      }}
    </Shown>
  );
}

export function ConsentAcceptance() {
  const { t, money } = usePatternFormat();
  const { data, actions, busy, consents, setConsent, run } = usePatternView();
  const quote = data.quote.state === "ready" ? data.quote.value : null;
  const changes = actions.filter(
    (action) => action.executable && action.verb === "accept_amendment",
  );
  if (!quote && !changes.length) return <Empty text="noConsent" />;
  return (
    <div className="vy-pat-list">
      {quote && (
        <Checkbox
          label={t("consentQuote", { total: money(quote.total) })}
          checked={consents.has(`quote:${quote.id}`)}
          onChange={(e) => setConsent(`quote:${quote.id}`, e.target.checked)}
        />
      )}
      {changes.map((change) => {
        // The digest names exactly the change that is consented to.
        const subject = `change:${String(change.defaults.proposalDigest)}`;
        return (
          <div key={change.actionId} className="vy-pat-row">
            <Checkbox
              label={t("consentAmendment", {
                title: String(change.defaults.amendmentId),
              })}
              checked={consents.has(subject)}
              onChange={(e) => setConsent(subject, e.target.checked)}
            />
            <Button
              type="button"
              tone="secondary"
              disabled={busy || !consents.has(subject)}
              onClick={() => void run(change)}
            >
              {t("acceptChange")}
            </Button>
          </div>
        );
      })}
    </div>
  );
}

export function AmendmentEditor() {
  const { t } = usePatternFormat();
  const { data, actions, busy, run } = usePatternView();
  const [reason, setReason] = useState("");
  const propose = actions.find(
    (action) => action.executable && action.verb === "propose_amendment",
  );
  return (
    <Shown source={data.agreement} empty="noRecords">
      {() =>
        !propose ? (
          <Empty text="cannotPropose" />
        ) : (
          <div className="vy-pat-list">
            <Field label={t("amendmentLabel")}>
              <TextArea
                value={reason}
                onChange={(e) => setReason(e.target.value)}
              />
            </Field>
            <Button
              type="button"
              tone="secondary"
              disabled={busy || !reason.trim()}
              onClick={() =>
                void run(propose, { reason: reason.trim() }).then(
                  (outcome) => outcome.state === "done" && setReason(""),
                )
              }
            >
              {t("propose")}
            </Button>
          </div>
        )
      }
    </Shown>
  );
}

/** An agreed position with everything that can differ between two versions of it. */
export function usePositionText() {
  const { t, money, locale } = usePatternFormat();
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 2,
  });
  return ({ quantity, unit, total, tax, tariff, taxBps }: TermPosition) =>
    tariff
      ? [
          tariffText(tariff, locale, storefrontText(locale)),
          taxBps !== undefined &&
            t("taxRate", { rate: percent.format(taxBps / 10_000) }),
        ]
          .filter(Boolean)
          .join(", ")
      : `${quantity} × ${money(unit!)} = ${money(total!)}, ${t("withTax", { tax: money(tax!) })}`;
}

export function DiffSummary() {
  const { t } = usePatternFormat();
  const { data } = usePatternView();
  const text = usePositionText();
  return (
    <Shown source={data.agreement} empty="noRecords">
      {(agreement) => {
        const changed = changedPositions(agreement.terms);
        return agreement.terms.length === 0 ? (
          <Empty text="noTerms" />
        ) : changed.length === 0 ? (
          <Empty text="noChange" />
        ) : (
          <PatternTable
            label={t("pat_diff_summary")}
            head={[t("position"), t("before"), t("after")]}
            rows={changed.map((position) => ({
              id: position.key,
              cells: [
                position.key,
                position.before ? text(position.before) : "–",
                position.after ? text(position.after) : "–",
              ],
            }))}
          />
        );
      }}
    </Shown>
  );
}

function RecordValue({ row }: { row: RecordRow }) {
  const { money } = usePatternFormat();
  if (row.amount) return <>{money(row.amount)}</>;
  if (!row.count) return <>–</>;
  return (
    <>
      {row.count.value}
      {row.count.of !== undefined && ` / ${row.count.of}`}
    </>
  );
}

export function RecordTable() {
  const { t, span, stateName } = usePatternFormat();
  const { data, kind, setKind, openAgreement } = usePatternView();
  return (
    <div className="vy-pat-list">
      <Field label={t("records")}>
        <Select
          value={kind}
          onChange={(e) =>
            setKind(RECORD_KINDS.find((one) => one === e.target.value) ?? kind)
          }
        >
          {RECORD_KINDS.map((one) => (
            <option key={one} value={one}>
              {t(`kind_${one}`)}
            </option>
          ))}
        </Select>
      </Field>
      <Shown
        source={data.records}
        empty="noRecords"
        isEmpty={(list) => list.rows.length === 0}
      >
        {({ rows, total }) => (
          <>
            <PatternTable
              label={t(`kind_${kind}`)}
              head={[
                t("record"),
                t("order"),
                t("state"),
                t("period"),
                kind === "agreements"
                  ? t("openDuties")
                  : kind === "rentals"
                    ? t("deposit")
                    : kind === "splits"
                      ? t("value")
                      : t("quantity"),
              ]}
              rows={rows.map((row) => ({
                id: row.id,
                cells: [
                  row.agreement ? (
                    <Button
                      type="button"
                      tone="ghost"
                      onClick={() => openAgreement(row.agreement!)}
                    >
                      {row.name}
                    </Button>
                  ) : (
                    row.name
                  ),
                  row.order ?? "–",
                  stateName(row.state),
                  row.period ? span(row.period) || "–" : "–",
                  <RecordValue row={row} />,
                ],
              }))}
            />
            <Remainder shown={rows.length} total={total} />
          </>
        )}
      </Shown>
    </div>
  );
}

export function DetailDrawer() {
  const { t, time, stateName } = usePatternFormat();
  const dutyName = useDutyName();
  const { data } = usePatternView();
  return (
    <Shown source={data.agreement} empty="noRecords">
      {(agreement) => (
        <div className="vy-pat-list" data-agreement={agreement.id}>
          <PatternValues
            rows={[
              { label: t("agreement"), value: agreement.id },
              { label: t("business"), value: agreement.model },
              { label: t("state"), value: stateName(agreement.state) },
              ...(agreement.orderId
                ? [{ label: t("order"), value: agreement.orderId }]
                : []),
              { label: t("parties"), value: agreement.parties.join(", ") },
            ]}
          />
          {agreement.duties.length > 0 && (
            <ul className="vy-pat-plain">
              {agreement.duties.map((duty) => (
                <li key={duty.id}>
                  {dutyName(duty)} · {stateName(duty.state)}
                  {duty.dueAt && ` · ${t("dueOn", { time: time(duty.dueAt) })}`}
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </Shown>
  );
}

export function AgreementBoard() {
  const { t } = usePatternFormat();
  const { data, openAgreement } = usePatternView();
  const lanes = [
    ["ready", t("laneReady")],
    ["waiting", t("laneWaiting")],
    ["done", t("laneDone")],
  ] as const;
  return (
    <Shown
      source={data.agreements}
      empty="noRecords"
      isEmpty={(list) => list.rows.length === 0}
    >
      {({ rows, total }) => (
        <div className="vy-pat-list">
          <div className="vy-pat-kanban">
            {lanes.map(([lane, name]) => {
              const inLane = rows.filter((row) => laneOf(row) === lane);
              return (
                <section
                  key={lane}
                  className="vy-pat-lane"
                  data-lane={lane}
                  aria-label={name}
                >
                  <strong>
                    {name} ({inLane.length})
                  </strong>
                  {inLane.map((row) => (
                    <Button
                      key={row.id}
                      type="button"
                      tone="ghost"
                      onClick={() => openAgreement(row.agreement!)}
                    >
                      {row.name}
                      {row.order && ` · ${row.order}`}
                    </Button>
                  ))}
                </section>
              );
            })}
          </div>
          <Remainder shown={rows.length} total={total} />
        </div>
      )}
    </Shown>
  );
}

export function LifecycleTimeline() {
  const { t, time, eventName } = usePatternFormat();
  const dutyName = useDutyName();
  const { data } = usePatternView();
  return (
    <Shown source={data.agreement} empty="noRecords">
      {(agreement) =>
        agreement.events.length === 0 ? (
          <Empty text="noEvents" />
        ) : (
          <ol className="vy-pat-rail" aria-label={t("pat_lifecycle_timeline")}>
            {agreement.events.map((event) => (
              <li key={event.id}>
                {time(Date.parse(event.at) / 1000)} · {dutyName(event.duty)} ·{" "}
                {event.type === event.duty.key
                  ? t("confirmed")
                  : eventName(event.type)}
              </li>
            ))}
          </ol>
        )
      }
    </Shown>
  );
}

function Checklist({ agreement }: { agreement: AgreementView }) {
  const { t, time, stateName } = usePatternFormat();
  const dutyName = useDutyName();
  const { actions, busy, run } = usePatternView();
  const [ticked, setTicked] = useState<readonly string[]>([]);
  const [note, setNote] = useState("");
  const confirmation = (duty: Duty) =>
    actions.find(
      (action) =>
        action.executable &&
        action.verb === "submit_attestation" &&
        action.defaults.obligationId === duty.id,
    );
  const chosen = agreement.duties.filter(
    (duty) => ticked.includes(duty.id) && confirmation(duty),
  );
  return (
    <div className="vy-pat-list">
      {agreement.duties.filter(isAsked).map((duty) => {
        const waits = duty.waitsFor.map((key) =>
          dutyName(
            agreement.duties.find((other) => other.key === key) ?? {
              key,
              type: key,
            },
          ),
        );
        const about = [
          stateName(duty.state),
          duty.dueAt && t("dueOn", { time: time(duty.dueAt) }),
          waits.length && t("waitsFor", { steps: waits.join(", ") }),
        ].filter(Boolean);
        const label = `${dutyName(duty)} · ${about.join(" · ")}`;
        return confirmation(duty) ? (
          <Checkbox
            key={duty.id}
            label={label}
            checked={ticked.includes(duty.id)}
            onChange={(e) =>
              setTicked((before) =>
                e.target.checked
                  ? [...before, duty.id]
                  : before.filter((id) => id !== duty.id),
              )
            }
          />
        ) : (
          <span key={duty.id} data-duty-state={duty.state}>
            {label}
          </span>
        );
      })}
      {agreement.duties.some(confirmation) && (
        <>
          <Field label={t("confirmNote")}>
            <TextInput value={note} onChange={(e) => setNote(e.target.value)} />
          </Field>
          <Button
            type="button"
            tone="secondary"
            disabled={busy || chosen.length === 0}
            onClick={() =>
              void (async () => {
                for (const duty of chosen) {
                  const action = confirmation(duty)!;
                  const outcome = await run(
                    action,
                    await attestationArgs(action, note),
                  );
                  if (outcome.state !== "done") return;
                }
                setTicked([]);
                setNote("");
              })()
            }
          >
            {t("confirmTicked")}
          </Button>
        </>
      )}
    </div>
  );
}

export function TaskChecklist() {
  const { data } = usePatternView();
  return (
    <Shown source={data.agreement} empty="noRecords">
      {(agreement) =>
        agreement.duties.some(isAsked) ? (
          <Checklist key={agreement.id} agreement={agreement} />
        ) : (
          <Empty text="noDuties" />
        )
      }
    </Shown>
  );
}

export function ProgressStepper() {
  const { t } = usePatternFormat();
  const dutyName = useDutyName();
  const { data } = usePatternView();
  return (
    <Shown source={data.agreement} empty="noRecords">
      {(agreement) => {
        const duties = agreement.duties.filter(isAsked);
        const done = duties.filter((duty) => !isOwed(duty)).length;
        return duties.length === 0 ? (
          <Empty text="noDuties" />
        ) : (
          <div className="vy-pat-list">
            <span>{t("doneOf", { done, all: duties.length })}</span>
            <Meter
              label={t("pat_progress_stepper")}
              value={done}
              max={duties.length}
            />
            <ol className="vy-pat-steps">
              {duties.map((duty) => (
                <li key={duty.id} data-done={!isOwed(duty)}>
                  {dutyName(duty)}{" "}
                  {duty.state === "ready" && (
                    <Badge tone="warning">{t("laneReady")}</Badge>
                  )}
                </li>
              ))}
            </ol>
          </div>
        );
      }}
    </Shown>
  );
}
