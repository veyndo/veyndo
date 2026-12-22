/** Saved native run progress and explicit continuation share the conversation's permission-scoped request owner. */
import { Notice } from "../../kit/ui";
import { useState } from "react";
import { useAgentRunText } from "../../shared/i18n/agent-runs-i18n";
import { useBuildingText } from "../../shared/i18n/app-building-i18n";
import Icon from "../../shared/ui/Icon";
import type { RunAction, SavedRun } from "./useChatTurns";
export default function AgentRunCard({
  value,
  control,
  onTranslations,
  canControl = true,
}: {
  value: SavedRun;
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
    b = useBuildingText();
  const active = value.state === "queued" || value.state === "running";
  const preparingDrafts =
    active &&
    value.execution?.steps.some(
      (step) => step.translationJobId && !step.completed,
    );
  return (
    <aside className="agent-run-card" aria-live="polite">
      <div>
        <Icon name={value.state === "ready" ? "check" : "spark"} size={18} />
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
      </div>
      <p>{text(value.execution ? "workHint" : "hint")}</p>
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
      <small>
        {text(value.execution ? "workSteps" : "steps").replace(
          "{count}",
          String(value.execution?.completed ?? value.completedModelSteps ?? 0),
        )}
      </small>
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
        <p>{text(value.execution ? "workAmbiguous" : "ambiguous")}</p>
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
