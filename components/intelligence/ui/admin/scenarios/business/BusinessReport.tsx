/** A simulated business as it went: who did what, what the shop answered, which records changed and what is left in the books. */
import {
  Badge,
  Button,
  Card,
  Notice,
  Stack,
  Tabs,
  type Tone,
} from "../../../../../../frontend/src/kit/ui";
import { useBusinessName, useBusinessText } from "./business-i18n";
import { useRecordNames } from "./business-names";
import type { BusinessRun, Result, Settings, Step } from "./business-types";

const tones: Record<string, Tone> = {
  done: "positive",
  refused: "accent",
  failed: "danger",
  breached: "danger",
  invalid: "warning",
  unknown: "warning",
};
const outcomes: Record<string, Tone> = {
  completed: "positive",
  rights_breached: "danger",
};
const undone = ["failed", "breached", "invalid", "unknown"];

export default function BusinessReport({
  run,
  onStop,
  onResume,
  onRepeat,
}: {
  run: BusinessRun;
  onStop: () => void;
  onResume: (run: BusinessRun) => void;
  onRepeat: (settings: Settings) => void;
}) {
  const t = useBusinessText();
  const word = useBusinessName();
  const result = run.preview?.scenario;
  const settings = result ?? run.scenario;
  if (!settings) return null;
  const steps = settings.steps ?? [];
  const active = ["queued", "running"].includes(run.state);
  return (
    <Stack as="article" gap="4" className="scenario-result">
      <header>
        <strong>
          {word(settings.business)} · {t(settings.decision)}
        </strong>
        {!result && (
          <Badge tone={active ? "accent" : "warning"}>{word(run.state)}</Badge>
        )}
      </header>
      {result && (
        <Notice tone={outcomes[result.outcome] ?? "neutral"}>
          {word(result.outcome)}
        </Notice>
      )}
      {run.state === "uncertain" && <Notice>{t("interrupted")}</Notice>}
      {run.error && run.state === "failed" && (
        <Notice tone="danger">{run.error.detail}</Notice>
      )}
      <div className="scenario-actions">
        {active && <Button onClick={onStop}>{t("stop")}</Button>}
        {["uncertain", "failed"].includes(run.state) && (
          <Button onClick={() => onResume(run)}>{t("resume")}</Button>
        )}
        <Button onClick={() => onRepeat(settings)}>{t("repeat")}</Button>
      </div>
      <Tabs
        label={t("byRole")}
        items={["everyone", ...settings.roles].map((name) => {
          const own =
            name === "everyone"
              ? steps
              : steps.filter((step) => step.role === name);
          return {
            id: name,
            label: `${word(name)} (${own.length})`,
            panel: <Steps steps={own} settings={settings} />,
          };
        })}
      />
      {result && <Books result={result} />}
    </Stack>
  );
}

/** What one role did, in order. */
function Steps({ steps, settings }: { steps: Step[]; settings: Settings }) {
  const t = useBusinessText();
  const count = (which: (step: Step) => boolean) => steps.filter(which).length;
  if (!steps.length) return <p>{t("noSteps")}</p>;
  return (
    <>
      <p>
        {t("roleSummary", {
          done: count((step) => step.result === "done"),
          refused: count((step) => step.result === "refused"),
          failed: count((step) => undone.includes(step.result)),
        })}
      </p>
      <ol aria-label={t("steps")}>
        {steps.map((step) => (
          <StepLine key={step.index} step={step} settings={settings} />
        ))}
      </ol>
    </>
  );
}

function StepLine({ step, settings }: { step: Step; settings: Settings }) {
  const t = useBusinessText();
  const word = useBusinessName();
  const names = useRecordNames(settings);
  const { target, amountMinor, quantity } = step.input;
  const facts = [
    !step.check && target && names.thing(target),
    amountMinor !== undefined && names.amount(amountMinor),
    quantity !== undefined && t("pieces", { count: quantity }),
  ].filter(Boolean);
  return (
    <li value={step.index + 1}>
      <Stack direction="row" align="center" gap="2" wrap>
        <span>{word(step.role)}:</span>
        <strong>{word(step.operation)}</strong>
        <Badge tone={tones[step.result]}>{word(step.result)}</Badge>
      </Stack>
      {!!facts.length && <p>{facts.join(" · ")}</p>}
      {step.check && <p>{t("check")}</p>}
      {step.decision.reason && (
        <p>
          {t("reason")} <q>{step.decision.reason}</q>
        </p>
      )}
      {step.problem && (
        <p>
          {t("answered")} <q>{step.problem.detail}</q> ({step.problem.status})
        </p>
      )}
      {step.lookedUp && <p>{t("lookedUp")}</p>}
      {!!(step.calls.length + step.changes.length) && (
        <details>
          <summary>
            {t("details", {
              changes: step.changes.length,
              calls: step.calls.length,
            })}
          </summary>
          <ul>
            {step.changes.map((change, position) => (
              <li key={position}>
                {names.subject(change)}: {names.value(change.from)} →{" "}
                <strong>{names.value(change.to)}</strong>
              </li>
            ))}
            {step.calls.map((call, position) => (
              <li key={`call-${position}`}>
                <code>
                  {call.via} {call.name} {call.status}
                </code>
              </li>
            ))}
          </ul>
        </details>
      )}
    </li>
  );
}

/** Orders, obligations and balances at the end. */
function Books({ result }: { result: Result }) {
  const t = useBusinessText();
  const names = useRecordNames(result);
  // The steps carry the readable name of every account they changed.
  const known = new Map(
    result.steps
      .flatMap((step) => step.changes)
      .filter((change) => change.record === "account")
      .map((change) => [change.id, change.name]),
  );
  const balances = Object.entries(result.accounts).filter(
    ([, balance]) => balance !== 0,
  );
  return (
    <>
      <div className="scenario-profiles" style={{ alignItems: "start" }}>
        {!!result.orders.length && (
          <Card title={t("orders")} level={4}>
            <ul>
              {result.orders.map((order) => (
                <li key={order.id}>
                  {names.thing(order.name)}: {names.amount(order.totalMinor)},{" "}
                  {order.openObligations
                    ? t("openDuties", { count: order.openObligations })
                    : t("allMet")}
                </li>
              ))}
            </ul>
          </Card>
        )}
        {!!balances.length && (
          <Card title={t("ledger")} level={4}>
            <ul>
              {balances.map(([id, balance]) => (
                <li key={id}>
                  {names.account(known.get(id) ?? id)}: {names.amount(balance)}
                </li>
              ))}
            </ul>
            <p>
              {t("signs")}{" "}
              {t(result.ledgerBalanced ? "balanced" : "unbalanced")}
            </p>
          </Card>
        )}
      </div>
      <p>
        {t("sequence", {
          seed: result.seed,
          digest: result.sequenceDigest.slice(0, 12),
        })}
        {result.decision === "model" &&
          ` · ${t("aiUsed", { used: result.aiCalls, limit: result.aiCallLimit })}`}
      </p>
    </>
  );
}
