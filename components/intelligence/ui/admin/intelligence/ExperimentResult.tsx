/** The one result of an experiment with what it rests on: visitors, interval, assumptions, every limit and what happened to the layout since. */
import {
  Badge,
  Notice,
  Stack,
  type Tone,
} from "../../../../../frontend/src/kit/ui";
import { useExperimentFormat } from "./experiment-format";
import type { Check, Course, Readout } from "./experiment-types";
import { useMeasures } from "../../../../../frontend/src/shared/i18n/measures";
import { codeWord, useGoalText } from "./goal-i18n";
const tones: Record<string, Tone> = {
  improved: "positive",
  takenBack: "warning",
  notProvable: "neutral",
};
export default function ExperimentResult({ value }: { value: Readout }) {
  const t = useGoalText(),
    { money, day } = useExperimentFormat(),
    { decimal } = useMeasures();
  const scale = value.currencyScale ?? 0;
  const cap = value.conditions?.outcomeCapMinor;
  const reason = value.outcome && codeWord("reason", value.outcome.reason);
  const phase = value.phase && codeWord("phase", value.phase);
  const amount = (minor: number) => money(minor, value.currency, scale);
  // The interval is a share of the cap for revenue, and a share of visitors for paid orders.
  const bound = (share: number) =>
    value.measure === "paidOrders"
      ? t("points", { value: decimal(share * 100, 1) })
      : amount(Math.round(share * (cap ?? 0)));
  const { from, until } = value.conditions ?? {};
  return (
    <Stack role="status" gap="1">
      {value.outcome && (
        <p>
          <Badge tone={tones[value.outcome.result]}>
            {t(value.outcome.result)}
          </Badge>{" "}
          {reason && t(reason)}
        </p>
      )}
      {phase && <p>{t(phase)}</p>}
      <p>
        {t("resultUnits", {
          control: value.unitsPerArm[0],
          tested: value.unitsPerArm[1],
        })}
      </p>
      {from && until && (
        <p>{t("resultPeriod", { from: day(from), until: day(until) })}</p>
      )}
      <p>
        {value.interval95
          ? t("resultInterval", {
              low: bound(value.interval95[0]),
              high: bound(value.interval95[1]),
            })
          : t("noInterval")}
      </p>
      <p>
        {t("resultNet", { amount: amount(Number(value.netCollectedMinor)) })}
      </p>
      <Checks checks={value.checks ?? []} amount={amount} />
      {!!value.assumptions?.length && (
        <div>
          <p>{t("resultAssumes")}</p>
          <ul>
            {value.assumptions.map((code) => {
              const word = codeWord("", code);
              return (
                word && <li key={code}>{t(word, { cap: amount(cap ?? 0) })}</li>
              );
            })}
          </ul>
        </div>
      )}
    </Stack>
  );
}
function Checks({
  checks,
  amount,
}: {
  checks: Check[];
  amount: (minor: number) => string;
}) {
  const t = useGoalText(),
    { percent, number } = useExperimentFormat();
  if (!checks.length) return null;
  const shown = (check: Check, value: number | null) => {
    if (value === null) return t("unknownValue");
    return check.limit === "budget" ? amount(value) : percent(value);
  };
  return (
    <ul>
      {checks.map((check) => {
        const word = codeWord("limit", check.limit);
        const state = check.broken
          ? "checkBroken"
          : check.judged
            ? "checkHeld"
            : "checkOpen";
        return (
          word && (
            <li key={check.limit}>
              <span>
                {t(check.limit === "margin" ? "checkAtLeast" : "checkAtMost", {
                  limit: t(word),
                  observed: shown(check, check.observed),
                  allowed: shown(check, check.allowed),
                  base: number(check.base),
                })}
              </span>{" "}
              <Badge
                tone={
                  check.broken
                    ? "danger"
                    : check.judged
                      ? "positive"
                      : "neutral"
                }
              >
                {t(state)}
              </Badge>
            </li>
          )
        );
      })}
    </ul>
  );
}
/** What happened to the shop's layout since: published, watched, restored, changed by the merchant or refused. */
export function CourseNotes({ course }: { course?: Course }) {
  const t = useGoalText(),
    { day } = useExperimentFormat();
  if (!course) return null;
  const { published, watched, refused } = course;
  const why = refused && codeWord("refused", refused.reason);
  const ended = watched?.restored
    ? "courseRestored"
    : watched?.changedSince
      ? "courseChanged"
      : "courseHeld";
  return (
    <>
      {published && !watched && (
        <Notice tone="accent">
          {t("coursePublished", {
            date: day(published.at),
            until: day(published.until),
          })}
        </Notice>
      )}
      {watched && (
        <Notice tone={ended === "courseHeld" ? "positive" : "warning"}>
          {t(ended, { date: day(watched.at) })}
        </Notice>
      )}
      {why && !published && <Notice tone="warning">{t(why)}</Notice>}
    </>
  );
}
