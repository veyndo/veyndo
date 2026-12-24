/** Starts, follows and stops simulated years in the selected private sandbox and shows what the shop did and what was assumed. */
import { useEffect, useRef, useState } from "react";
import {
  Field,
  Notice,
  Select,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import {
  useRead,
  useSetRead,
} from "../../../../../../frontend/src/admin/shell/useRead";
import type { ApiPath } from "../../../../../../frontend/src/kit/api";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useLocale } from "../../../../../../frontend/src/shared/i18n/i18n";
import { scenarioLabel } from "../scenario-history";
import type { Scenario } from "../scenario-types";
import SandboxClock from "./SandboxClock";
import YearForm, { firstWish } from "./YearForm";
import YearReport from "./YearReport";
import { dateOf, type Money } from "./year-format";
import { useYearText } from "./year-i18n";
import { asked } from "./year-offer";
import type {
  YearPlan,
  YearReport as Report,
  YearRun,
  YearSettings,
  YearWish,
} from "./year-types";

const YEARS: ApiPath = "/api/agent/scenario-years";
const reportPath = (id: string): ApiPath =>
  `/api/agent/scenarios/${encodeURIComponent(id)}`;

export default function YearSimulator({
  request,
  money,
  scenarios,
  selected,
  onSelect,
  onStarted,
}: {
  request: RequestFn;
  money: Money;
  /** The saved years of this sandbox, newest first. */
  scenarios: Scenario[];
  /** The year on screen; it stays while another tab is open. */
  selected: string;
  onSelect: (id: string) => void;
  onStarted: () => void;
}) {
  const t = useYearText();
  const { locale } = useLocale();
  const setRead = useSetRead(request);
  const [wish, setWish] = useState<YearWish>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [polling, setPolling] = useState(false);
  // An unanswered start is repeated under the same name, so that it cannot begin twice.
  const attempt = useRef<{ digest: string; id: string } | undefined>(undefined);
  const scope = useRef(request);
  scope.current = request;
  const planned = useRead<YearPlan>(request, YEARS);
  const plan = planned.data;
  const read = useRead<Report>(
    request,
    selected ? reportPath(selected) : null,
    { refetchMs: polling ? 2000 : undefined },
  );
  const problem =
    error ||
    [read, planned]
      .map((one) => (one.error as Error | undefined)?.message)
      .find(Boolean);
  const run = read.data?.id === selected ? read.data?.runs[0] : undefined;
  const state = run?.state;
  useEffect(
    () => setPolling(!!state && ["queued", "running"].includes(state)),
    [state],
  );
  // A year that is over moved the clock and can be compared; the next one starts later.
  useEffect(() => {
    if (state && !["queued", "running"].includes(state)) void planned.refetch();
  }, [state]);
  // Settings and results belong to one sandbox.
  useEffect(() => {
    setWish(undefined);
    setError("");
    setNotice("");
    setBusy(false);
    attempt.current = undefined;
  }, [request]);
  const value = wish ?? (plan && firstWish(plan));
  const guarded = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await work();
    } catch (reason) {
      if (scope.current === request) setError((reason as Error).message);
    } finally {
      if (scope.current === request) setBusy(false);
    }
  };
  const start = (settings: YearWish) =>
    guarded(async () => {
      const body = {
        ...settings,
        title: settings.title.trim() || `${t("tab")} ${settings.startDate}`,
      };
      const digest = JSON.stringify(body);
      if (attempt.current?.digest !== digest)
        attempt.current = { digest, id: crypto.randomUUID() };
      const answer: { id: string } = await request(
        YEARS,
        { ...body, requestId: attempt.current.id },
        "POST",
      );
      if (scope.current !== request) return;
      attempt.current = undefined;
      onSelect(answer.id);
      onStarted();
    });
  const refresh = async () => {
    const report = await request(reportPath(selected));
    if (scope.current === request) setRead(reportPath(selected), report);
  };
  const stop = () =>
    guarded(async () => {
      await request(
        `/api/agent/scenarios/${encodeURIComponent(selected)}/stop`,
        {},
        "POST",
      );
      await refresh();
    });
  const resume = (halted: YearRun) =>
    guarded(async () => {
      await request(
        `/api/agent/runs/${halted.taskId}/resume`,
        { revision: halted.revision, approve: true },
        "POST",
      );
      await refresh();
    });
  const setClock = (at: number) =>
    guarded(async () => {
      await request("/api/agent/scenario-clock", { at }, "POST");
      setWish(undefined);
      await planned.refetch();
    });
  const repeat = (settings: YearSettings) => {
    const { offer, calendar, seed, assumptions, shares = [] } = settings;
    const known = plan?.offers.find((one) => one.offer.model === offer.model);
    const wanted = dateOf(calendar.start);
    setWish({
      title: "",
      offer: known?.offer.offer ?? offer.offer,
      startDate: known && known.earliest > wanted ? known.earliest : wanted,
      days: calendar.days,
      seed,
      ...(plan && known
        ? asked(plan, known, { assumptions, shares })
        : { assumptions, shares }),
    });
    setNotice(t("repeated"));
  };
  return (
    <Stack as="section" gap="5" aria-label={t("title")}>
      <h3>{t("title")}</h3>
      <p>{t("intro")}</p>
      {problem && <Notice tone="danger">{problem}</Notice>}
      {notice && <Notice>{notice}</Notice>}
      {plan && value ? (
        <YearForm
          plan={plan}
          money={money}
          value={value}
          busy={busy}
          onChange={setWish}
          onStart={() => void start(value)}
        />
      ) : (
        !problem && <p>{t("loading")}</p>
      )}
      {!!scenarios.length && (
        <Field label={t("history")}>
          <Select
            value={selected}
            onChange={(event) => onSelect(event.target.value)}
          >
            <option value="">{t("choose")}</option>
            {scenarios.map((scenario) => (
              <option key={scenario.id} value={scenario.id}>
                {scenarioLabel(scenario, locale)}
              </option>
            ))}
          </Select>
        </Field>
      )}
      {run && (
        <YearReport
          key={run.taskId}
          request={request}
          id={selected}
          run={run}
          others={(plan?.years ?? []).filter((year) => year.id !== selected)}
          onStop={() => void stop()}
          onResume={(halted) => void resume(halted)}
          onRepeat={repeat}
        />
      )}
      {plan && (
        <SandboxClock
          clock={plan.clock}
          busy={busy}
          onSet={(at) => void setClock(at)}
        />
      )}
    </Stack>
  );
}
