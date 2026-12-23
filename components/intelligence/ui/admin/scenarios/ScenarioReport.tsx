/** Native findings stay separate from simulated customer reasoning. */
import { Button, Notice } from "../../../../../frontend/src/kit/ui";
import { useExperimentFormat } from "../intelligence/experiment-format";
import { useScenarioText, type ScenarioWord } from "./scenario-i18n";
import type { RunAction } from "../../../../../frontend/src/admin/shell/useChatTurns";
import type { Report, Run } from "./scenario-types";
import ScenarioEvidence from "./ScenarioEvidence";
import ScenarioSource from "./ScenarioSource";
export default function ScenarioReport({
  report,
  onControl,
}: {
  report: Report;
  onControl?: (run: Run, action: RunAction) => void;
}) {
  const t = useScenarioText();
  const { money } = useExperimentFormat();
  const state = (s: string) =>
    t(
      ([
        "queued",
        "running",
        "paused",
        "uncertain",
        "failed",
        "cancelled",
        "ready",
      ].includes(s)
        ? s
        : "failed") as ScenarioWord,
    );
  return (
    <div className="scenario-results">
      {[...report.runs]
        .sort((a, b) => (a.scenario?.index ?? 0) - (b.scenario?.index ?? 0))
        .map((run) => {
          const finding = run.preview?.scenario,
            profile = finding?.profile ?? run.scenario?.profile,
            steps = finding?.steps ?? run.scenario?.steps;
          return (
            <article className="scenario-result" key={run.taskId}>
              <header>
                <strong>{profile?.name ?? t("profile")}</strong>
                <span
                  className={`scenario-state is-${finding?.outcome ?? run.state}`}
                >
                  {finding
                    ? t(
                        (finding.outcome === "purchased"
                          ? "purchase"
                          : finding.outcome) as ScenarioWord,
                      )
                    : run.pauseRequested
                      ? t("pausing")
                      : state(run.state)}
                </span>
              </header>
              <ScenarioEvidence run={run} />
              {run.scenario?.source && (
                <ScenarioSource taskId={run.scenario.source.taskId} />
              )}
              {run.error && <Notice tone="danger">{run.error.detail}</Notice>}
              {steps && (
                <ol>
                  {steps.map((step) => (
                    <li key={step.index}>
                      <strong>{t(step.action as ScenarioWord)}</strong>
                      <p>{step.reason}</p>
                      {step.error && (
                        <p className="scenario-error">{step.error.detail}</p>
                      )}
                    </li>
                  ))}
                </ol>
              )}
              {finding?.orderId && (
                <p>
                  {t("testOrder")}: <code>{finding.orderId}</code>
                  {finding.totalMinor != null &&
                    ` · ${money(finding.totalMinor, finding.currency ?? "", finding.scale ?? 2)}`}
                </p>
              )}
              {onControl &&
                ["queued", "running"].includes(run.state) &&
                !run.pauseRequested && (
                  <Button type="submit" onClick={() => onControl(run, "pause")}>
                    {t("pause")}
                  </Button>
                )}
              {onControl &&
                ["queued", "running", "paused"].includes(run.state) && (
                  <Button
                    type="submit"
                    onClick={() => onControl(run, "cancel")}
                  >
                    {t("cancel")}
                  </Button>
                )}
              {onControl &&
                ["paused", "uncertain", "failed"].includes(run.state) && (
                  <Button
                    type="submit"
                    onClick={() => onControl(run, "resume")}
                  >
                    {t("resume")}
                  </Button>
                )}
            </article>
          );
        })}
    </div>
  );
}
