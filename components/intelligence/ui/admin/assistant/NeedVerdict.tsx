/** The reasoned end of a merchant need: verdict, reason, the index entries behind it, its cost and the one next step. Model text stays marked as such; development starts only on an explicit click. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Select,
  Stack,
  type Tone,
} from "../../../../../frontend/src/kit/ui";
import { useStudioNavigation } from "../../../../../frontend/src/admin/shell/navigation";
import type { Tab } from "../../../../../frontend/src/admin/shell/navigation";
import type { NextStep, RunCost, Verdict } from "./need-verdict-model";
import { useNeedVerdictText } from "./need-verdict-i18n";

const tones: Record<Verdict["kind"], Tone> = {
  use: "positive",
  combine: "positive",
  install: "warning",
  reuse: "positive",
  build: "warning",
  refuse: "danger",
};
/** How the next step is taken; a card without one names the step only. */
export type NeedSteps = {
  open: (step: NextStep) => void;
  /** The private workspaces a build may use; empty inside a private workspace, which builds for itself. */
  workspaces?: { id: string; name: string }[];
  /** Starts the development run; absent without the right for it. */
  develop?: (environment?: string) => Promise<void>;
};

/** What a run spent on models. */
export function CostLine({ cost }: { cost?: RunCost | null }) {
  const { word, count } = useNeedVerdictText();
  if (!cost?.modelCalls) return null;
  return (
    <p>
      <small>
        {word("cost", {
          calls: count(cost.modelCalls),
          input: count(cost.inputTokens),
          output: count(cost.outputTokens),
        })}
        {cost.models.length > 0 && ` · ${cost.models.join(", ")}`}
      </small>
    </p>
  );
}

function Develop({
  app,
  steps,
  busy,
  started,
}: {
  app: string;
  steps: NeedSteps;
  busy: boolean;
  started: boolean;
}) {
  const { word } = useNeedVerdictText();
  const [environment, setEnvironment] = useState(
    steps.workspaces?.[0]?.id ?? "",
  );
  const [pending, setPending] = useState(false);
  if (!steps.develop)
    return <Notice tone="warning">{word("developDenied")}</Notice>;
  if (steps.workspaces && !steps.workspaces.length)
    return (
      <Stack gap="2">
        <span>{word("createWorkspace")}</span>
        <Button type="button" onClick={() => steps.open({ kind: "workspace" })}>
          {word("openWorkspaces")}
        </Button>
      </Stack>
    );
  const develop = steps.develop;
  return (
    <Stack gap="2">
      <small>{word("developBoundary")}</small>
      {steps.workspaces && (
        <Field label={word("workspace")}>
          <Select
            value={environment}
            onChange={(event) => setEnvironment(event.target.value)}
          >
            {steps.workspaces.map((e) => (
              <option key={e.id} value={e.id}>
                {e.name}
              </option>
            ))}
          </Select>
        </Field>
      )}
      <Button
        tone="primary"
        type="button"
        disabled={busy || pending || started}
        onClick={async () => {
          setPending(true);
          try {
            await develop(environment || undefined);
          } finally {
            setPending(false);
          }
        }}
      >
        {word("step_develop", { app })}
      </Button>
    </Stack>
  );
}

export default function NeedVerdict({
  verdict,
  cost,
  steps,
  busy = false,
  started = false,
}: {
  verdict?: Verdict | null;
  cost?: RunCost | null;
  steps?: NeedSteps;
  busy?: boolean;
  /** The development of this need was already approved. */
  started?: boolean;
}) {
  const { word, code } = useNeedVerdictText();
  const { tabLabel } = useStudioNavigation();
  if (!verdict) return null;
  const next = verdict.nextStep;
  const label = code("step", next.kind, {
    app: "app" in next ? next.app : "",
    area: "view" in next ? tabLabel(next.view as Tab) : "",
  });
  const opens = ["open", "workspace", "install", "activate", "reuse"].includes(
    next.kind,
  );
  return (
    <Card aria-label={word("title")}>
      <Stack gap="3" data-verdict={verdict.kind}>
        <Stack direction="row" wrap align="center" gap="2">
          <strong>{word("title")}</strong>
          <Badge tone={tones[verdict.kind]}>{code("kind", verdict.kind)}</Badge>
          {verdict.derived && <small>{word("derived")}</small>}
        </Stack>
        {verdict.refusal && (
          <Notice tone="warning">{code("refusal", verdict.refusal)}</Notice>
        )}
        <div>
          <small>{word("reason")}</small>
          <p>{verdict.reason}</p>
        </div>
        {verdict.entries.length > 0 && (
          <div>
            <small>{word("entries")}</small>
            <ul>
              {verdict.entries.map((entry) => (
                <li key={entry.id} data-entry={entry.id}>
                  {entry.title ? (
                    <span>{entry.title}</span>
                  ) : (
                    <code>{entry.id}</code>
                  )}{" "}
                  <Badge>{code("availability", entry.availability)}</Badge>
                </li>
              ))}
            </ul>
          </div>
        )}
        {verdict.work && (
          <details>
            <summary>{word("brief", { app: verdict.work.app })}</summary>
            <p>{verdict.work.brief}</p>
          </details>
        )}
        <div data-step={next.kind}>
          <small>{word("step")}</small>
          {steps && next.kind === "develop" ? (
            <Develop
              app={next.app}
              steps={steps}
              busy={busy}
              started={started}
            />
          ) : steps && opens ? (
            <p>
              <Button
                tone="primary"
                type="button"
                disabled={busy}
                onClick={() => steps.open(next)}
              >
                {label}
              </Button>
            </p>
          ) : (
            <p>{label}</p>
          )}
        </div>
        <CostLine cost={cost} />
      </Stack>
    </Card>
  );
}
