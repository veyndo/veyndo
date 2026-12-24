/** Starts, follows and stops simulated businesses in the selected private sandbox and shows what each role did. */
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
import BusinessForm, { firstWish } from "./BusinessForm";
import BusinessReport from "./BusinessReport";
import { useBusinessName, useBusinessText } from "./business-i18n";
import type {
  BusinessOffer,
  BusinessReport as Report,
  BusinessRun,
  Settings,
  Wish,
} from "./business-types";

const reportPath = (id: string): ApiPath =>
  `/api/agent/scenarios/${encodeURIComponent(id)}`;

export default function BusinessSimulator({
  request,
  offers,
  scenarios,
  selected,
  onSelect,
  onStarted,
}: {
  request: RequestFn;
  offers: BusinessOffer[];
  /** The saved simulations of whole businesses, newest first. */
  scenarios: Scenario[];
  /** The simulation on screen; it stays while another tab is open. */
  selected: string;
  onSelect: (id: string) => void;
  onStarted: () => void;
}) {
  const t = useBusinessText();
  const word = useBusinessName();
  const { locale } = useLocale();
  const setRead = useSetRead(request);
  const [wish, setWish] = useState<Wish>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [polling, setPolling] = useState(false);
  // An unanswered start is repeated under the same name, so that it cannot begin twice.
  const attempt = useRef<{ digest: string; id: string } | undefined>(undefined);
  // A run that was just started comes into view as soon as it has something to show.
  const begun = useRef("");
  const place = useRef<HTMLDivElement>(null);
  const scope = useRef(request);
  scope.current = request;
  const read = useRead<Report>(
    request,
    selected ? reportPath(selected) : null,
    {
      refetchMs: polling ? 1200 : undefined,
    },
  );
  const problem = error || (read.error as Error | undefined)?.message;
  const run = read.data?.id === selected ? read.data?.runs[0] : undefined;
  useEffect(
    () => setPolling(!!run && ["queued", "running"].includes(run.state)),
    [run],
  );
  useEffect(() => {
    if (!run || begun.current !== selected) return;
    begun.current = "";
    place.current?.scrollIntoView?.({ block: "start" });
  }, [run, selected]);
  // Settings and results belong to one sandbox and one channel.
  useEffect(() => {
    setWish(undefined);
    setError("");
    setNotice("");
    setBusy(false);
    attempt.current = undefined;
  }, [request]);
  const value = wish ?? firstWish(offers);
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
  const start = () =>
    guarded(async () => {
      const body = { ...value, title: `${word(value.business)} ${value.seed}` };
      const digest = JSON.stringify(body);
      if (attempt.current?.digest !== digest)
        attempt.current = { digest, id: crypto.randomUUID() };
      const answer: { id: string } = await request(
        "/api/agent/scenario-businesses",
        { ...body, requestId: attempt.current.id },
        "POST",
      );
      if (scope.current !== request) return;
      attempt.current = undefined;
      begun.current = answer.id;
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
  const resume = (halted: BusinessRun) =>
    guarded(async () => {
      await request(
        `/api/agent/runs/${halted.taskId}/resume`,
        { revision: halted.revision, approve: true },
        "POST",
      );
      await refresh();
    });
  const repeat = (settings: Settings) => {
    const { business, roles, decision, seed, stepLimit, seconds } = settings;
    setWish({
      title: "",
      business,
      roles,
      decision,
      seed,
      stepLimit,
      seconds,
      ...(decision === "model"
        ? {
            aiCallLimit: settings.aiCallLimit,
            instruction: settings.instruction ?? undefined,
            inference: settings.inference ?? undefined,
          }
        : {}),
    });
    setNotice(t("repeated"));
  };
  return (
    <Stack as="section" gap="5" aria-label={t("title")}>
      <h3>{t("title")}</h3>
      <p>{t("intro")}</p>
      {problem && <Notice tone="danger">{problem}</Notice>}
      {notice && <Notice>{notice}</Notice>}
      <BusinessForm
        request={request}
        offers={offers}
        value={value}
        busy={busy}
        onChange={setWish}
        onStart={() => void start()}
      />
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
      <div ref={place}>
        {run && (
          <BusinessReport
            key={run.taskId}
            run={run}
            onStop={() => void stop()}
            onResume={(halted) => void resume(halted)}
            onRepeat={repeat}
          />
        )}
      </div>
    </Stack>
  );
}
