/** Saved native run progress and explicit continuation share the conversation's permission-scoped request owner. */
import { Notice } from "../../kit/ui";
import { useState } from "react";
import { useAgentRunText } from "../../shared/i18n/agent-runs-i18n";
import { useBuildingText } from "../../shared/i18n/app-building-i18n";
import Icon from "../../shared/ui/Icon";
import type { RunAction, SavedRun } from "./useChatTurns";
import DevelopmentProgress, {
  type DevelopmentActions,
} from "../../../../components/intelligence/ui/admin/assistant/DevelopmentProgress";
import { CostLine } from "../../../../components/intelligence/ui/admin/assistant/NeedVerdict";
import { useNeedVerdictText } from "../../../../components/intelligence/ui/admin/assistant/need-verdict-i18n";
export default function AgentRunCard({
  value,
  control,
  onTranslations,
  canControl = true,
  development,
}: {
  value: SavedRun;
  /** Where a development result is reviewed and how it is taken back. */
  development?: DevelopmentActions;
  canControl?: boolean;
  onTranslations?: (jobId: string) => void;
  control: (action: RunAction) => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const act = async (action: RunAction) => {
    setBusy(true);
    try {
      await control(action);
    } finally {
      setBusy(false);
    }
  };
  const text = useAgentRunText(),
    b = useBuildingText(),
    { word } = useNeedVerdictText();
  const active = value.state === "queued" || value.state === "running";
  const preparingDrafts =
    active &&
    value.execution?.steps.some(
      (step) => step.translationJobId && !step.completed,
    );
  // A build that works or ended says so itself; every other state is the run's.
  const building =
    value.development &&
    (value.state === "ready" || (active && !value.pauseRequested));
  return (
    <aside className="agent-run-card" aria-live="polite">
      <div>
        <Icon name={value.state === "ready" ? "check" : "spark"} size={18} />
        {!building && (
          <strong>
            {text(
              active && value.pauseRequested
                ? "pausing"
                : preparingDrafts
                  ? "preparingDrafts"
                  : value.execution && value.state === "ready"
                    ? "workReady"
                    : value.execution && value.state === "uncertain"
                      ? "workUncertain"
                      : value.state,
            )}
          </strong>
        )}
      </div>
      {value.development && (
        <section>
          <DevelopmentProgress
            value={value.development}
            active={active}
            actions={development}
          />
        </section>
      )}
      <p>
        {value.development
          ? word("developmentHint")
          : text(value.execution ? "workHint" : "hint")}
      </p>
      {value.execution && (
        <ol>
          {value.execution.steps.map((step, index) => (
            <li key={index}>
              <Icon name={step.completed ? "check" : "pulse"} size={14} />
              {step.label}
              {step.translationJobId && onTranslations && (
                <button
                  type="button"
                  onClick={() => onTranslations(step.translationJobId!)}
                >
                  {b("reviewTranslations")}
                </button>
              )}
            </li>
          ))}
        </ol>
      )}
      {!value.development && (
        <small>
          {text(value.execution ? "workSteps" : "steps").replace(
            "{count}",
            String(
              value.execution?.completed ?? value.completedModelSteps ?? 0,
            ),
          )}
        </small>
      )}
      <CostLine cost={value.cost} />
      {value.error && (
        <Notice tone="danger">
          {text(
            value.error.code === "agent_authority_changed"
              ? "authority"
              : value.error.code === "agent_capacity_busy"
                ? "capacity"
                : "failed",
          )}
        </Notice>
      )}
      {value.state === "uncertain" && (
        <p>
          {value.development
            ? word("developmentUncertain")
            : text(value.execution ? "workAmbiguous" : "ambiguous")}
        </p>
      )}
      {value.state === "paused" && <p>{text("pausedHint")}</p>}
      <div className="agent-run-actions">
        {active && !value.pauseRequested && (
          <button
            disabled={busy || !canControl}
            onClick={() => void act("pause")}
          >
            {text("pause")}
          </button>
        )}
        {(value.state === "paused" ||
          value.state === "failed" ||
          value.state === "uncertain") && (
          <button
            className="primary"
            disabled={busy || !canControl}
            onClick={() => void act("resume")}
          >
            {text("resume")}
          </button>
        )}
        {value.state !== "ready" && value.state !== "cancelled" && (
          <button
            disabled={busy || !canControl}
            onClick={() => void act("cancel")}
          >
            {text("cancel")}
          </button>
        )}
      </div>
    </aside>
  );
}
