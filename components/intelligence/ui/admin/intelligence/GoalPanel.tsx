/** Goals of the shop: the merchant states measure, limits, budget and deadline once; the budget shown is what the kernel counted. */
import {
  Badge,
  Button,
  Card,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../frontend/src/kit/ui";
import { useState } from "react";
import { useExperimentFormat } from "./experiment-format";
import type { GoalRow, Measure } from "./experiment-types";
import { useGoalText } from "./goal-i18n";
import "./autopilot.css";
export type Currency = { code: string; scale: number };
const shares = [
  ["refundRateMaxBps", "limitRefundRate", "atMostPercent"],
  ["failedCheckoutsMaxBps", "limitFailedCheckouts", "atMostPercent"],
  ["marginMinBps", "limitMargin", "atLeastPercent"],
] as const;
type Share = (typeof shares)[number][0];
type Draft = Record<Share, string> & {
  title: string;
  channel: string;
  currency: string;
  measure: Measure;
  total: string;
  step: string;
  deadline: string;
  watchDays: string;
};
const empty: Draft = {
  title: "",
  channel: "",
  currency: "",
  measure: "netRevenue",
  refundRateMaxBps: "",
  failedCheckoutsMaxBps: "",
  marginMinBps: "",
  total: "",
  step: "",
  deadline: "",
  watchDays: "7",
};
/** The goal as the server keeps it: shares in basis points, amounts in minor units. */
export function statedGoal(draft: Draft, scale: number) {
  const minor = (amount: string) => Math.round(Number(amount) * 10 ** scale);
  const limits = Object.fromEntries(
    shares
      .filter(([field]) => draft[field] !== "")
      .map(([field]) => [field, Math.round(Number(draft[field]) * 100)]),
  );
  return {
    title: draft.title,
    channel: draft.channel,
    measure: draft.measure,
    limits,
    budget: {
      totalMinor: minor(draft.total),
      ...(draft.step !== "" && { stepMinor: minor(draft.step) }),
      currency: draft.currency,
    },
    deadline: draft.deadline,
    watchDays: Number(draft.watchDays),
  };
}
export default function GoalPanel({
  goals,
  channels,
  currencies,
  defaultCurrency,
  disabled,
  onCreate,
  onClose,
}: {
  goals: GoalRow[];
  channels: string[];
  currencies: Currency[];
  defaultCurrency: string;
  disabled: boolean;
  onCreate: (goal: ReturnType<typeof statedGoal>) => Promise<boolean>;
  onClose: (goal: GoalRow) => void;
}) {
  const t = useGoalText();
  const [draft, setDraft] = useState<Draft>(empty);
  const channel = draft.channel || (channels[0] ?? "");
  const currency = draft.currency || defaultCurrency;
  const scale = currencies.find((c) => c.code === currency)?.scale ?? 2;
  const smallest = String(1 / 10 ** scale);
  const set = (change: Partial<Draft>) => setDraft({ ...draft, ...change });
  const limited = shares.some(([field]) => draft[field] !== "");
  const save = async () => {
    const goal = statedGoal({ ...draft, channel, currency }, scale);
    if (await onCreate(goal)) setDraft(empty);
  };
  return (
    <section className="autopilot" aria-label={t("goals")}>
      <div>
        <h3>{t("goals")}</h3>
        <p>{t("goalIntro")}</p>
      </div>
      {!goals.length && <p>{t("goalEmpty")}</p>}
      {goals.map((row) => (
        <GoalCard
          key={row.id}
          row={row}
          disabled={disabled}
          onClose={() => onClose(row)}
        />
      ))}
      <details>
        <summary>{t("goalNew")}</summary>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <fieldset
            disabled={disabled}
            className="studio-form-grid"
            style={{ alignItems: "start" }}
          >
            <Field label={t("goalTitle")}>
              <TextInput
                required
                maxLength={300}
                value={draft.title}
                onChange={(e) => set({ title: e.target.value })}
              />
            </Field>
            <Field label={t("goalMeasure")}>
              <Select
                value={draft.measure}
                onChange={(e) => set({ measure: e.target.value as Measure })}
              >
                <option value="netRevenue">{t("netRevenue")}</option>
                <option value="paidOrders">{t("paidOrders")}</option>
              </Select>
            </Field>
            <Field label={t("goalChannel")}>
              <Select
                required
                value={channel}
                onChange={(e) => set({ channel: e.target.value })}
              >
                {channels.map((id) => (
                  <option key={id}>{id}</option>
                ))}
              </Select>
            </Field>
            {shares.map(([field, word, bound]) => (
              <Field
                key={field}
                label={`${t(word)}, ${t(bound)}`}
                hint={t(field === "marginMinBps" ? "marginHint" : "limitHint")}
              >
                <TextInput
                  type="number"
                  min={0}
                  max={100}
                  step="0.01"
                  value={draft[field]}
                  onChange={(e) => set({ [field]: e.target.value })}
                />
              </Field>
            ))}
            <Field label={t("budgetCurrency")}>
              <Select
                required
                value={currency}
                onChange={(e) => set({ currency: e.target.value })}
              >
                {currencies.map(({ code }) => (
                  <option key={code}>{code}</option>
                ))}
              </Select>
            </Field>
            <Field label={t("budgetTotal")}>
              <TextInput
                required
                type="number"
                min={smallest}
                step={smallest}
                value={draft.total}
                onChange={(e) => set({ total: e.target.value })}
              />
            </Field>
            <Field label={t("budgetStep")} hint={t("budgetStepHint")}>
              <TextInput
                type="number"
                min={smallest}
                max={draft.total || undefined}
                step={smallest}
                value={draft.step}
                onChange={(e) => set({ step: e.target.value })}
              />
            </Field>
            <Field label={t("deadline")}>
              <TextInput
                required
                type="date"
                value={draft.deadline}
                onChange={(e) => set({ deadline: e.target.value })}
              />
            </Field>
            <Field label={t("watchDays")}>
              <TextInput
                required
                type="number"
                min={1}
                max={30}
                value={draft.watchDays}
                onChange={(e) => set({ watchDays: e.target.value })}
              />
            </Field>
            <Button
              tone="primary"
              type="submit"
              disabled={!channel || !limited}
            >
              {t("goalSave")}
            </Button>
          </fieldset>
        </form>
      </details>
    </section>
  );
}
function GoalCard({
  row,
  disabled,
  onClose,
}: {
  row: GoalRow;
  disabled: boolean;
  onClose: () => void;
}) {
  const t = useGoalText(),
    { money, percent, day } = useExperimentFormat();
  const { goal, budget } = row;
  const amount = (minor: number) =>
    money(minor, budget.currency, budget.currencyScale);
  const open = row.state === "open" && !row.over;
  const state = open ? "goalOpen" : row.over ? "goalOver" : "goalClosed";
  return (
    <Card
      as="article"
      level={4}
      title={goal.title}
      actions={<Badge tone={open ? "accent" : "neutral"}>{t(state)}</Badge>}
    >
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
      <div className="autopilot-meter">
        <span>
          {t("budgetUsed", {
            reserved: amount(budget.reservedMinor),
            total: amount(budget.totalMinor),
            step: amount(budget.stepMinor),
          })}
        </span>
        <i aria-hidden="true">
          <b
            style={{
              width: `${Math.min(100, (budget.reservedMinor / Math.max(1, budget.totalMinor)) * 100)}%`,
            }}
          />
        </i>
      </div>
      {open && !budget.usable && <Notice>{t("budgetSpent")}</Notice>}
      {row.state === "open" && (
        <Stack direction="row" align="center" wrap>
          <Button type="button" disabled={disabled} onClick={onClose}>
            {t("goalClose")}
          </Button>
          <small>{t("goalCloseHint")}</small>
        </Stack>
      )}
    </Card>
  );
}
