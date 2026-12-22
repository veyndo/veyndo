/** How the development part of a run ended, where to review it and how to take a released version back. */
import { useState } from "react";
import { Button, Notice, Stack } from "../../../../../frontend/src/kit/ui";
import type { Development, TakenBack } from "./need-verdict-model";
import { useNeedVerdictText } from "./need-verdict-i18n";

export type DevelopmentActions = {
  openBuild: (buildId: string) => void;
  openApps: (app?: string) => void;
  /** Absent without the right to manage installed apps; without an answer the conversation shows why it failed. */
  takeBack?: () => Promise<TakenBack | undefined>;
};

export default function DevelopmentProgress({
  value,
  active,
  actions,
}: {
  value: Development;
  /** The run is queued or working. */
  active: boolean;
  actions?: DevelopmentActions;
}) {
  const { word, code } = useNeedVerdictText();
  const [taken, setTaken] = useState<TakenBack>(),
    [pending, setPending] = useState(false);
  const kept = taken?.skipped[0]?.reason;
  const state = value.revertedAt
    ? "reverted"
    : (value.outcome ?? (active ? "active" : "waiting"));
  const entry = value.entry?.startsWith("app.")
    ? value.entry.split(".")[1]
    : undefined;
  return (
    <Stack gap="2" data-development={state}>
      <strong>
        {code("development", state, {
          app: value.app,
          version: value.version ?? "",
          entry: value.entry ?? "",
        })}
      </strong>
      {value.outcome === "notPossible" && value.reason && <p>{value.reason}</p>}
      {value.failedAttempts > 0 && (
        <small>
          {word("failedAttempts", { count: String(value.failedAttempts) })}
        </small>
      )}
      {actions && value.outcome === "exists" && (
        <Button type="button" onClick={() => actions.openApps(entry)}>
          {word("openEntry")}
        </Button>
      )}
      {actions && value.buildId && (
        <Stack direction="row" wrap gap="2">
          <Button
            tone="primary"
            type="button"
            onClick={() => actions.openBuild(value.buildId!)}
          >
            {word("openBuild")}
          </Button>
          {actions.takeBack && !value.revertedAt && (
            <Button
              type="button"
              disabled={pending}
              onClick={async () => {
                setPending(true);
                setTaken(undefined);
                try {
                  setTaken(await actions.takeBack!());
                } finally {
                  setPending(false);
                }
              }}
            >
              {word("takeBack")}
            </Button>
          )}
        </Stack>
      )}
      {kept && <Notice tone="warning">{code("kept", kept)}</Notice>}
      {taken?.restoredVersion && (
        <p>{word("restored", { version: taken.restoredVersion })}</p>
      )}
    </Stack>
  );
}
