/** Suggestion card, automation switches and decision note for experiments; the lifecycle and readout stay with the native owner. */
import { Button, Notice } from "../../../../../frontend/src/kit/ui";
import { useState } from "react";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import {
  useExperimentAutomationText,
  type ExperimentAutomationWord,
} from "./experiment-automation-i18n";
import { useExperimentFormat } from "./experiment-format";
import type { Automation, Signal, Suggestion } from "./experiment-types";
import { codeWord, useGoalText, type GoalWord } from "./goal-i18n";
import "./autopilot.css";
const warningWords: Record<string, ExperimentAutomationWord> = {
  no_live_payments: "warnNoLivePayments",
  low_volume: "warnLowVolume",
  already_running: "warnAlreadyRunning",
};
const goalWarnings: Record<string, GoalWord> = {
  analytics_off: "warnAnalyticsOff",
  goal_closed: "warnGoalClosed",
  goal_budget_spent: "budgetSpent",
  goal_deadline: "warnGoalDeadline",
};
export function ExperimentSuggestion({
  request,
  disabled,
  goalId,
  onUse,
}: {
  request: RequestFn;
  disabled: boolean;
  /** The goal the next experiment is for; without one it only measures. */
  goalId?: string;
  onUse: (design: NonNullable<Suggestion["design"]>) => void;
}) {
  const t = useExperimentAutomationText(),
    g = useGoalText(),
    { money, day } = useExperimentFormat();
  const [value, setValue] = useState<Suggestion>(),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const load = async () => {
    setBusy(true);
    setError("");
    try {
      const next = (await request(
        "/api/intelligence/experiment.suggest",
        goalId ? { goalId } : {},
        "POST",
      )) as Suggestion;
      setValue(next);
      if (next.design) onUse({ ...next.design, title: t("suggestedName") });
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const said = (signal: Signal) => {
    const word = codeWord("", signal.kind);
    return (
      word &&
      g("lastDays", { days: signal.days }) +
        " " +
        g(word, { count: signal.count, base: signal.base })
    );
  };
  const fit = value && !value.signal && codeWord("fit", value.fit);
  const earlier = value?.earlier;
  const why = earlier && codeWord("reason", earlier.reason);
  return (
    <section className="autopilot experiment-suggestion">
      <div>
        <h3>{t("suggestTitle")}</h3>
        <p>{t("suggestIntro")}</p>
      </div>
      <Button
        type="button"
        className="autopilot-all"
        disabled={disabled || busy}
        onClick={() => void load()}
      >
        {t("suggestButton")}
      </Button>
      {error && <Notice tone="danger">{error}</Notice>}
      {value && (
        <div role="status">
          <p>
            {t("suggestBasis", {
              count: value.basis.livePayments30Days,
              amount: money(
                value.basis.p95PaymentMinor,
                value.basis.currency,
                value.basis.scale,
              ),
              mode: value.basis.currentMode,
            })}
          </p>
          {value.signals.length > 0 && (
            <ul>
              {value.signals.map((signal) => (
                <li key={signal.kind}>{said(signal)}</li>
              ))}
            </ul>
          )}
          {earlier && why && (
            <p>
              {g("earlier", {
                date: day(earlier.until),
                result: g(earlier.result),
                reason: g(why),
              })}
            </p>
          )}
          {value.signal && (
            <p>
              <strong>{g("answers")}</strong> {said(value.signal)}
            </p>
          )}
          {fit && <Notice>{g(fit)}</Notice>}
          {value.warnings.map((code) => {
            const text = warningWords[code]
              ? t(warningWords[code])
              : goalWarnings[code] && g(goalWarnings[code]);
            return (
              text && (
                <p key={code} className="experiment-warning">
                  {text}
                </p>
              )
            );
          })}
          {value.design && <p>{t("suggestUsed")}</p>}
        </div>
      )}
    </section>
  );
}
export function AutomationFields({
  value,
  canApply,
  onChange,
}: {
  value?: Automation;
  /** Publishing needs a goal: its limits, its budget and its watch. */
  canApply: boolean;
  onChange: (next: Automation) => void;
}) {
  const t = useExperimentAutomationText();
  return (
    <>
      <label className="experiment-switch">
        <input
          type="checkbox"
          checked={!!value?.finish}
          onChange={(e) =>
            onChange({
              finish: e.target.checked,
              apply: e.target.checked && !!value?.apply,
            })
          }
        />
        <span>
          <strong>{t("autoFinish")}</strong>
          <small>{t("autoFinishHint")}</small>
        </span>
      </label>
      <label className="experiment-switch">
        <input
          type="checkbox"
          checked={canApply && !!value?.apply}
          disabled={!canApply || !value?.finish}
          onChange={(e) => onChange({ finish: true, apply: e.target.checked })}
        />
        <span>
          <strong>{t("autoApply")}</strong>
          <small>{t("autoApplyHint")}</small>
        </span>
      </label>
    </>
  );
}
export function AutomationNote({
  automation,
  decision,
}: {
  automation?: Automation;
  /** What the worker decided; a person's decision is told by the course of the experiment. */
  decision?: string;
}) {
  const t = useExperimentAutomationText();
  if (!automation?.finish && !decision) return null;
  return (
    <p className="experiment-automation-note">
      {automation?.finish && <span>{t("badgeAuto")}</span>}
      {automation?.apply && <span>{t("badgeApply")}</span>}
      {decision === "published" && <strong>{t("decisionPublished")}</strong>}
      {decision === "kept" && <strong>{t("decisionKept")}</strong>}
    </p>
  );
}
