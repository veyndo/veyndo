/** The terms of a goal in plain words: what is measured, until when, every limit and what is at risk; the same in the list of goals and in the review of a goal the AI workspace prepared. */
import { useExperimentFormat } from "./experiment-format";
import type { Goal } from "./experiment-types";
import { useGoalText } from "./goal-i18n";
export const shares = [
  ["refundRateMaxBps", "limitRefundRate", "atMostPercent"],
  ["failedCheckoutsMaxBps", "limitFailedCheckouts", "atMostPercent"],
  ["marginMinBps", "limitMargin", "atLeastPercent"],
] as const;
export default function GoalTerms({ goal }: { goal: Goal }) {
  const t = useGoalText(),
    { percent, day } = useExperimentFormat();
  return (
    <>
      <p>
        {t(goal.measure)} · {goal.channel} ·{" "}
        {t("until", { date: day(goal.deadline) })}
      </p>
      <ul>
        {shares.map(([field, word, bound]) => {
          const limit = goal.limits[field];
          return limit === undefined ? null : (
            <li key={field}>
              {t(word)}, {t(bound)}: {percent(limit)}
            </li>
          );
        })}
      </ul>
    </>
  );
}
/** What a merchant approves when the AI workspace turned a sentence into a goal; nothing for arguments that are none. */
export function GoalReview({ value }: { value: string }) {
  const t = useGoalText(),
    { money, digits } = useExperimentFormat();
  const goal = stated(value);
  if (!goal) return null;
  const { currency, totalMinor, stepMinor } = goal.budget;
  const amount = (minor: number) => money(minor, currency, digits(currency));
  return (
    <div>
      <strong>{goal.title}</strong>
      <GoalTerms goal={goal} />
      <p>
        {t("atRisk", { total: amount(totalMinor), step: amount(stepMinor) })}
      </p>
      <p>{t("watchedFor", { days: goal.watchDays })}</p>
    </div>
  );
}
function stated(value: string): Goal | undefined {
  try {
    const goal = (JSON.parse(value) as { goal?: Goal }).goal;
    return goal?.limits && goal.budget && goal.deadline ? goal : undefined;
  } catch {
    return undefined;
  }
}
