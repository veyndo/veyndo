/** Settings of a simulated year: which offer, which days, which start value and what is assumed about the customers. */
import {
  Button,
  Card,
  Field,
  Notice,
  Select,
  Stack,
  TextInput,
} from "../../../../../../frontend/src/kit/ui";
import Icon from "../../../../../../frontend/src/shared/ui/Icon";
import AssumptionSheet, { complete } from "./AssumptionSheet";
import ChoiceShares, { shared } from "./ChoiceShares";
import OfferFacts, { useLineFacts } from "./OfferFacts";
import { startOf, useYearFormat, type Money } from "./year-format";
import { useYearName, useYearText } from "./year-i18n";
import { asked } from "./year-offer";
import type { YearPlan, YearWish } from "./year-types";

/** The largest start value the server accepts. */
const MOST_SEED = 4_294_967_295;

/** The settings a new form starts with. */
export const firstWish = (plan: YearPlan): YearWish => ({
  title: "",
  offer: plan.offers[0]?.offer.offer ?? "",
  startDate: plan.offers[0]?.earliest ?? "",
  days: Math.min(365, plan.days),
  seed: 1,
  ...(plan.offers[0]
    ? asked(plan, plan.offers[0])
    : { assumptions: plan.assumptions, shares: [] }),
});

const whole = (text: string) => (/^\d+$/.test(text) ? Number(text) : NaN);

export default function YearForm({
  plan,
  money,
  value,
  busy,
  onChange,
  onStart,
}: {
  plan: YearPlan;
  money: Money;
  value: YearWish;
  busy: boolean;
  onChange: (value: YearWish) => void;
  onStart: () => void;
}) {
  const t = useYearText();
  const word = useYearName();
  const { day, number } = useYearFormat();
  const facts = useLineFacts(money);
  const change = (part: Partial<YearWish>) => onChange({ ...value, ...part });
  const chosen = plan.offers.find((entry) => entry.offer.offer === value.offer);
  const assumed = (name: string) =>
    value.assumptions.find((line) => line.name === name)?.value ?? 0;
  const count = assumed("customers") * assumed("bookingsPerCustomer");
  const tooMany = count > plan.bookings;
  const ready =
    !!chosen &&
    !tooMany &&
    value.startDate >= chosen.earliest &&
    value.days >= 1 &&
    value.days <= plan.days &&
    value.seed <= MOST_SEED &&
    complete(value.assumptions, plan.bounds) &&
    shared(chosen.offer, value.shares);
  const others = !!plan.others.length && (
    <details>
      <summary>{t("others")}</summary>
      <ul>
        {plan.others.map((other) => (
          <li key={other.model}>
            <code>{other.model}</code>: {word(other.reason)}
          </li>
        ))}
      </ul>
    </details>
  );
  if (!plan.offers.length)
    return (
      <Notice>
        {t("noOffer")}
        {others}
      </Notice>
    );
  return (
    <Stack
      as="form"
      gap="5"
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy && ready) onStart();
      }}
    >
      <div className="scenario-profiles" style={{ alignItems: "start" }}>
        <Field
          label={t("offer")}
          hint={chosen && facts(chosen.offer).join(". ")}
        >
          <Select
            value={value.offer}
            onChange={(event) => {
              const next = plan.offers.find(
                (entry) => entry.offer.offer === event.target.value,
              );
              if (next)
                change({
                  offer: event.target.value,
                  startDate: next.earliest,
                  ...asked(plan, next, value),
                });
            }}
          >
            {plan.offers.map(({ offer }) => (
              <option key={offer.offer} value={offer.offer}>
                {offer.model}
              </option>
            ))}
          </Select>
        </Field>
        <Field label={t("runTitle")}>
          <TextInput
            maxLength={100}
            value={value.title}
            onChange={(event) => change({ title: event.target.value })}
          />
        </Field>
        <Field
          label={t("startDate")}
          hint={
            chosen && t("startHint", { date: day(startOf(chosen.earliest)) })
          }
        >
          <TextInput
            type="date"
            min={chosen?.earliest}
            value={value.startDate}
            onChange={(event) => change({ startDate: event.target.value })}
          />
        </Field>
        <Field label={t("days")} hint={t("daysHint")}>
          <TextInput
            type="number"
            min={1}
            max={plan.days}
            value={Number.isNaN(value.days) ? "" : value.days}
            onChange={(event) => change({ days: whole(event.target.value) })}
          />
        </Field>
        <Field label={t("seed")} hint={t("seedHint")}>
          <TextInput
            type="number"
            min={0}
            max={MOST_SEED}
            value={Number.isNaN(value.seed) ? "" : value.seed}
            onChange={(event) => change({ seed: whole(event.target.value) })}
          />
        </Field>
      </div>
      {chosen && <OfferFacts offer={chosen.offer} money={money} />}
      {others}
      <Card title={t("sheet")} level={4}>
        <p>{t("sheetHint")}</p>
        <AssumptionSheet
          lines={value.assumptions}
          bounds={plan.bounds}
          offer={chosen?.offer}
          onChange={(assumptions) => change({ assumptions })}
        />
        {tooMany && (
          <Notice tone="danger">
            {t("tooMany", {
              count: number(count),
              most: number(plan.bookings),
            })}
          </Notice>
        )}
      </Card>
      {!!value.shares.length && chosen && (
        <Card title={t("shares")} level={4}>
          <ChoiceShares
            offer={chosen.offer}
            shares={value.shares}
            onChange={(shares) => change({ shares })}
          />
        </Card>
      )}
      <footer className="scenario-start">
        <p>{t("boundary")}</p>
        <Button tone="primary" type="submit" disabled={busy || !ready}>
          <Icon name="arrow" />
          {t(busy ? "starting" : "start")}
        </Button>
      </footer>
    </Stack>
  );
}
