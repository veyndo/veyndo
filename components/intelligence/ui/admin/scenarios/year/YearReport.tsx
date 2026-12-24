/** A simulated year as it went: how far it is, what was calculated from the records of the shop, and apart from that what was assumed. */
import { useState } from "react";
import {
  Badge,
  Button,
  Card,
  Notice,
  Stack,
} from "../../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import AssumptionSheet from "./AssumptionSheet";
import ChoiceShares from "./ChoiceShares";
import PartFigures from "./PartFigures";
import YearComparison from "./YearComparison";
import YearEvidence from "./YearEvidence";
import { useYearFormat } from "./year-format";
import { useYearName, useYearText } from "./year-i18n";
import { capacity } from "./year-offer";
import type {
  Evidence,
  Figure,
  FinishedYear,
  YearRun,
  YearSettings,
} from "./year-types";
import "../../../../../../frontend/src/shared/glass/glass.css";

export default function YearReport({
  request,
  id,
  run,
  others,
  onStop,
  onResume,
  onRepeat,
}: {
  request: RequestFn;
  id: string;
  run: YearRun;
  /** Finished years this one can be laid beside. */
  others: FinishedYear[];
  onStop: () => void;
  onResume: (run: YearRun) => void;
  onRepeat: (settings: YearSettings) => void;
}) {
  const t = useYearText();
  const word = useYearName();
  const { day, number } = useYearFormat();
  const result = run.preview?.scenario;
  const settings = result ?? run.scenario;
  const active = ["queued", "running"].includes(run.state);
  const halted = !result && !active;
  // A year that was stopped still has the bookings it recorded.
  const partial = useRead<Evidence>(
    request,
    halted
      ? `/api/agent/scenario-years/${encodeURIComponent(id)}/evidence`
      : null,
  ).data;
  if (!settings) return null;
  const figures = result?.figures ?? partial?.figures;
  const parts = result?.parts ?? partial?.parts;
  const progress = settings.progress;
  return (
    <Stack as="article" gap="4" className="scenario-result">
      <header>
        <strong>
          {settings.title} · {settings.offer.model}
        </strong>
        {!result && (
          <Badge tone={active ? "accent" : "warning"}>{word(run.state)}</Badge>
        )}
      </header>
      {active && progress && (
        <Stack gap="2">
          <progress
            aria-label={t("days")}
            max={settings.calendar.days}
            value={Math.min(progress.days, settings.calendar.days)}
            style={{ inlineSize: "100%" }}
          />
          <p>
            {t("progress", {
              date: day(progress.at),
              day: progress.days,
              arrivals: progress.arrivals,
              ordered: progress.ordered,
              refused: progress.refused,
            })}
          </p>
        </Stack>
      )}
      {run.error && run.state === "failed" && (
        <Notice tone="danger">{run.error.detail}</Notice>
      )}
      <div className="scenario-actions">
        {active && <Button onClick={onStop}>{t("stop")}</Button>}
        {["uncertain", "failed", "paused"].includes(run.state) && (
          <Button onClick={() => onResume(run)}>{t("resume")}</Button>
        )}
        <Button onClick={() => onRepeat(settings)}>{t("repeat")}</Button>
      </div>
      {halted && !!figures?.length && <Notice>{t("partial")}</Notice>}
      {figures && (
        <Figures
          request={request}
          id={id}
          settings={settings}
          figures={figures}
        />
      )}
      {!!parts?.length && (
        <PartFigures
          request={request}
          id={id}
          settings={settings}
          parts={parts}
        />
      )}
      <Card title={t("assumed")} level={4}>
        <AssumptionSheet lines={settings.assumptions} offer={settings.offer} />
        {!!settings.shares?.length && (
          <ChoiceShares offer={settings.offer} shares={settings.shares} />
        )}
      </Card>
      {result && (
        <>
          <YearComparison request={request} id={id} others={others} />
          <p>
            {t("digest", {
              seed: result.seed,
              variant: result.variantDigest.slice(0, 12),
              result: result.resultDigest.slice(0, 12),
              requests: number(result.requests),
              seconds: number(result.elapsedSeconds),
            })}
          </p>
        </>
      )}
    </Stack>
  );
}

/** The calculated figures. Each one opens the records it was counted from. */
function Figures({
  request,
  id,
  settings,
  figures,
}: {
  request: RequestFn;
  id: string;
  settings: YearSettings;
  figures: Figure[];
}) {
  const t = useYearText();
  const word = useYearName();
  const { day, number, value } = useYearFormat();
  const [opened, setOpened] = useState("");
  return (
    <Card title={t("calculated")} level={4}>
      <p>{t("calculatedHint")}</p>
      <table className="vy-pat-table">
        <thead>
          <tr>
            <th scope="col">{t("figure")}</th>
            <th scope="col">{t("value")}</th>
            <th scope="col">{t("records")}</th>
          </tr>
        </thead>
        <tbody>
          {figures.map((figure) => {
            const name = word(figure.name, "figure_");
            return (
              <tr key={figure.name}>
                <th scope="row">{name}</th>
                <td>
                  {value(settings, figure.unit, figure.value)}
                  {figure.name === "mostOut" &&
                    ` ${t("of", { capacity: number(capacity(settings.offer)) })}`}
                  {figure.at !== null &&
                    ` ${t("reachedAt", { date: day(figure.at) })}`}
                </td>
                <td>
                  <Button
                    size="sm"
                    aria-label={`${name}: ${t("show", { count: figure.bookings })}`}
                    aria-expanded={opened === figure.name}
                    disabled={!figure.bookings}
                    onClick={() =>
                      setOpened(opened === figure.name ? "" : figure.name)
                    }
                  >
                    {t("show", { count: number(figure.bookings) })}
                  </Button>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {opened && (
        <YearEvidence
          key={opened}
          request={request}
          year={id}
          figure={opened}
          offer={settings.offer}
          onClose={() => setOpened("")}
        />
      )}
    </Card>
  );
}
