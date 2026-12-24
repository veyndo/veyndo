/** What an offer of a simulated year lends and meters, whatever its buyers choose. */
import type {
  LoanLine,
  PlayableOffer,
  UsageLine,
  YearLines,
  YearOffer,
  YearPlan,
  YearWish,
} from "./year-types";

const branches = (offer: YearOffer) => (offer.choices ?? []).flat();
/** What everybody gets, then every part a buyer can choose. */
const bought = (offer: YearOffer): (YearLines & { part?: string })[] => [
  { loan: offer.loan, usage: offer.usage, extras: offer.extras },
  ...branches(offer),
];

/** Everything the offer lends, with the part a buyer takes for it; no part when everybody gets it. */
export const loans = (offer: YearOffer) =>
  bought(offer).flatMap(
    ({ part, loan }): { part?: string; loan: LoanLine }[] =>
      loan ? [{ part, loan }] : [],
  );

/** How many pieces there are. Two parts can lend from one pool. */
export const capacity = (offer: YearOffer) =>
  [
    ...new Map(
      loans(offer).map(({ loan }) => [loan.resource, loan.capacity]),
    ).values(),
  ].reduce((all, pool) => all + pool, 0);

/** The goods the offer sells, with how many of them there were. */
export const goods = (offer: YearOffer) =>
  bought(offer).flatMap(({ extras = [] }) =>
    extras.flatMap(({ product, stock }) =>
      stock === undefined ? [] : [{ product, stock }],
    ),
  );

/** The meter of whoever took these parts, or the first one of the offer. */
export const meter = (offer: YearOffer, taken?: string[]) =>
  bought(offer)
    .filter(({ part }) => !part || !taken || taken.includes(part))
    .map(({ usage }) => usage)
    .find((usage): usage is UsageLine => !!usage);

/** The lines and shares an offer asks for: what is already stated about the same ones, else the example. */
export const asked = (
  plan: YearPlan,
  offer: PlayableOffer,
  stated: Pick<YearWish, "assumptions" | "shares"> = {
    assumptions: [],
    shares: [],
  },
): Pick<YearWish, "assumptions" | "shares"> => ({
  assumptions: [...plan.assumptions, ...offer.assumptions].map(
    (line) => stated.assumptions.find(({ name }) => name === line.name) ?? line,
  ),
  shares: offer.shares.map(
    (line) => stated.shares.find(({ part }) => part === line.part) ?? line,
  ),
});
