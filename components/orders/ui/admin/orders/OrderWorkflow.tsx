/** Server-owned transitions: one source for permitted actions, labels, business guards, what the order still owes and which of it is confirmed here. */
import { formatMinorUnits } from "../../../../../frontend/src/kit/api";
import { Button } from "../../../../../frontend/src/kit/ui";
import { contentText } from "../../../../../frontend/src/shared/i18n/content-language";
import { useOperationsText } from "../../../../../frontend/src/shared/i18n/operations-i18n";
export type OrderAction = {
  id: string;
  kind: string;
  state: string;
  from: string;
  label?: Record<string, string>;
  enabled: boolean;
  reason?: string;
  deliveryIndex?: number;
  /** The most the shop can still record as paid back. */
  amountMinor?: number;
  /** The withdrawal whose goods arrived. */
  returnId?: string;
};
/** One step of the order's agreement that is neither done nor cancelled. */
export type OpenObligation = {
  nodeKey: string;
  obligation: string;
  line?: string;
  state: string;
  recorded: boolean;
  confirm?: StepConfirmation;
  /** What a refund still has to pay back. */
  owed?: { amountMinor: number; currency: string };
};
/** What records a step that is ready and that no payment, parcel or return settles. */
export type StepConfirmation =
  | { kind: "word" }
  | { kind: "rental"; id: string; action: string; revision: number };
const deliveries = ["veyndo:attest:delivery", "veyndo:commitment:deliver"];
/** A hire, and the step of its own that hands the thing over where the offer has one. */
const LOAN = "veyndo:commitment:loan_and_return";
const HAND_OVER = "veyndo:rental:handover";
export default function OrderWorkflow({
  order,
  busy,
  canEdit,
  onAction,
  onConfirm,
}: {
  order: any;
  busy: boolean;
  canEdit: boolean;
  onAction: (action: OrderAction) => void;
  onConfirm: (step: OpenObligation) => void;
}) {
  const { o, locale } = useOperationsText();
  const workflow = order.workflow;
  const state = workflow?.states.find((s: any) => s.id === order.state);
  const actions = (workflow?.actions ?? []).filter(
    (a: OrderAction) => a.kind === "order",
  ) as OrderAction[];
  const open: OpenObligation[] = workflow?.openObligations ?? [];
  /** A step without a word of its own, from an extension's offer, shows the name it has in the agreement. What is still to be delivered of a sale at the register is handed over there. */
  const step = ({ obligation, nodeKey, confirm }: OpenObligation) => {
    if (workflow?.atRegister && deliveries.includes(obligation))
      return o("handOver");
    // What was handed over, or is in a step of its own, only comes back here.
    const taken =
      (confirm?.kind === "rental" && confirm.action !== "handover") ||
      open.some((one) => one.obligation === HAND_OVER && one.line === nodeKey);
    if (obligation === LOAN && taken) return o("veyndo:rental:return");
    const word = o(obligation);
    return word === obligation ? nodeKey : word;
  };
  const title = (label?: Record<string, string>, fallback = "") =>
    contentText(label ?? {}, locale, workflow?.mainLocale ?? "en-GB") ||
    o(fallback);
  return (
    <section className="orders-workflow">
      <div>
        <small className="orders-eyebrow">{o("currentStatus")}</small>
        <h2>
          <span className="orders-status-dot" aria-hidden="true" />
          {title(state?.label, order.state)}
        </h2>
        <p>{o("workflowHint")}</p>
      </div>
      <div className="orders-next">
        <small className="orders-eyebrow">{o("nextStep")}</small>
        {actions.length ? (
          actions.map((action) => (
            <div className="workflow-choice" key={action.id}>
              <Button
                tone={action.state === "cancelled" ? "danger" : "primary"}
                disabled={busy || !canEdit || !action.enabled}
                onClick={() => onAction(action)}
              >
                {title(action.label, action.state)}{" "}
                <span aria-hidden="true">→</span>
              </Button>
              {action.reason && <small>{o(action.reason)}</small>}
            </div>
          ))
        ) : (
          <p>{o("noNextStep")}</p>
        )}
        {open.length > 0 && (
          <div>
            <small className="orders-eyebrow">{o("stillOpen")}</small>
            <ul aria-label={o("stillOpen")}>
              {open.map((entry) => (
                <li key={entry.nodeKey}>
                  {step(entry)}
                  {entry.owed && (
                    <strong>
                      {" "}
                      {formatMinorUnits(
                        entry.owed.amountMinor,
                        entry.owed.currency,
                        locale,
                      )}
                    </strong>
                  )}
                  {entry.recorded && (
                    <small> · {o("obligationRecorded")}</small>
                  )}
                  {entry.confirm && (
                    <>
                      {" "}
                      <Button
                        tone="secondary"
                        disabled={busy || !canEdit}
                        aria-label={`${o("confirmStep")}: ${step(entry)}`}
                        onClick={() => onConfirm(entry)}
                      >
                        {o("confirmStep")}
                      </Button>
                    </>
                  )}
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </section>
  );
}
