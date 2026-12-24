/** What an offer consists of, for whoever is about to run a year with it: what everybody gets, what buyers choose between and what comes later. */
import { useRelationText } from "../../../../../orders/ui/admin/modular/relation-i18n";
import { useYearFormat, type Money } from "./year-format";
import { useYearText } from "./year-i18n";
import type { YearLines, YearOffer } from "./year-types";

/** The lines a buyer gets together, each in a few words. */
export function useLineFacts(money: Money) {
  const t = useYearText();
  const { amount, number, units } = useYearFormat();
  return ({ loan, usage, extras = [] }: YearLines) => [
    ...(loan
      ? [
          t(loan.capacity === 1 ? "offerFactsOne" : "offerFacts", {
            capacity: number(loan.capacity),
            price: amount(money, loan.priceMinor),
          }),
        ]
      : []),
    ...(usage
      ? [
          t("usageFacts", {
            base: amount(money, usage.baseMinor),
            included: units(usage.includedUnits, usage.unit),
            each: amount(money, usage.minorPerUnit),
          }),
        ]
      : []),
    ...extras.map((extra) =>
      t(`extra_${extra.promise}`, {
        price: amount(money, extra.priceMinor),
        stock: number(extra.stock ?? 0),
      }),
    ),
  ];
}

export default function OfferFacts({
  offer: { choices = [], later = [] },
  money,
}: {
  offer: YearOffer;
  money: Money;
}) {
  const t = useYearText();
  const facts = useLineFacts(money);
  const { sentence } = useRelationText();
  if (!choices.length && !later.length) return null;
  return (
    <ul aria-label={t("offerParts")}>
      {choices.map((group) => (
        <li key={group.map(({ part }) => part).join()}>
          {t("oneOf", {
            parts: group
              .map((branch) => `${branch.part} (${facts(branch).join(", ")})`)
              .join("; "),
          })}
        </li>
      ))}
      {later.map(({ part, when }) => (
        <li key={part}>
          {when
            .map(({ from, condition }) =>
              sentence(
                { kind: "conditional", from, to: part, condition },
                (name) => name,
              ),
            )
            .join(". ")}
        </li>
      ))}
    </ul>
  );
}
