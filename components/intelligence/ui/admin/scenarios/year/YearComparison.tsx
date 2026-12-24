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
import { goods, loans } from "./year-offer";
import type { Compared, Comparison, FinishedYear } from "./year-types";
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
  const change = (money: Money, { unit, difference }: Compared) => {
    if (difference === null) return "";
    const text =
      unit === "permille"
        ? t("points", { value: number(difference / 10) })
        : value(money, unit, difference);
    return difference > 0 ? `+${text}` : text;
  };
  /** What each year lent: its pieces and its price, by part where buyers choose one. */
  const variant = ({ left, right }: Comparison) => {
    const parts = [left, right].flatMap(({ offer }) =>
      loans(offer).map(({ part }) => part),
    );
    const products = [left, right].flatMap(({ offer }) =>
      goods(offer).map(({ product }) => product),
    );
    const stocked = [...new Set(products)].map((product) => {
      const [one, other] = [left, right].map(({ offer }) => {
        const found = goods(offer).find((entry) => entry.product === product);
        return found ? number(found.stock) : t("none");
      });
      return { name: t("stockOf", { product }), left: one!, right: other! };
    });
    const lent = [...new Set(parts)].flatMap((part) => {
      const [one, other] = [left, right].map((side) => {
        const one = loans(side.offer).find((entry) => entry.part === part);
        return {
          capacity: one ? number(one.loan.capacity) : t("none"),
          price: one ? amount(side, one.loan.priceMinor) : t("none"),
        };
      });
      return (["capacity", "price"] as const).map((name) => ({
        name: [part, t(name)].filter(Boolean).join(", "),
        left: one![name],
        right: other![name],
      }));
    });
    return [...lent, ...stocked];
  };
  const row = (name: string, figure: Compared, both: Comparison) => (
    <tr key={name}>
      <th scope="row">{name}</th>
      <td>
        {figure.left === null
          ? t("none")
          : value(both.left, figure.unit, figure.left)}
      </td>
      <td>
        {figure.right === null
          ? t("none")
          : value(both.right, figure.unit, figure.right)}
      </td>
      <td>{change(both.left, figure)}</td>
    </tr>
  );
  /** What was assumed in both years; the unit stands behind the last number there is. */
  const assumed = (left: number | null, right: number | null, unit: string) =>
    [left, right]
      .map((one, side) => {
        if (one === null) return t("none");
        const last = side === 1 || right === null;
        return last ? `${number(one)} ${unit}` : number(one);
      })
      .join(" → ");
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
          <div style={{ overflowX: "auto" }}>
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
                {variant(compared).map(({ name, left, right }) => (
                  <tr key={name}>
                    <th scope="row">{name}</th>
                    <td>{left}</td>
                    <td>{right}</td>
                    <td />
                  </tr>
                ))}
                {compared.figures.map((figure) =>
                  row(word(figure.name, "figure_"), figure, compared),
                )}
                {compared.parts?.flatMap(({ part, figures }) =>
                  figures.map((figure) =>
                    row(
                      `${part}, ${word(figure.name, "figure_")}`,
                      figure,
                      compared,
                    ),
                  ),
                )}
              </tbody>
            </table>
          </div>
          {!!(compared.assumptions.length || compared.shares?.length) && (
            <>
              <h5>{t("assumedDifferent")}</h5>
              <ul>
                {compared.assumptions.map((line) => (
                  <li key={line.name}>
                    {word(line.name)}:{" "}
                    {assumed(
                      line.left,
                      line.right,
                      measure(line.unit, compared.left.offer),
                    )}
                  </li>
                ))}
                {compared.shares?.map((share) => (
                  <li key={share.part}>
                    {t("sharesOf", { part: share.part })}:{" "}
                    {assumed(share.left, share.right, t("percent"))}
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
