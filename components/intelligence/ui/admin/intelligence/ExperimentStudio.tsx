/** Goals, immutable experiment designs, lifecycle controls and results share the core HTTP/MCP owner and current settings rights. */
import {
  useRead,
  useSetRead,
} from "../../../../../frontend/src/admin/shell/useRead";
import {
  Button,
  Field,
  Notice,
  Select,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useEffect, useRef, useState } from "react";
import { neededApproval } from "../../../../../frontend/src/kit/api";
import type { Config } from "../../../../../frontend/src/shared/api/shop-api";
import type { RequestFn } from "../../../../../frontend/src/admin/shell/studio-types";
import { useKnowledgeText } from "../../../../../frontend/src/shared/i18n/knowledge-i18n";
import { useLocale } from "../../../../../frontend/src/shared/i18n/i18n";
import { useStudio } from "../../../../../frontend/src/admin/shell/StudioContext";
import {
  AutomationFields,
  AutomationNote,
  ExperimentSuggestion,
} from "./ExperimentAutomation";
import ExperimentResult, { CourseNotes } from "./ExperimentResult";
import type { Design, Experiment, GoalRow, Readout } from "./experiment-types";
import GoalPanel from "./GoalPanel";
import { useGoalText } from "./goal-i18n";
/** Only the proved layout of a goal can be published, and only once; the server decides again. */
const publishable = (row: Experiment, report?: Readout) =>
  report?.outcome?.result === "improved" &&
  !!row.goalId &&
  !row.course?.published &&
  !row.design.control.startsWith("page:");
/** What the worker decided by itself; a proved layout that waits for the merchant is not a decision against it. */
const ownDecision = (report?: Readout) =>
  report?.decidedBy !== "experiment-autopilot" ||
  (report.decision === "kept" && report.outcome?.result === "improved")
    ? undefined
    : report.decision;
