/** Two finished years side by side: what the variants are made of, what was assumed and what the shops did stay apart. */
import { useState } from "react";
import {
  Card,
  Field,
  Notice,
  Select,
} from "../../../../../../frontend/src/kit/ui";
import { useRead } from "../../../../../../frontend/src/admin/shell/useRead";
import type { RequestFn } from "../../../../../../frontend/src/admin/shell/studio-types";
import { useYearFormat, type Money } from "./year-format";
import { useYearName, useYearText } from "./year-i18n";
import type { Comparison, FinishedYear, YearSide } from "./year-types";
import "../../../../../../frontend/src/shared/glass/glass.css";

const key = (year: FinishedYear) => `${year.shop}/${year.id}`;
const label = (side: { shopName: string | null; title: string }) =>
  [side.shopName, side.title].filter(Boolean).join(" · ");

export default function YearComparison({
  request,
  id,
  others,
}: {
  request: RequestFn;
  id: string;
  others: FinishedYear[];
}) {
  const t = useYearText();
  const word = useYearName();
  const { amount, number, value, measure } = useYearFormat();
  const [chosen, setChosen] = useState("");
  const other = others.find((year) => key(year) === chosen);
  const read = useRead<Comparison>(
    request,
    other
      ? `/api/agent/scenario-years/${encodeURIComponent(id)}/comparison?shop=${encodeURIComponent(other.shop)}&year=${encodeURIComponent(other.id)}`
      : null,
  );
  const compared = other && read.data;
  /** How far the other year lies above or below; a share changes by points, not by percent. */
  const change = (money: Money, figure: Comparison["figures"][number]) => {
    const { unit, difference } = figure;
    const text =
      unit === "permille"
        ? t("points", { value: number(difference / 10) })
        : value(money, unit, difference);
    return difference > 0 ? `+${text}` : text;
  };
  const variant: {
    name: "capacity" | "price";
    of: (side: YearSide) => string;
  }[] = [
    { name: "capacity", of: (side) => number(side.offer.loan.capacity) },
    { name: "price", of: (side) => amount(side, side.offer.loan.priceMinor) },
  ];
  return (
    <Card title={t("compare")} level={4}>
      {others.length ? (
        <Field label={t("history")} hint={t("compareHint")}>
          <Select
            value={other ? chosen : ""}
            onChange={(event) => setChosen(event.target.value)}
          >
            <option value="">{t("choose")}</option>
            {others.map((year) => (
              <option key={key(year)} value={key(year)}>
                {label(year)}
              </option>
            ))}
          </Select>
        </Field>
      ) : (
        <p>{t("noOther")}</p>
      )}
      {!!read.error && (
        <Notice tone="danger">{(read.error as Error).message}</Notice>
      )}
      {compared && (
        <>
          <Notice tone={compared.samePeople ? "neutral" : "warning"}>
            {[
              t(compared.sameVariant ? "sameVariant" : "otherVariant"),
              t(compared.samePeople ? "samePeople" : "otherPeople"),
              compared.sameResult
                ? t("sameResult")
                : compared.changedBookings &&
                  t("changed", {
                    count: number(compared.changedBookings.length),
                  }),
            ]
              .filter(Boolean)
              .join(" ")}
          </Notice>
          <table className="vy-pat-table">
            <thead>
              <tr>
                <th scope="col">{t("figure")}</th>
                <th scope="col">{label(compared.left)}</th>
                <th scope="col">{label(compared.right)}</th>
                <th scope="col">{t("difference")}</th>
              </tr>
            </thead>
            <tbody>
              {variant.map(({ name, of }) => (
                <tr key={name}>
                  <th scope="row">{t(name)}</th>
                  <td>{of(compared.left)}</td>
                  <td>{of(compared.right)}</td>
                  <td />
                </tr>
              ))}
              {compared.figures.map((figure) => (
                <tr key={figure.name}>
                  <th scope="row">{word(figure.name, "figure_")}</th>
                  <td>{value(compared.left, figure.unit, figure.left)}</td>
                  <td>{value(compared.right, figure.unit, figure.right)}</td>
                  <td>{change(compared.left, figure)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {!!compared.assumptions.length && (
            <>
              <h5>{t("assumedDifferent")}</h5>
              <ul>
                {compared.assumptions.map((line) => (
                  <li key={line.name}>
                    {word(line.name)}: {number(line.left)} →{" "}
                    {number(line.right)}{" "}
                    {measure(line.unit, compared.left.offer)}
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      )}
    </Card>
  );
}