export default function ExperimentStudio({ request }: { request: RequestFn }) {
  const k = useKnowledgeText(),
    g = useGoalText(),
    { locale, date } = useLocale(),
    { access } = useStudio();
  const experiments = useRead(request, "/api/intelligence/experiments", {
    body: {},
    method: "POST",
  });
  const goals = useRead(request, "/api/intelligence/goals", {
    body: {},
    method: "POST",
  });
  const automation = useRead(request, "/api/automation");
  const commerce = useRead(request, "/api/merchant/commerce");
  const setRead = useSetRead(request);
  const rows: Experiment[] = experiments.data?.experiments ?? [];
  const stated: GoalRow[] = goals.data?.goals ?? [];
  const open = stated.filter((row) => row.state === "open" && !row.over);
  const channels: { id: string }[] = automation.data?.channels ?? [];
  const config = commerce.data?.data as Config | undefined;
  const currencies: string[] = config?.currencies?.enabled ?? [];
  const [draft, setDraft] = useState<Design>({
    title: "",
    locale,
    channel: "",
    currency: "",
    control: "discovery",
    treatment: "comparison",
    durationHours: 168,
    settlementDays: 30,
    minimumPerArm: 500,
    outcomeCapMinor: 10000,
    cupedTheta: 0,
  });
  const [goalId, setGoalId] = useState("");
  const [busy, setBusy] = useState(false),
    [actionError, setError] = useState(""),
    [reports, setReports] = useState<Record<string, Readout>>({}),
    // The approvals another person has to give, by experiment and step; the same step names its approval when it is repeated.
    [approvals, setApprovals] = useState<Record<string, string>>({});
  // A request that is sent again after a lost answer states the same goal.
  const pendingGoal = useRef<{ fingerprint: string; id: string }>(undefined);
  const canWrite = access.includes("settings.write");
  // An experiment of a goal runs in the goal's channel and currency.
  const goal = open.find((row) => row.id === goalId);
  const bound = goal && {
    channel: goal.goal.channel,
    currency: goal.budget.currency,
  };
  const error =
    actionError ||
    [experiments, goals, automation, commerce]
      .map((read) => (read.error as Error | undefined)?.message)
      .find(Boolean) ||
    (config && !config.currencies ? k("experimentUnavailable") : "");
  const refresh = async () => {
    for (const path of [
      "/api/intelligence/experiments",
      "/api/intelligence/goals",
    ] as const)
      setRead(path, await request(path, {}, "POST"), {});
  };
  // The first channel and the default currency preselect the draft once known.
  const firstChannel = automation.data?.channels[0]?.id;
  const defaultCurrency = config?.currencies?.defaultCurrency;
  useEffect(() => {
    if (firstChannel === undefined || defaultCurrency === undefined) return;
    setDraft((d) => ({
      ...d,
      channel: firstChannel ?? "",
      currency: defaultCurrency,
    }));
  }, [firstChannel, defaultCurrency]);
  const run = async (operation: () => Promise<void>) => {
    if (busy) return false;
    setBusy(true);
    setError("");
    try {
      await operation();
      return true;
    } catch (e) {
      setError((e as Error).message);
      return false;
    } finally {
      setBusy(false);
    }
  };
  const transition = (row: Experiment, operation: string) =>
    run(async () => {
      const step = `${operation}:${row.id}`;
      const approvalDigest = approvals[step];
      try {
        await request(
          `/api/intelligence/experiment.${operation}`,
          {
            id: row.id,
            revision: row.revision,
            approve: true,
            ...(approvalDigest && { approvalDigest }),
          },
          "POST",
        );
        setApprovals(({ [step]: _, ...others }) => others);
        setReports(({ [row.id]: _, ...others }) => others);
      } catch (e) {
        const approval = neededApproval(e);
        if (!approval) throw e;
        setApprovals((all) => ({ ...all, [step]: approval.approvalDigest }));
        throw new Error(g("approvalNeeded"));
      } finally {
        // A refused step is noted on the experiment, so the list is read in both cases.
        await refresh();
      }
    });
  const readout = (row: Experiment) =>
    run(async () => {
      const result = await request(
        "/api/intelligence/experiment.report",
        { id: row.id },
        "POST",
      );
      setReports((previous) => ({ ...previous, [row.id]: result }));
      // A self-running experiment may have changed state since the list was read.
      await refresh();
    });
  const stateWord = {
    draft: "experimentDraft",
    running: "experimentRunning",
    stopped: "experimentStopped",
    completed: "experimentCompleted",
  } as const;
  const fields = [
    ["durationHours", "experimentHours", 1, 720],
    ["settlementDays", "experimentDelay", 14, 90],
    ["minimumPerArm", "experimentMinimum", 100, 5000],
    ["outcomeCapMinor", "experimentCap", 1, 1000000000000],
    ["cupedTheta", "experimentTheta", 0, 1],
  ] as const;
  return (
    <section className="knowledge-panel experiment-studio">
      <h2>{k("experiments")}</h2>
      <p>{k("experimentIntro")}</p>
      <p className="muted">{k("experimentBoundary")}</p>
      {error && <Notice tone="danger">{error}</Notice>}
      <GoalPanel
        goals={stated}
        channels={channels.map((c) => c.id)}
        currencies={(config?.currencies?.definitions ?? []).filter((c) =>
          currencies.includes(c.code),
        )}
        defaultCurrency={defaultCurrency ?? ""}
        disabled={busy || !canWrite}
        onCreate={(next) =>
          run(async () => {
            const fingerprint = JSON.stringify(next);
            if (pendingGoal.current?.fingerprint !== fingerprint)
              pendingGoal.current = { fingerprint, id: crypto.randomUUID() };
            await request(
              "/api/intelligence/goal.create",
              { id: pendingGoal.current.id, goal: next, approve: true },
              "POST",
            );
            pendingGoal.current = undefined;
            await refresh();
          })
        }
        onClose={(row) =>
          void run(async () => {
            await request(
              "/api/intelligence/goal.close",
              { id: row.id, revision: row.revision, approve: true },
              "POST",
            );
            await refresh();
          })
        }
      />
      <Field label={g("forGoal")}>
        <Select value={goalId} onChange={(e) => setGoalId(e.target.value)}>
          <option value="">{g("withoutGoal")}</option>
          {open.map((row) => (
            <option key={row.id} value={row.id}>
              {row.goal.title}
            </option>
          ))}
        </Select>
      </Field>
      <ExperimentSuggestion
        key={goalId}
        request={request}
        disabled={busy || !canWrite}
        goalId={goal?.id}
        onUse={(design) => setDraft((d) => ({ ...d, ...design }) as Design)}
      />
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            await request(
              "/api/intelligence/experiment.create",
              {
                design: {
                  ...draft,
                  ...bound,
                  locale,
                  treatment:
                    draft.control === "discovery" ? "comparison" : "discovery",
                  ...(!goal &&
                    draft.automation && {
                      automation: { ...draft.automation, apply: false },
                    }),
                },
                ...(goal && { goalId: goal.id }),
                approve: true,
              },
              "POST",
            );
            await refresh();
          });
        }}
      >
        <fieldset disabled={busy || !canWrite} className="studio-form-grid">
          <Field label={k("experimentTitle")}>
            <TextInput
              required
              maxLength={240}
              value={draft.title}
              onChange={(e) => setDraft({ ...draft, title: e.target.value })}
            />
          </Field>
          <Field label={k("experimentChannel")}>
            <Select
              required
              disabled={!!goal}
              value={bound?.channel ?? draft.channel}
              onChange={(e) => setDraft({ ...draft, channel: e.target.value })}
            >
              {channels.map((c) => (
                <option key={c.id}>{c.id}</option>
              ))}
            </Select>
          </Field>
          <Field label={k("experimentCurrency")}>
            <Select
              required
              disabled={!!goal}
              value={bound?.currency ?? draft.currency}
              onChange={(e) => setDraft({ ...draft, currency: e.target.value })}
            >
              {currencies.map((c) => (
                <option key={c}>{c}</option>
              ))}
            </Select>
          </Field>
          <Field label={k("experimentControl")}>
            <Select
              value={draft.control}
              onChange={(e) => setDraft({ ...draft, control: e.target.value })}
            >
              <option value="discovery">{k("experimentDiscovery")}</option>
              <option value="comparison">{k("experimentComparison")}</option>
            </Select>
          </Field>
          {fields.map(([field, word, min, max]) => (
            <label key={field}>
              {k(word)}
              <input
                required
                type="number"
                min={min}
                max={max}
                step={field === "cupedTheta" ? "0.01" : "1"}
                value={draft[field]}
                onChange={(e) =>
                  setDraft({ ...draft, [field]: Number(e.target.value) })
                }
              />
            </label>
          ))}
          <AutomationFields
            value={draft.automation}
            canApply={!!goal}
            onChange={(automation) => setDraft({ ...draft, automation })}
          />
          <Button
            tone="primary"
            type="submit"
            disabled={!draft.channel || !draft.currency}
          >
            {k("registerExperiment")}
          </Button>
        </fieldset>
      </form>
      <Button type="submit" disabled={busy} onClick={() => void run(refresh)}>
        {k("experimentRecheck")}
      </Button>
      {!rows.length && <p>{k("experimentEmpty")}</p>}
      {rows.map((row) => (
        <article className="knowledge-source-card" key={row.id}>
          <header>
            <h3>{row.design.title}</h3>
            <span>
              {k(
                stateWord[row.state as keyof typeof stateWord] ??
                  "experimentDraft",
              )}
            </span>
          </header>
          <p>
            {row.design.channel} · {row.design.currency} ·{" "}
            {k("experimentDuration")
              .replace("{hours}", String(row.design.durationHours))
              .replace("{days}", String(row.design.settlementDays))}
          </p>
          {row.endsAt && (
            <p>
              {k("experimentEnds")}: {date(row.endsAt)}
            </p>
          )}
          <AutomationNote
            automation={row.design.automation}
            decision={ownDecision(reports[row.id])}
          />
          {row.goalId && (
            <p>
              {g("forGoal")}:{" "}
              {stated.find((s) => s.id === row.goalId)?.goal.title}
            </p>
          )}
          <CourseNotes course={reports[row.id]?.course ?? row.course} />
          <div className="studio-actions">
            {row.state === "draft" && (
              <button
                disabled={busy || !canWrite}
                onClick={() => void transition(row, "start")}
              >
                {k("experimentStart")}
              </button>
            )}
            {row.state === "running" && (
              <>
                <button
                  disabled={
                    busy ||
                    !canWrite ||
                    !row.endsAt ||
                    Date.parse(row.endsAt) > Date.now()
                  }
                  onClick={() => void transition(row, "finish")}
                >
                  {k("experimentFinish")}
                </button>
                <button
                  className="studio-danger"
                  disabled={busy || !canWrite}
                  onClick={() => void transition(row, "stop")}
                >
                  {k("experimentStop")}
                </button>
              </>
            )}
            {publishable(row, reports[row.id]) && (
              <button
                disabled={busy || !canWrite}
                onClick={() => void transition(row, "publish")}
              >
                {g("publish")}
              </button>
            )}
            <button disabled={busy} onClick={() => void readout(row)}>
              {k("experimentReadout")}
            </button>
          </div>
          {reports[row.id] && <ExperimentResult value={reports[row.id]} />}
        </article>
      ))}
    </section>
  );
}
